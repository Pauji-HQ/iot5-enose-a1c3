"""Latih + validasi silang (leave-one-batch-out, bersarang), lalu latih model final.

Jalankan SETELAH manifes di-commit:
    python src/latih.py

Hasil yang keluar:
    hasil/skor_per_lipatan.csv, hasil/metrik_P1.json
    hasil/matriks_kerancuan_utama.csv, hasil/matriks_kerancuan_garis_dasar.csv
    hasil/model_P1.joblib (+ .sha256)  -> model yang dipasang ke ESP32
    hasil/lingkungan.txt               -> versi python & library
    dok/dat/skor_per_lipatan.dat       -> buat gnuplot
"""
from __future__ import annotations

import json
import platform
import sys
import warnings
from importlib import metadata

import joblib
import numpy as np
import pandas as pd
from sklearn.model_selection import GridSearchCV, LeaveOneGroupOut

from evaluasi import matriks_kerancuan, metrik_lipatan, ringkas
from praproses import grid_utama, pipeline_garis_dasar, pipeline_utama
from umum import (BERKAS_MANIFES, DIR_DAT, DIR_HASIL, ambil_xyg, baca_fitur, muat_konfigurasi,
                  sha256_berkas, tulis_json, tulis_sha256, urutan_batch)

warnings.filterwarnings("ignore", message=".*y_pred contains classes not in y_true.*")
warnings.filterwarnings("ignore", message="Only one sample available.*")  # muncul kalau ada kelas cuma 1 sampel di lipatan, aman


def periksa_manifes(path_fitur) -> dict:
    if not BERKAS_MANIFES.exists():
        raise SystemExit("Manifes belum ada. Jalankan src/buat_manifes.py lalu commit sebelum melatih.")
    tercatat = open(str(BERKAS_MANIFES) + ".sha256", encoding="utf-8").read().split()[0]
    if sha256_berkas(BERKAS_MANIFES) != tercatat:
        raise SystemExit("Hash manifes_uji.json tidak cocok dengan .sha256: manifes berubah setelah dibekukan.")
    m = json.loads(BERKAS_MANIFES.read_text(encoding="utf-8"))
    if sha256_berkas(path_fitur) != m["sha256_berkas_fitur"]:
        raise SystemExit("Hash berkas fitur berbeda dengan yang tercatat di manifes.")
    return m


def model_utama_tersetel(cfg, X, y, g) -> GridSearchCV:
    # cari shrinkage terbaik, cuma pakai batch latih (batch uji luar ga ikut)
    gs = GridSearchCV(pipeline_utama(cfg), grid_utama(cfg), scoring="f1_macro",
                      cv=LeaveOneGroupOut(), refit=True, error_score="raise")
    gs.fit(X, y, groups=g)
    return gs


