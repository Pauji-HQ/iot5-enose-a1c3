#!/usr/bin/env python3
"""kirim firmware ke papan lewat MQTT, protokolnya sama kayak server OTA platform 5C
(kontrak/kontrak_ota_v1.0.md). dipakai buat ngetes sendiri kalau platform 5C lagi ga nyala.

alur:
  ota/offer   laptop -> papan   manifes (versi, kode versi, sha256 total, ukuran, jumlah potongan, timeout)
  ota/chunk   laptop -> papan   {"seq":N,"total":T,"data":"<base64 1024 byte>","chunk_sha256":"..."}
  ota/ack     papan -> laptop   tiap potongan ditunggu ack-nya dulu (maks 10 detik, dicoba ulang 2x)
  ota/status  papan -> laptop   OFFERED .. DOWNLOADING .. VERIFYING .. REBOOTING .. SELF_TEST .. CONFIRMED
                                atau FAILED / ROLLED_BACK

cara pakai (cmd):
  pip install paho-mqtt
  set MQTT_USER=software_side
  set MQTT_PASS=...
  py tools\\kirim_ota.py firmware\\firmware.bin --versi 1.0.1

kode versi otomatis dari --versi: (X-1)*10000 + Y*100 + Z  (1.0.1 -> 1, sama kayak di firmware).
papan cuma mau firmware yang kodenya lebih besar dari yang lagi jalan.

--simpan-pesan <folder>: ga konek ke broker, cuma nulis offer.json + chunk_*.json ke folder
(buat dites ke logika firmware: cargo run --manifest-path tools/uji_host/Cargo.toml -- ota <folder>)
"""
from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import queue
import ssl
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

POTONGAN = 1024
BATAS_UKURAN = 2 * 1024 * 1024  # ukuran slot ota_0/ota_1 (partisi.csv)
SELESAI = {"CONFIRMED", "FAILED", "ROLLED_BACK"}


def kode_versi(v: str) -> int:
    x, y, z = (int(a) for a in v.split("-")[0].split("+")[0].split("."))
    return max(x * 10000 + y * 100 + z - 10000, 0)


def bikin_pesan(data: bytes, a) -> tuple[dict, list[dict]]:
    campaign = a.campaign or "ota-" + datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S")
    potongan = [data[i:i + POTONGAN] for i in range(0, len(data), POTONGAN)]
    manifes = {
        "schema_version": "1.0",
        "campaign_id": campaign,
        "device_id": a.device,
        "ts": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "fw_version": a.versi,
        "fw_version_code": a.kode if a.kode is not None else kode_versi(a.versi),
        "fw_sha256": hashlib.sha256(data).hexdigest(),
        "fw_size_byte": len(data),
        "chunk_size_byte": POTONGAN,
        "chunk_count": len(potongan),
        "chunk_encoding": "base64",
        "min_fw_version_code": a.min_kode,
        "allow_downgrade": a.boleh_turun,
        "timeout_unduh_s": a.timeout_unduh,
        "timeout_self_test_s": a.timeout_uji,
    }
    chunks = [{
        "schema_version": "1.0",
        "campaign_id": campaign,
        "device_id": a.device,
        "seq": i,
        "total": len(potongan),
        "data": base64.b64encode(p).decode(),
        "chunk_sha256": hashlib.sha256(p).hexdigest(),
    } for i, p in enumerate(potongan)]
    return manifes, chunks


