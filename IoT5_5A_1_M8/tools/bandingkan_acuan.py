"""Cek hasil uji vektor acuan (dari papan / uji_host) lulus ambang atau nggak.

cara pakai:
    python tools/bandingkan_acuan.py hasil/uji_acuan_papan.csv
    python tools/bandingkan_acuan.py hasil/uji_acuan_host.csv

format baris: id,label_python_idx,label_rust_idx,selisih_skor_maks
baris lain diabaikan, jadi log serial mentah langsung bisa dipakai.
hasil: hasil/ringkasan_<nama>.json
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
from umum import DIR_HASIL, muat_konfigurasi, sha256_berkas, tulis_json  # noqa: E402


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    path = Path(sys.argv[1])
    cfg = muat_konfigurasi()
    ang = cfg["ambang_kesetaraan"]
    label = cfg["label_urutan"]

    semua = path.read_text(encoding="utf-8", errors="replace").splitlines()
    sesi = [i for i, t in enumerate(semua) if t.strip().startswith("# UJI_ACUAN mulai")]
    if len(sesi) > 1:
        print(f"PERINGATAN: log memuat {len(sesi)} sesi boot; hanya sesi TERAKHIR yang dipakai.")
    if sesi:
        semua = semua[sesi[-1]:]
    baris = []
    for teks in semua:
        bag = teks.strip().split(",")
        if len(bag) == 4 and bag[0].isdigit():
            baris.append((int(bag[0]), int(bag[1]), int(bag[2]), float(bag[3])))
    if not baris:
        raise SystemExit("Tidak ada baris data berformat id,label_python_idx,label_rust_idx,selisih_skor_maks")

    ids = [b[0] for b in baris]
    s = np.array([b[3] for b in baris])
    beda = [b for b in baris if b[1] != b[2]]
    lolos = bool(s.max() <= ang["selisih_skor_maks"] and len(beda) <= ang["beda_label_maks"])
    ringkasan = {
        "sumber": str(path),
        "sha256_sumber": sha256_berkas(path),
        "jumlah_vektor": len(baris),
        "id_hilang": sorted(set(range(max(ids) + 1)) - set(ids)),
        "selisih_skor_maks": float(s.max()),
        "selisih_skor_rerata": float(s.mean()),
        "jumlah_beda_label": len(beda),
        "rincian_beda_label": [{"id": b[0], "python": label[b[1]], "rust": label[b[2]]} for b in beda],
        "ambang": ang,
        "status": "LULUS" if lolos else "GAGAL",
    }
    tujuan = DIR_HASIL / f"ringkasan_{path.stem}.json"
    tulis_json(tujuan, ringkasan)
    print(f"{ringkasan['status']}: {len(baris)} vektor, selisih maks {s.max():.3e}, beda label {len(beda)} -> {tujuan}")


if __name__ == "__main__":
    main()
