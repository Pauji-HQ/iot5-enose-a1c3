"""Pengirim data palsu buat ngetes platform 5C sebelum papan siap (sesuai kontrak_mqtt_v1.0.md).

Semua pesan dikasih "synthetic": true dan device_id-nya beda (default g01-sim01),
jadi ga kecampur sama data papan asli. 5C harus buang data ini dari statistik.

cara pakai:
    pip install paho-mqtt
    python tools/penerbit_tiruan.py --host localhost --port 1883        (broker lokal)

    ke HiveMQ: user/pass lewat environment variable, jangan ditulis di argumen
    set MQTT_USER=hardware_side & set MQTT_PASS=...      (PowerShell: $env:MQTT_USER="..."; $env:MQTT_PASS="...")
    python tools/penerbit_tiruan.py --host <host HiveMQ> --port 8883 --tls

opsi buat ngetes platform:
    --uji-tolak      kirim pesan rusak (JSON rusak, field hilang, label aneh, device_id beda, kegedean)
    --uji-duplikat   kirim ulang beberapa pesan dengan msg_id sama
    --putus-kasar    keluar tanpa DISCONNECT, biar broker ngirim pesan wasiat
"""
from __future__ import annotations

import argparse
import json
import os
import random
import secrets
import ssl
import sys
import time

import paho.mqtt.client as mqtt

LABEL = ["eth-0.1", "eth-0.3", "eth-1", "ace-0.1", "ace-0.3", "ace-1",
         "ace-0.1-eth-0.1", "ace-0.1-eth-0.3", "ace-0.3-eth-0.1", "ace-0.1-eth-1", "ace-1-eth-0.1", "air"]
BATCH = ["day-1-morning", "day-2-morning", "day-2-afternoon", "day-3-morning", "day-4-afternoon"]