def main() -> int:
    ap = argparse.ArgumentParser(description="Kirim firmware ke papan (protokol OTA kontrak v1.0)")
    ap.add_argument("bin", help="firmware.bin hasil cargo build --release (espflash save-image)")
    ap.add_argument("--versi", required=True, help="versi firmware di file ini, harus sama dengan Cargo.toml, mis. 1.0.1")
    ap.add_argument("--kode", type=int, help="fw_version_code manual (default dihitung dari --versi)")
    ap.add_argument("--min-kode", type=int, default=0)
    ap.add_argument("--boleh-turun", action="store_true", help="allow_downgrade = true")
    ap.add_argument("--timeout-unduh", type=int, default=600)
    ap.add_argument("--timeout-uji", type=int, default=60)
    ap.add_argument("--campaign", help="campaign_id manual")
    ap.add_argument("--tenant", default="a1-c3")
    ap.add_argument("--device", default="g01-b01")
    ap.add_argument("--host", default="84aec46d41534b009368ec20fc74362c.s1.eu.hivemq.cloud")
    ap.add_argument("--port", type=int, default=8883)
    ap.add_argument("--tanpa-tls", action="store_true", help="buat broker lokal (mosquitto)")
    ap.add_argument("--simpan-pesan", type=Path, help="tulis pesan ke folder, ga kirim ke broker")
    a = ap.parse_args()

    data = Path(a.bin).read_bytes()
    if not data or data[0] != 0xE9:
        print("Ini bukan image aplikasi ESP32 (byte pertama harus 0xE9). Pakai firmware.bin hasil build release.")
        return 1
    if len(data) > BATAS_UKURAN:
        print(f"File {len(data)} byte lebih besar dari slot OTA ({BATAS_UKURAN} byte).")
        return 1
    manifes, chunks = bikin_pesan(data, a)
    print(f"Firmware {a.bin}: {len(data)} byte, {len(chunks)} potongan, sha256 {manifes['fw_sha256'][:16]}..., "
          f"v{a.versi} (kode {manifes['fw_version_code']}), kampanye {manifes['campaign_id']}")

    if a.simpan_pesan:
        a.simpan_pesan.mkdir(parents=True, exist_ok=True)
        (a.simpan_pesan / "offer.json").write_text(json.dumps(manifes), encoding="utf-8")
        for c in chunks:
            (a.simpan_pesan / f"chunk_{c['seq']:05d}.json").write_text(json.dumps(c), encoding="utf-8")
        print(f"Disimpan ke {a.simpan_pesan}")
        return 0

    import paho.mqtt.client as mqtt

    user, pw = os.environ.get("MQTT_USER", ""), os.environ.get("MQTT_PASS", "")
    if not a.tanpa_tls and (not user or not pw):
        print("Isi dulu MQTT_USER dan MQTT_PASS (akun software_side).")
        return 1

    dasar = f"iot5/{a.tenant}/{a.device}/ota"
    acks: queue.Queue[dict] = queue.Queue()
    status: queue.Queue[dict] = queue.Queue()
    tersambung = queue.Queue()

    def on_connect(c, u, flags, rc, props=None):
        if rc != 0:
            print(f"Gagal tersambung ke broker: {rc}")
            return
        c.subscribe([(f"{dasar}/ack", 1), (f"{dasar}/status", 1)])
        tersambung.put(True)

    def on_message(c, u, msg):
        try:
            isi = json.loads(msg.payload)
        except ValueError:
            return
        (acks if msg.topic.endswith("/ack") else status).put(isi)

    cl = mqtt.Client(mqtt.CallbackAPIVersion.VERSION2, client_id=f"kirim-ota-{os.getpid()}", protocol=mqtt.MQTTv5)
    if not a.tanpa_tls:
        cl.tls_set(cert_reqs=ssl.CERT_REQUIRED)
        cl.username_pw_set(user, pw)
    cl.on_connect, cl.on_message = on_connect, on_message
    cl.connect(a.host, a.port, keepalive=30)
    cl.loop_start()
    try:
        tersambung.get(timeout=20)
    except queue.Empty:
        print("Ga bisa konek ke broker.")
        return 1
    time.sleep(0.5)

    def cetak_status(blok: bool = False, batas: float = 0.0) -> str | None:
        akhir = time.time() + batas
        while True:
            try:
                s = status.get(timeout=max(akhir - time.time(), 0.05) if blok else 0.0)
            except queue.Empty:
                return None
            if s.get("campaign_id") != manifes["campaign_id"]:
                continue
            al = f" ({s['alasan']})" if s.get("alasan") else ""
            print(f"\n  status: {s.get('state')}{al}  {s.get('chunk_diterima')}/{s.get('chunk_total')}  "
                  f"fw jalan {s.get('fw_version_berjalan')}")
            if s.get("state") in SELESAI:
                return s["state"]
            if not blok:
                continue

    t0 = time.time()
    try:
        cl.publish(f"{dasar}/offer", json.dumps(manifes), qos=1).wait_for_publish(10)
        time.sleep(0.25)
        for c in chunks:
            for coba in range(3):
                cl.publish(f"{dasar}/chunk", json.dumps(c), qos=1).wait_for_publish(10)
                batas = time.time() + 10
                ack = None
                while time.time() < batas:
                    try:
                        x = acks.get(timeout=max(batas - time.time(), 0.05))
                    except queue.Empty:
                        break
                    if x.get("campaign_id") == manifes["campaign_id"] and x.get("seq") == c["seq"]:
                        ack = x
                        break
                if ack is not None:
                    break
                print(f"\n  ack potongan {c['seq']} ga dateng, kirim ulang ({coba + 1}/2)")
            else:
                print(f"\nPotongan {c['seq']} ga di-ack 3x, berhenti.")
                cetak_status(True, 5)
                return 1
            if not (ack.get("diterima") and ack.get("chunk_hash_cocok")):
                print(f"\nPotongan {c['seq']} ditolak papan: {ack}")
                cetak_status(True, 5)
                return 1
            hasil = cetak_status()
            if hasil in SELESAI:
                return 0 if hasil == "CONFIRMED" else 1
            n = c["seq"] + 1
            dt = time.time() - t0
            print(f"\r  {n}/{len(chunks)} potongan  {n * POTONGAN / 1024 / max(dt, 1e-3):.1f} KB/s  ", end="", flush=True)

        print(f"\nSemua potongan terkirim ({time.time() - t0:.0f} s). Nunggu papan verifikasi, reboot, uji mandiri...")
        hasil = cetak_status(True, a.timeout_uji + 180)
        while hasil not in SELESAI and hasil is not None:
            hasil = cetak_status(True, a.timeout_uji + 180)
        if hasil is None:
            print("Ga ada status akhir dari papan. Cek log serial.")
            return 1
        print(f"Selesai: {hasil} ({time.time() - t0:.0f} s total)")
        return 0 if hasil == "CONFIRMED" else 1
    except KeyboardInterrupt:
        print("\nDibatalin. Papan bakal FAILED sendiri setelah 30 detik ga ada potongan.")
        return 1
    finally:
        cl.loop_stop()
        cl.disconnect()


if __name__ == "__main__":
    sys.exit(main())
