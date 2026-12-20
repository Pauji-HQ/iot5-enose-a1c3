"""Ekstrak zip D1, catat hash tiap file, terus bikin kartu data.

    python src/muat.py --arsip path/ke/gas+sensor+array+under+flow+modulation.zip

Hasilnya di data/mentah/, data/checksums.sha256, sama data/kartu_data_D1.md
(bagian yang ada tulisan ISI diisi manual).
"""
from __future__ import annotations

import argparse
import datetime as dt
import shutil
import zipfile
from pathlib import Path

import numpy as np
import pandas as pd

from umum import DIR_DATA, DIR_MENTAH, ROOT, ambil_xyg, baca_fitur, kolom_fitur, muat_konfigurasi, sha256_berkas


def ekstrak(arsip: Path) -> None:
    if DIR_MENTAH.exists():
        shutil.rmtree(DIR_MENTAH)
    DIR_MENTAH.mkdir(parents=True)
    antrean = [arsip]
    while antrean:
        z = antrean.pop()
        tujuan = DIR_MENTAH if z == arsip else z.with_suffix("")
        with zipfile.ZipFile(z) as zf:
            for nama in zf.namelist():
                p = (tujuan / nama).resolve()
                if not str(p).startswith(str(DIR_MENTAH.resolve())):
                    raise RuntimeError(f"Jalur mencurigakan di arsip: {nama}")
            zf.extractall(tujuan)
        # zip di dalam zip, ekstrak juga
        for dalam in tujuan.rglob("*.zip"):
            if dalam not in antrean and dalam != z:
                antrean.append(dalam)


def tulis_checksums(arsip: Path) -> list[tuple[str, str, int]]:
    baris = [(sha256_berkas(arsip), arsip.name, arsip.stat().st_size)]
    for p in sorted(DIR_MENTAH.rglob("*")):
        if p.is_file():
            baris.append((sha256_berkas(p), str(p.relative_to(ROOT)), p.stat().st_size))
    with open(DIR_DATA / "checksums.sha256", "w", encoding="utf-8") as f:
        for h, nama, _ in baris:
            f.write(f"{h}  {nama}\n")
    return baris