class Penerbit:
    def __init__(self, a):
        self.a = a
        self.boot_id = secrets.token_hex(4)
        self.seq = 0
        self.mulai = time.monotonic()
        self.inferensi = 0
        self.topik = lambda sub: f"iot5/{a.tenant}/{a.device}/{sub}"

    def kepala(self) -> dict:
        self.seq += 1
        return {
            "schema_version": "1.0", "device_id": self.a.device,
            "msg_id": f"{self.a.device}-{self.boot_id}-{self.seq:09d}",
            "ts": None, "ts_sync": False, "uptime_ms": int((time.monotonic() - self.mulai) * 1000),
            "fw_version": self.a.fw, "mode": "replay", "synthetic": True,
        }

    def inference(self) -> dict:
        acuan = random.randrange(12)
        prediksi = acuan if random.random() < 0.8 else random.randrange(12)
        mentah = [random.random() ** 4 for _ in range(12)]
        mentah[prediksi] += 3.0
        jumlah = sum(mentah)
        self.inferensi += 1
        return {**self.kepala(), "model_id": "P1-lda-v1", "model_sha256": "0" * 64, "tugas": "klasifikasi",
                "label": LABEL[prediksi], "label_idx": prediksi, "skor": [round(x / jumlah, 6) for x in mentah],
                "nilai": None, "nilai_satuan": None, "latensi_inferensi_us": random.randint(620, 830),
                "sumber_cuplikan": f"D1:{random.choice(BATCH)}:{random.randint(100, 181)}",
                "label_acuan": LABEL[acuan], "cuplikan_uji": random.random() < 0.15}

    def health(self) -> dict:
        return {**self.kepala(), "heap_bebas_byte": random.randint(110_000, 125_000), "rssi_dbm": None,
                "reconnect_count": 0, "publish_gagal_count": 0, "inferensi_count": self.inferensi,
                "reset_reason": "PowerOn", "slot_aktif": "factory"}

    def state(self, status: str, alasan: str) -> dict:
        return {**self.kepala(), "status": status, "alasan": alasan, "slot_aktif": "factory"}

    def muatan_rusak(self) -> tuple[str, bytes]:
        # bikin 1 pesan rusak secara acak, buat ngetes platform nolak pesan
        jenis = random.choice(["json", "medan", "label", "device", "besar"])
        m = self.inference()
        if jenis == "json":
            return self.topik("telemetry/inference"), b'{"schema_version": "1.0", "device_id": '
        if jenis == "medan":
            m.pop("label_idx")
        elif jenis == "label":
            m["label"] = "kopi-arabika"
        elif jenis == "device":
            m["device_id"] = "g99-b99"
        elif jenis == "besar":
            m["catatan"] = "x" * 5000
        return self.topik("telemetry/inference"), json.dumps(m).encode()


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--host", default="localhost")
    ap.add_argument("--port", type=int, default=1883)
    ap.add_argument("--tls", action="store_true")
    ap.add_argument("--tenant", default="a1-c3")
    ap.add_argument("--device", default="g01-sim01")
    ap.add_argument("--fw", default="1.0.0")
    ap.add_argument("--laju", type=float, default=1.0, help="pesan inference per detik (kontrak: maks 1)")
    ap.add_argument("--jumlah", type=int, default=0, help="jumlah pesan inference; 0 = tanpa henti")
    ap.add_argument("--uji-tolak", action="store_true")
    ap.add_argument("--uji-duplikat", action="store_true")
    ap.add_argument("--putus-kasar", action="store_true")
    a = ap.parse_args()
    if not a.device.endswith(tuple(f"sim{i:02d}" for i in range(100))):
        sys.exit("device_id penerbit tiruan harus berakhiran simNN agar tidak bertabrakan dengan papan nyata.")
    if a.laju > 1.0:
        print("Peringatan: laju > 1 pesan/detik melampaui batas kontrak; hanya untuk uji beban.")

    p = Penerbit(a)
    c = mqtt.Client(mqtt.CallbackAPIVersion.VERSION2, client_id=f"tiruan-{a.device}-{p.boot_id}", protocol=mqtt.MQTTv5)
    user, pw = os.environ.get("MQTT_USER"), os.environ.get("MQTT_PASS")
    if user:
        c.username_pw_set(user, pw)
    if a.tls:
        c.tls_set(cert_reqs=ssl.CERT_REQUIRED)
    c.will_set(p.topik("state/online"), json.dumps(p.state("offline", "will")), qos=1, retain=True)
    c.connect(a.host, a.port, keepalive=30)
    c.loop_start()

    kirim = lambda topik, isi, qos=1, retain=False: c.publish(topik, isi, qos=qos, retain=retain).wait_for_publish(5)
    kirim(p.topik("state/online"), json.dumps(p.state("online", "boot")), retain=True)
    print(f"Tersambung. device {a.device}, boot_id {p.boot_id}. Ctrl+C untuk berhenti.")

    terakhir_health, n, sebelumnya = 0.0, 0, None
    try:
        while a.jumlah == 0 or n < a.jumlah:
            isi = json.dumps(p.inference())
            kirim(p.topik("telemetry/inference"), isi)
            n += 1
            if a.uji_duplikat and sebelumnya and random.random() < 0.2:
                kirim(p.topik("telemetry/inference"), sebelumnya)
                print("  [duplikat dikirim]")
            sebelumnya = isi
            if a.uji_tolak and random.random() < 0.15:
                t, rusak = p.muatan_rusak()
                kirim(t, rusak)
                print("  [muatan rusak dikirim]")
            if time.monotonic() - terakhir_health > 30:
                kirim(p.topik("telemetry/health"), json.dumps(p.health()))
                terakhir_health = time.monotonic()
            if n % 10 == 0:
                print(f"{n} inference terkirim")
            time.sleep(1.0 / a.laju)
    except KeyboardInterrupt:
        pass

    if a.putus_kasar:
        print("Putus tanpa DISCONNECT: broker akan menerbitkan wasiat setelah ~1,5 x keep-alive.")
        os._exit(0)
    kirim(p.topik("state/online"), json.dumps(p.state("offline", "shutdown")), retain=True)
    c.disconnect()
    c.loop_stop()
    print(f"Selesai: {n} inference, offline (shutdown) diterbitkan.")


if __name__ == "__main__":
    main()