def main() -> None:
    cfg = muat_konfigurasi()
    np.random.seed(cfg["seed"])
    df, path_fitur = baca_fitur(cfg)
    manifes = periksa_manifes(path_fitur)
    X, y, g, pengenal, fitur = ambil_xyg(df, cfg)
    label = cfg["label_urutan"]
    K = len(label)
    urutan = urutan_batch(df, cfg)

    # lingkar luar: tiap putaran 1 batch jadi data uji
    baris, cm_u, cm_d = [], np.zeros((K, K), int), np.zeros((K, K), int)
    for i, b in enumerate(urutan, start=1):
        uji = g == b
        Xl, yl, gl, Xu, yu = X[~uji], y[~uji], g[~uji], X[uji], y[uji]

        dasar = pipeline_garis_dasar(cfg).fit(Xl, yl)
        pd_dasar = dasar.predict(Xu)
        gs = model_utama_tersetel(cfg, Xl, yl, gl)
        pd_utama = gs.predict(Xu)

        mu, md = metrik_lipatan(yu, pd_utama), metrik_lipatan(yu, pd_dasar)
        cm_u += matriks_kerancuan(yu, pd_utama, K)
        cm_d += matriks_kerancuan(yu, pd_dasar, K)
        baris.append({
            "lipatan": i,
            "batch_uji": str(b),
            "n_latih": int((~uji).sum()),
            "n_uji": int(uji.sum()),
            "macro_f1_utama": mu["macro_f1"],
            "balanced_acc_utama": mu["balanced_accuracy"],
            "akurasi_utama": mu["akurasi"],
            "macro_f1_dasar": md["macro_f1"],
            "balanced_acc_dasar": md["balanced_accuracy"],
            "akurasi_dasar": md["akurasi"],
            "shrinkage_terpilih": gs.best_params_["klf__shrinkage"],
            "kelas_absen_uji": ";".join(label[k] for k in range(K) if k not in set(yu)),
            "kelas_absen_latih": ";".join(label[k] for k in range(K) if k not in set(yl)),
        })
        print(f"Lipatan {i} (uji={b}, n={uji.sum()}): Macro-F1 utama {mu['macro_f1']:.3f} | dasar {md['macro_f1']:.3f}")

    skor = pd.DataFrame(baris)
    DIR_HASIL.mkdir(exist_ok=True)
    skor.to_csv(DIR_HASIL / "skor_per_lipatan.csv", index=False)
    DIR_DAT.mkdir(parents=True, exist_ok=True)
    with open(DIR_DAT / "skor_per_lipatan.dat", "w", encoding="utf-8") as f:
        f.write("# Sumber: hasil/skor_per_lipatan.csv (dibangkitkan src/latih.py)\n")
        f.write("# lipatan macro_f1_utama balanced_acc_utama macro_f1_garis_dasar\n")
        for r in baris:
            f.write(f"{r['lipatan']} {r['macro_f1_utama']:.6f} {r['balanced_acc_utama']:.6f} {r['macro_f1_dasar']:.6f}\n")
    for nama, cm in (("utama", cm_u), ("garis_dasar", cm_d)):
        pd.DataFrame(cm, index=[f"acuan:{n}" for n in label], columns=[f"prediksi:{n}" for n in label]) \
          .to_csv(DIR_HASIL / f"matriks_kerancuan_{nama}.csv")

    # model final: dilatih dari 4 batch latih, dites sekali ke batch uji beku
    uji = np.zeros(len(y), bool)
    uji[manifes["indeks_baris_uji"]] = True
    if cfg["model"]["terpasang"] == "utama":
        gs = model_utama_tersetel(cfg, X[~uji], y[~uji], g[~uji])
        model, info = gs.best_estimator_, {"jenis": "LDA-shrinkage", "shrinkage": gs.best_params_["klf__shrinkage"]}
    else:
        model = pipeline_garis_dasar(cfg).fit(X[~uji], y[~uji])
        info = {"jenis": "regresi-logistik", "C": cfg["model"]["garis_dasar"]["C"]}
    m_beku = metrik_lipatan(y[uji], model.predict(X[uji]))
    joblib.dump({"model": model, "fitur": fitur, "label_urutan": label, "info": info,
                 "manifes_sha256": sha256_berkas(BERKAS_MANIFES)}, DIR_HASIL / "model_P1.joblib")
    h_model = tulis_sha256(DIR_HASIL / "model_P1.joblib")

    metrik = {
        "tugas": "P1",
        "dataset": "D1",
        "protokol": manifes["protokol"],
        "manifes_sha256": sha256_berkas(BERKAS_MANIFES),
        "seed": cfg["seed"],
        "catatan_macro_f1": "Macro-F1 dihitung atas kelas yang hadir di lipatan uji; kelas absen dicatat per lipatan.",
        "utama": {
            "macro_f1": ringkas(skor["macro_f1_utama"].tolist()),
            "balanced_accuracy": ringkas(skor["balanced_acc_utama"].tolist()),
            "akurasi": ringkas(skor["akurasi_utama"].tolist()),
        },
        "garis_dasar": {
            "macro_f1": ringkas(skor["macro_f1_dasar"].tolist()),
            "balanced_accuracy": ringkas(skor["balanced_acc_dasar"].tolist()),
            "akurasi": ringkas(skor["akurasi_dasar"].tolist()),
        },
        "per_lipatan": baris,
        "model_terpasang": {
            **info,
            "batch_latih": manifes["batch_latih"],
            "batch_uji_beku": manifes["batch_uji"],
            "metrik_batch_uji_beku_f32": m_beku,
            "sha256_model": h_model,
        },
    }
    tulis_json(DIR_HASIL / "metrik_P1.json", metrik)

    paket = ["numpy", "pandas", "scikit-learn", "scipy", "joblib", "PyYAML"]
    with open(DIR_HASIL / "lingkungan.txt", "w", encoding="utf-8") as f:
        f.write(f"python {sys.version.split()[0]}\nplatform {platform.platform()}\n")
        for p in paket:
            try:
                f.write(f"{p} {metadata.version(p)}\n")
            except metadata.PackageNotFoundError:
                f.write(f"{p} TIDAK TERPASANG\n")

    u, d = metrik["utama"]["macro_f1"], metrik["garis_dasar"]["macro_f1"]
    print(f"\nMacro-F1 utama  : {u['rerata']:.3f} ± {u['simpangan_baku']:.3f}  (per lipatan {np.round(u['per_lipatan'], 3)})")
    print(f"Macro-F1 dasar  : {d['rerata']:.3f} ± {d['simpangan_baku']:.3f}  (per lipatan {np.round(d['per_lipatan'], 3)})")
    print(f"Model terpasang : {info} | Macro-F1 batch uji beku {m_beku['macro_f1']:.3f}")


if __name__ == "__main__":
    main()
