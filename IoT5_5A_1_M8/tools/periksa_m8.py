"""cek bukti buat matriks pengujian (lampiran C.1) sebelum ngumpulin M8.

cara pakai (dari folder utama):
    python tools/periksa_m8.py --arsip <zip UCI asli>
hasil: hasil/periksa_m8.txt + hasil/periksa_m8.json

yang dicek:
  T-DAT-01  hash file unduhan dihitung 2x, harus sama dengan data/checksums.sha256
  T-VAL-01  batch uji ga ada di data latih
  T-VAL-02  commit manifes uji lebih dulu dari commit hasil training
  T-VAL-03  scaler cuma belajar dari data latih (ga bocor)
  T-VAL-04  latih.py dijalanin ulang 2x di folder bersih, hasilnya harus sama persis
  T-SEC-04  scan isi repo + semua riwayat commit, cari password / token / kunci privat
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
import pandas as pd
import yaml

AKAR = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(AKAR / "src"))
from praproses import pipeline_utama  # noqa: E402

baris_laporan: list[str] = []
hasil: dict = {}


def catat(teks: str = "") -> None:
    print(teks)
    baris_laporan.append(teks)


def git(*arg: str) -> str:
    return subprocess.run(["git", *arg], cwd=AKAR, capture_output=True, text=True, check=True).stdout


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for blok in iter(lambda: f.read(1 << 20), b""):
            h.update(blok)
    return h.hexdigest()


def cek_hash(arsip: Path | None) -> None:
    catat("== T-DAT-01 hash file unduhan (2x)")
    ok = True
    for baris in open(AKAR / "data/checksums.sha256", encoding="utf-8"):
        tercatat, nama = baris.split(maxsplit=1)
        nama = nama.strip()
        if nama.endswith(".zip"):
            # zip UCI ga ikut di arsip (kegedean), dicek kalau path-nya dikasih
            path = arsip
        else:
            path = AKAR / nama
        if path is None or not path.exists():
            catat(f"  {nama}: ga ada di laptop ini, dilewati")
            continue
        h1, h2 = sha256(path), sha256(path)
        sama = h1 == h2 == tercatat
        ok &= sama
        catat(f"  {nama}: hitung1={h1[:16]} hitung2={h2[:16]} tercatat={tercatat[:16]} -> {'OK' if sama else 'BEDA'}")
    hasil["T-DAT-01"] = "LULUS" if ok else "GAGAL"


def cek_pemisahan() -> None:
    catat("== T-VAL-01 batch uji ga nyampur ke latih")
    m = json.load(open(AKAR / "hasil/manifes_uji.json", encoding="utf-8"))
    cfg = yaml.safe_load(open(AKAR / "src/konfigurasi.yaml", encoding="utf-8"))
    df = pd.read_csv(AKAR / m["berkas_fitur"])
    kol = cfg["kolom"]["grup"]
    uji = df.iloc[m["indeks_baris_uji"]]
    latih = df.drop(index=m["indeks_baris_uji"])
    irisan = set(m["batch_uji"]) & set(m["batch_latih"])
    batch_uji_benar = set(uji[kol]) == set(m["batch_uji"])
    batch_latih_bersih = not (set(latih[kol]) & set(m["batch_uji"]))
    catat(f"  batch uji {m['batch_uji']}, batch latih {m['batch_latih']}")
    catat(f"  irisan daftar batch: {sorted(irisan) or 'kosong'}")
    catat(f"  {len(uji)} baris uji semuanya dari batch uji: {batch_uji_benar}")
    catat(f"  {len(latih)} baris latih ga ada yang dari batch uji: {batch_latih_bersih}")
    hasil["T-VAL-01"] = "LULUS" if (not irisan and batch_uji_benar and batch_latih_bersih) else "GAGAL"


def cek_urutan_commit() -> None:
    catat("== T-VAL-02 manifes di-commit sebelum training")

    def commit_pertama(path: str) -> tuple[str, int]:
        out = git("log", "--reverse", "--format=%h %ct", "--", path).split("\n")[0].split()
        return out[0], int(out[1])

    m_hash, m_waktu = commit_pertama("hasil/manifes_uji.json")
    t_hash, t_waktu = commit_pertama("hasil/metrik_P1.json")
    urut = git("rev-list", "--reverse", "HEAD").split()
    m_pos = next(i for i, c in enumerate(urut) if c.startswith(m_hash))
    t_pos = next(i for i, c in enumerate(urut) if c.startswith(t_hash))
    catat(f"  manifes pertama di commit {m_hash} (urutan ke-{m_pos + 1})")
    catat(f"  metrik pertama di commit {t_hash} (urutan ke-{t_pos + 1})")
    hasil["T-VAL-02"] = "LULUS" if (m_pos < t_pos and m_waktu <= t_waktu) else "GAGAL"


def cek_bocor() -> None:
    catat("== T-VAL-03 scaler cuma dari data latih")
    m = json.load(open(AKAR / "hasil/manifes_uji.json", encoding="utf-8"))
    cfg = yaml.safe_load(open(AKAR / "src/konfigurasi.yaml", encoding="utf-8"))
    df = pd.read_csv(AKAR / m["berkas_fitur"])
    pola = re.compile(cfg["kolom"]["pola_fitur"])
    fitur = [k for k in df.columns if pola.match(k)]
    kol_label = cfg["kolom"]["label"]
    latih = df.drop(index=m["indeks_baris_uji"])
    pipe = pipeline_utama(cfg).set_params(klf__shrinkage=0.05)
    pipe.fit(latih[fitur].to_numpy(float), latih[kol_label].astype(str).to_numpy())
    rerata_skala = pipe.named_steps["skala"].mean_
    sama_latih = np.allclose(rerata_skala, latih[fitur].to_numpy(float).mean(axis=0))
    sama_semua = np.allclose(rerata_skala, df[fitur].to_numpy(float).mean(axis=0))
    catat(f"  rerata scaler = rerata data latih: {sama_latih}")
    catat(f"  rerata scaler = rerata semua data (harusnya False): {sama_semua}")
    hasil["T-VAL-03"] = "LULUS" if (sama_latih and not sama_semua) else "GAGAL"


def cek_ulang() -> None:
    catat("== T-VAL-04 training diulang 2x, seed sama")
    dibanding = ["hasil/metrik_P1.json", "hasil/skor_per_lipatan.csv",
                 "hasil/matriks_kerancuan_utama.csv", "hasil/matriks_kerancuan_garis_dasar.csv"]
    ok = True
    for ke in (1, 2):
        with tempfile.TemporaryDirectory() as tmp:
            salinan = Path(tmp) / "repo"
            arsip = subprocess.run(["git", "archive", "HEAD"], cwd=AKAR, capture_output=True, check=True).stdout
            salinan.mkdir()
            subprocess.run(["tar", "-x", "-C", str(salinan)], input=arsip, check=True)
            shutil.copytree(AKAR / "data/mentah", salinan / "data/mentah", dirs_exist_ok=True)
            subprocess.run([sys.executable, "src/latih.py"], cwd=salinan, capture_output=True, check=True)
            for f in dibanding:
                sama = (salinan / f).read_bytes() == (AKAR / f).read_bytes()
                ok &= sama
                catat(f"  jalan {ke}: {f} {'sama persis' if sama else 'BEDA'}")
    hasil["T-VAL-04"] = "LULUS" if ok else "GAGAL"


def cek_kredensial() -> None:
    catat("== T-SEC-04 scan kredensial (isi repo + semua riwayat commit)")
    pola = {
        "kunci privat": re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----"),
        # nilai "..." / "<isi>" itu contoh di teks cara pakai, bukan password beneran
        "password terisi": re.compile(r"(?i)(pass(word)?|pwd)\w*\s*[:=]\s*\"(?!\.\.\.\"|<)[^\"\s]{3,}\""),
        "token terisi": re.compile(r"(?i)(token|secret|api_?key)\w*\s*[:=]\s*\"(?!\.\.\.\"|<)[^\"\s]{8,}\""),
    }
    teks_riwayat = git("log", "-p", "--all", "--no-color")
    temuan = []
    for nama, p in pola.items():
        for baris in teks_riwayat.splitlines():
            if baris.startswith(("+", "-")) and p.search(baris):
                temuan.append(f"{nama}: {baris[:60]}...")
    berkas_terlarang = {"firmware/src/config.rs", "rahasia.toml", ".env"}
    pernah = set(git("log", "--all", "--name-only", "--format=").split())
    kena = sorted(pernah & berkas_terlarang)
    catat(f"  commit yang dicek: {len(git('rev-list', '--all').split())}")
    catat(f"  pola password/token/kunci yang ketemu: {len(temuan)}")
    for t in temuan:
        catat(f"    {t}")
    catat(f"  file rahasia yang pernah ke-commit: {kena or 'ga ada'}")
    hasil["T-SEC-04"] = "LULUS" if not temuan and not kena else "GAGAL"


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--arsip", type=Path, help="zip UCI asli (opsional, buat T-DAT-01)")
    a = ap.parse_args()
    catat(f"periksa_m8 di commit {git('rev-parse', '--short', 'HEAD').strip()}")
    cek_hash(a.arsip)
    cek_pemisahan()
    cek_urutan_commit()
    cek_bocor()
    cek_ulang()
    cek_kredensial()
    catat()
    for k, v in hasil.items():
        catat(f"{k}: {v}")
    (AKAR / "hasil/periksa_m8.txt").write_text("\n".join(baris_laporan) + "\n", encoding="utf-8")
    (AKAR / "hasil/periksa_m8.json").write_text(json.dumps(hasil, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
