"""Bekukan data uji (batch terakhir) + simpan hash-nya.

Urutan kerja:
    python src/buat_manifes.py
    git add hasil/manifes_uji.json hasil/manifes_uji.json.sha256
    git commit -m "Bekukan manifes himpunan uji D1"
lalu baru jalankan latih.py. Commit ini harus duluan, buat bukti ke dosen.

Manifes ga ketimpa kecuali pakai --paksa. Jangan diubah lagi setelah mulai tuning.
"""
from __future__ import annotations

import argparse
import datetime as dt

from umum import BERKAS_MANIFES, ROOT, ambil_xyg, baca_fitur, muat_konfigurasi, sha256_berkas, tulis_json, tulis_sha256, urutan_batch


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--paksa", action="store_true", help="timpa manifes yang sudah ada (hanya sebelum penyetelan!)")
    args = ap.parse_args()
    if BERKAS_MANIFES.exists() and not args.paksa:
        raise SystemExit(f"{BERKAS_MANIFES} sudah ada dan dibekukan. Tidak ditimpa.")

    cfg = muat_konfigurasi()
    df, path_fitur = baca_fitur(cfg)
    X, y, g, pengenal, fitur = ambil_xyg(df, cfg)
    urutan = urutan_batch(df, cfg)
    beku = cfg["pembagian"]["batch_uji_beku"]
    beku = urutan[-1] if beku is None else next(b for b in urutan if str(b) == str(beku))

    uji = g == beku
    label = cfg["label_urutan"]
    manifes = {
        "schema_version": "1.0",
        "dataset": "D1",
        "dataset_doi": cfg["dataset"]["doi"],
        "berkas_fitur": str(path_fitur.relative_to(ROOT)),
        "sha256_berkas_fitur": sha256_berkas(path_fitur),
        "protokol": "nested-leave-one-batch-out (lingkar luar: 5 lipatan, 1 batch utuh per lipatan; "
                    "lingkar dalam: leave-one-batch-out atas batch latih) + batch uji beku untuk model terpasang",
        "urutan_batch": [str(b) for b in urutan],
        "batch_uji": [str(beku)],
        "batch_latih": [str(b) for b in urutan if b != beku],
        "pengenal_uji": [str(v) for v in pengenal[uji]],
        "indeks_baris_uji": [int(i) for i in uji.nonzero()[0]],
        "jumlah_baris_latih": int((~uji).sum()),
        "jumlah_baris_uji": int(uji.sum()),
        "kelas_di_uji": sorted({label[i] for i in y[uji]}),
        "kelas_absen_di_uji": sorted(set(label) - {label[i] for i in y[uji]}),
        "jumlah_fitur": len(fitur),
        "seed": cfg["seed"],
        "dibekukan_pada": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "catatan": "Angka jumlah baris dihitung dari berkas, bukan dari laman UCI.",
    }
    tulis_json(BERKAS_MANIFES, manifes)
    h = tulis_sha256(BERKAS_MANIFES)
    print(f"Manifes dibekukan: batch uji = {beku} ({manifes['jumlah_baris_uji']} baris), sha256 = {h}")
    if manifes["kelas_absen_di_uji"]:
        print(f"Catatan: kelas absen di batch uji beku: {manifes['kelas_absen_di_uji']}")
    print("Sekarang commit manifes ini sebagai commit tersendiri SEBELUM menjalankan src/latih.py.")


if __name__ == "__main__":
    main()
