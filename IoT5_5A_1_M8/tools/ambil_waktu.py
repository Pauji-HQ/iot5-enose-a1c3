"""Ambil data waktu inferensi dari log serial ESP32.

cara pakai: python tools/ambil_waktu.py log_serial.txt
yang dibaca baris `waktu_us,<ulangan>,<us>` (keluar pas UJI_SAAT_BOOT = true)
hasil: hasil/waktu_inferensi.csv, dok/dat/waktu_inferensi.dat, hasil/ringkasan_waktu_inferensi.json
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
from umum import DIR_DAT, DIR_HASIL, muat_konfigurasi, sha256_berkas, tulis_json  # noqa: E402


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    log = Path(sys.argv[1])
    semua = log.read_text(encoding="utf-8", errors="replace").splitlines()
    sesi = [i for i, t in enumerate(semua) if t.strip().startswith("# WAKTU mulai")]
    if len(sesi) > 1:
        print(f"PERINGATAN: log memuat {len(sesi)} sesi boot; hanya sesi TERAKHIR yang dipakai.")
    if sesi:
        semua = semua[sesi[-1]:]
    data = []
    for t in semua:
        b = t.strip().split(",")
        if len(b) == 3 and b[0] == "waktu_us" and b[1].isdigit():
            data.append((int(b[1]), int(b[2])))
    if not data:
        raise SystemExit("Tidak ada baris waktu_us di log.")
    data.sort()
    us = np.array([d[1] for d in data], dtype=float)
    panas = us[1:] if len(us) > 1 else us
    DIR_HASIL.mkdir(exist_ok=True)
    with open(DIR_HASIL / "waktu_inferensi.csv", "w", encoding="utf-8") as f:
        f.write("ulangan,waktu_us,cache\n")
        for u, v in data:
            f.write(f"{u},{v},{'dingin' if u == 0 else 'panas'}\n")
    # data CDF buat grafik gnuplot
    DIR_DAT.mkdir(parents=True, exist_ok=True)
    s = np.sort(panas)
    with open(DIR_DAT / "waktu_inferensi.dat", "w", encoding="utf-8") as f:
        f.write("# Sumber: hasil/waktu_inferensi.csv (cache panas). Kolom: waktu_us proporsi_kumulatif\n")
        for i, v in enumerate(s, 1):
            f.write(f"{v:.0f} {i / len(s):.6f}\n")
    cfg = muat_konfigurasi()
    ring = {
        "sumber_log": str(log),
        "sha256_log": sha256_berkas(log),
        "jumlah_ulangan": len(us),
        "ulangan_0_cache_dingin_us": float(us[0]),
        "cache_panas": {
            "median_us": float(np.median(panas)),
            "p95_us": float(np.percentile(panas, 95)),
            "maks_us": float(panas.max()),
        },
        "batas_rancangan_ms": cfg["anggaran"]["waktu_inferensi_ms"],
        "frekuensi_cpu": "[ISI dari baris '# WAKTU mulai' di log]",
    }
    ring["lolos_batas"] = ring["cache_panas"]["p95_us"] <= cfg["anggaran"]["waktu_inferensi_ms"] * 1000
    tulis_json(DIR_HASIL / "ringkasan_waktu_inferensi.json", ring)
    c = ring["cache_panas"]
    print(f"{len(us)} ulangan | median {c['median_us']:.0f} us | p95 {c['p95_us']:.0f} us | maks {c['maks_us']:.0f} us")


if __name__ == "__main__":
    main()