def tabel_md(df: pd.DataFrame) -> str:
    kol = [str(c) for c in df.columns]
    out = ["| " + " | ".join(kol) + " |", "|" + "---|" * len(kol)]
    for _, r in df.iterrows():
        out.append("| " + " | ".join(str(v) for v in r.tolist()) + " |")
    return "\n".join(out)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--arsip", required=True, type=Path, help="arsip .zip resmi dari laman UCI")
    args = ap.parse_args()

    cfg = muat_konfigurasi()
    ds, k, meta = cfg["dataset"], cfg["kolom"], cfg["metadata_laman"]

    ekstrak(args.arsip)
    berkas = tulis_checksums(args.arsip)
    df, path_fitur = baca_fitur(cfg)

    fitur = kolom_fitur(df, cfg)
    nonfitur = [c for c in df.columns if c not in fitur]
    n_baris = len(df)
    hilang = int(df[fitur].isna().sum().sum())
    tak_hingga = int(np.isinf(df[fitur].to_numpy(dtype=float)).sum())
    baris_buang = int(df[fitur].isna().any(axis=1).sum())

    lab = df[k["label"]].astype(str).str.strip()
    dist = lab.value_counts().rename_axis("label").reset_index(name="jumlah_hitung")
    dist["jumlah_laman"] = dist["label"].map(meta["jumlah_per_kelas"]).fillna("-")
    dist = dist.sort_values("label").reset_index(drop=True)
    silang = pd.crosstab(df[k["grup"]], lab)
    silang.insert(0, "batch", silang.index)

    # cek label sama dengan kontrak, kalau beda langsung error
    _ = ambil_xyg(df, cfg)

    selisih = []
    if n_baris != meta["jumlah_seri"]:
        selisih.append(f"Jumlah seri: hitung {n_baris}, laman {meta['jumlah_seri']}")
    if len(fitur) != meta["jumlah_atribut_fitur"]:
        selisih.append(f"Jumlah atribut fitur: hitung {len(fitur)}, laman {meta['jumlah_atribut_fitur']}")
    n_batch = df[k["grup"]].nunique()
    if n_batch != meta["jumlah_batch"]:
        selisih.append(f"Jumlah batch: hitung {n_batch}, laman {meta['jumlah_batch']}")
    for _, r in dist.iterrows():
        if r["jumlah_laman"] != "-" and int(r["jumlah_laman"]) != int(r["jumlah_hitung"]):
            selisih.append(f"Kelas {r['label']}: hitung {r['jumlah_hitung']}, laman {r['jumlah_laman']}")
    termin = min(dist["jumlah_hitung"])
    kelas_jarang = ", ".join(dist.loc[dist["jumlah_hitung"] == termin, "label"])

    berkas_md = "\n".join(f"| `{n}` | {u:,} | `{h}` |" for h, n, u in berkas)
    md = f"""# Kartu Data D1 — {ds['nama_resmi']}

Dibangkitkan oleh `src/muat.py` pada {dt.datetime.now(dt.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')}.
Angka pada K2–K6 adalah hasil hitungan sendiri dari berkas, bukan kutipan laman.

## K1. Identitas
| Butir | Isi |
|---|---|
| Nama resmi | {ds['nama_resmi']} |
| Tautan | {ds['url']} |
| DOI | {ds['doi']} |
| Lisensi | {ds['lisensi']} |
| Donatur | {ds['donatur']} |
| Tanggal unduh | {ds['tanggal_unduh'] or '[ISI di konfigurasi.yaml]'} |
| Artikel asal | Ziyatdinov dkk., Sensors and Actuators B 206 (2015) 538–547 |

## K2. Berkas dan hash SHA-256
| Berkas | Ukuran (byte) | SHA-256 |
|---|---|---|
{berkas_md}

Berkas fitur yang dipakai: `{path_fitur.relative_to(ROOT)}`.

## K3. Jumlah terbaca
- Baris (seri waktu): **{n_baris}**
- Kolom total: {df.shape[1]} — kolom fitur: **{len(fitur)}**, kolom non-fitur: {len(nonfitur)}
- Batch: {n_batch}

## K4. Kolom
- Non-fitur: {', '.join(f'`{c}`' for c in nonfitur)}
- Masukan model: {len(fitur)} kolom berpola `{k['pola_fitur']}` (contoh: {', '.join(f'`{c}`' for c in fitur[:4])}, …)
- Target: `{k['label']}`
- Pengenal kelompok (satuan pembagian): `{k['grup']}`
- Pengenal sampel: `{k['pengenal']}`
- Satuan fitur: [ISI dari dokumentasi di dalam arsip — fitur diturunkan dari respons ternormalisasi (R(t)−R0)/R0 setelah penapisan; periksa README arsip]

## K5. Distribusi kelas
{tabel_md(dist)}

Kelas paling jarang: **{kelas_jarang}** ({termin} sampel).

Sebaran kelas per batch (penting untuk membaca kelas yang absen pada lipatan uji):

{tabel_md(silang.reset_index(drop=True))}

## K6. Nilai hilang dan baris dibuang
- Nilai hilang pada kolom fitur: {hilang}
- Nilai tak hingga pada kolom fitur: {tak_hingga}
- Baris yang memuat nilai hilang: {baris_buang} (tidak dibuang otomatis; bila > 0, putuskan dan catat alasannya di sini)

## K7. Variabel pengelompokan
`{k['grup']}`. Lima batch diambil pada empat hari berbeda; kondisi lingkungan hari pengambilan ikut tercetak
pada respons sensor. Membagi per baris akan menaruh sampel dari batch yang sama di sisi latih dan uji
(kebocoran kelompok). Karena itu satuan pembagian adalah batch utuh (Leave-One-Batch-Out / GroupKFold).

## K8. Selisih terhadap metadata laman UCI
{chr(10).join('- ' + s for s in selisih) if selisih else '- Tidak ada selisih pada jumlah seri, jumlah atribut fitur, jumlah batch, dan jumlah per kelas.'}
"""
    (DIR_DATA / "kartu_data_D1.md").write_text(md, encoding="utf-8")
    print(f"OK: {n_baris} baris, {len(fitur)} fitur, {n_batch} batch. Selisih terhadap laman: {len(selisih)}")
    print("Ditulis: data/checksums.sha256, data/kartu_data_D1.md")


if __name__ == "__main__":
    main()
