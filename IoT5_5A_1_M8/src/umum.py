"""Fungsi-fungsi yang dipakai bareng. Angka/parameter jangan ditaruh sini, taruh di konfigurasi.yaml."""
from __future__ import annotations

import hashlib
import json
import re
from pathlib import Path

import numpy as np
import pandas as pd
import yaml

ROOT = Path(__file__).resolve().parents[1]
DIR_DATA = ROOT / "data"
DIR_MENTAH = DIR_DATA / "mentah"
DIR_HASIL = ROOT / "hasil"
DIR_DAT = ROOT / "dok" / "dat"
BERKAS_MANIFES = DIR_HASIL / "manifes_uji.json"


def muat_konfigurasi() -> dict:
    with open(ROOT / "src" / "konfigurasi.yaml", encoding="utf-8") as f:
        return yaml.safe_load(f)


def sha256_berkas(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for blok in iter(lambda: f.read(1 << 20), b""):
            h.update(blok)
    return h.hexdigest()


def tulis_json(path: Path, isi: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        json.dump(isi, f, indent=2, ensure_ascii=False)
        f.write("\n")


def tulis_sha256(path: Path) -> str:
    # bikin file .sha256 (format sama kayak sha256sum)
    h = sha256_berkas(path)
    Path(str(path) + ".sha256").write_text(f"{h}  {path.name}\n", encoding="utf-8")
    return h


def berkas_fitur(cfg: dict) -> Path:
    nama = cfg["dataset"]["nama_berkas_fitur"]
    kandidat = sorted(DIR_MENTAH.rglob(nama))
    if not kandidat:
        raise FileNotFoundError(
            f"{nama} tidak ditemukan di {DIR_MENTAH}. Jalankan dulu: python src/muat.py --arsip <arsip_UCI.zip>"
        )
    if len(kandidat) > 1:
        raise RuntimeError(f"Lebih dari satu {nama}: {kandidat}")
    return kandidat[0]


def baca_fitur(cfg: dict) -> tuple[pd.DataFrame, Path]:
    path = berkas_fitur(cfg)
    df = pd.read_csv(path)
    df.columns = [c.strip().strip('"') for c in df.columns]
    return df, path


def kolom_fitur(df: pd.DataFrame, cfg: dict) -> list[str]:
    pola = re.compile(cfg["kolom"]["pola_fitur"])
    return [c for c in df.columns if pola.match(c)]


def urutan_batch(df: pd.DataFrame, cfg: dict) -> list:
    urutan = cfg["pembagian"]["urutan_batch"]
    nilai = list(pd.unique(df[cfg["kolom"]["grup"]]))
    if urutan is None:
        return sorted(nilai, key=lambda v: str(v))
    if sorted(map(str, urutan)) != sorted(map(str, nilai)):
        raise ValueError(f"urutan_batch di konfigurasi {urutan} tidak sama dengan nilai di data {nilai}")
    # balikin ke tipe aslinya di data (bisa int / str)
    peta = {str(v): v for v in nilai}
    return [peta[str(v)] for v in urutan]


def ambil_xyg(df: pd.DataFrame, cfg: dict):
    # X = fitur, y = nomor label (urutan ikut label_urutan), g = batch
    k = cfg["kolom"]
    label_urutan = cfg["label_urutan"]
    label = df[k["label"]].astype(str).str.strip()
    asing = sorted(set(label) - set(label_urutan))
    if asing:
        raise ValueError(
            f"Label {asing} tidak ada di label_urutan/kontrak. Perbaiki kontrak lewat usulan perubahan, "
            "jangan diterjemahkan diam-diam di kode."
        )
    fitur = kolom_fitur(df, cfg)
    X = df[fitur].to_numpy(dtype=np.float64)
    y = label.map({n: i for i, n in enumerate(label_urutan)}).to_numpy(dtype=np.int64)
    g = df[k["grup"]].to_numpy()
    pengenal = df[k["pengenal"]].to_numpy() if k["pengenal"] in df.columns else np.arange(len(df))
    return X, y, g, pengenal, fitur
