"""Kuantisasi model ke int8, terus tulis ke file Rust + bikin vektor acuan.

    python tools/ekspor_bobot.py

yang dihasilkan:
    firmware/src/model.rs          angka model (jangan diedit tangan, jalankan ulang skrip ini aja)
    firmware/src/vektor_acuan.rs   100 vektor uji + jawaban dari python
    firmware/src/replay_d1.rs      semua data D1 buat mode replay
    hasil/bobot_P1.bin (+.sha256)  hash file ini yang dikirim sebagai model_sha256 di MQTT
    hasil/vektor_acuan.csv
    hasil/dampak_kuantisasi.json   f32 vs int8 (kolom papan diisi habis tes di papan)

catatan: bobot int8, 1 skala buat semua. skala fitur, jumlahan, softmax tetap f32.
inferensi_referensi() dibikin urutannya sama persis kayak inferensi.rs,
jadi kalau ada selisih paling cuma dari expf.
"""
from __future__ import annotations

import json
import struct
import sys
from pathlib import Path

import joblib
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
from evaluasi import metrik_lipatan  # noqa: E402
from umum import (BERKAS_MANIFES, DIR_HASIL, ROOT, ambil_xyg, baca_fitur, muat_konfigurasi,  # noqa: E402
                  sha256_berkas, tulis_json, tulis_sha256)

F32 = np.float32
BIAS_KELAS_ABSEN = F32(-1.0e4)   # kelas yg ga ada di data latih, dikasih bias minus gede biar skornya ~0


def ambil_linier(paket: dict, K: int):
    # ambil rerata, 1/std, W, b dari pipeline sklearn
    model = paket["model"]
    skala, klf = model.named_steps["skala"], model.named_steps["klf"]
    coef, intercept = np.asarray(klf.coef_, float), np.asarray(klf.intercept_, float)
    if coef.shape[0] != len(klf.classes_):
        raise RuntimeError("Model biner/berbentuk lain tidak didukung eksportir ini (P1 adalah 12 kelas).")
    F = coef.shape[1]
    W = np.zeros((K, F))
    b = np.full(K, float(BIAS_KELAS_ABSEN))
    for baris, k in enumerate(klf.classes_):
        W[int(k)], b[int(k)] = coef[baris], intercept[baris]
    return model, skala.mean_.astype(F32), (1.0 / skala.scale_).astype(F32), W, b.astype(F32), list(klf.classes_)


def kuantisasi(W: np.ndarray):
    s = np.abs(W).max() / 127.0
    s = F32(s if s > 0 else 1.0)
    Wq = np.clip(np.round(W / s), -127, 127).astype(np.int8)
    return Wq, s


def softmax_f32(l: np.ndarray) -> np.ndarray:
    m = l.max()
    e = np.exp((l - m).astype(F32)).astype(F32)
    s = F32(0.0)
    for v in e:                       # dijumlah satu-satu, sama kayak di rust
        s = F32(s + v)
    return (e / s).astype(F32)


def inferensi_referensi(x, rerata, inv, Wq, s, b) -> np.ndarray:
    # versi python dari inferensi.rs, urutan hitungnya disamain
    z = ((x.astype(F32) - rerata) * inv).astype(F32)
    Wf = Wq.astype(F32)
    acc = np.zeros(Wq.shape[0], F32)
    for j in range(Wq.shape[1]):      # urut per fitur, biar hasilnya sama dgn rust
        acc = (acc + (Wf[:, j] * z[j]).astype(F32)).astype(F32)
    logit = ((acc * s).astype(F32) + b).astype(F32)
    return softmax_f32(logit)


def f32_rs(v) -> str:
    return f"{float(F32(v)):.9e}"


def larik_rs(a) -> str:
    return "[" + ", ".join(f32_rs(v) for v in a) + "]"


def blob_bobot(rerata, inv, Wq, s, b) -> bytes:
    K, F = Wq.shape
    return (struct.pack("<II", F, K) + rerata.astype("<f4").tobytes() + inv.astype("<f4").tobytes()
            + Wq.astype(np.int8).tobytes() + struct.pack("<f", float(s)) + b.astype("<f4").tobytes())


def main() -> None:
    cfg = muat_konfigurasi()
    label = cfg["label_urutan"]
    K = len(label)
    paket = joblib.load(DIR_HASIL / "model_P1.joblib")
    model, rerata, inv, W, b, kelas_model = ambil_linier(paket, K)
    F = W.shape[1]

    df, _ = baca_fitur(cfg)
    X, y, g, pengenal, fitur = ambil_xyg(df, cfg)
    if fitur != paket["fitur"]:
        raise RuntimeError("Urutan kolom fitur berbeda dengan saat pelatihan.")

    # cek dulu W x + b hasilnya sama dengan predict_proba sklearn
    p_sk = model.predict_proba(X)
    z64 = (X - model.named_steps["skala"].mean_) / model.named_steps["skala"].scale_
    l64 = z64 @ W.T + b.astype(float)
    p_rek = np.exp(l64 - l64.max(1, keepdims=True))
    p_rek /= p_rek.sum(1, keepdims=True)
    selisih_rek = float(np.abs(p_rek[:, kelas_model] - p_sk).max())
    if selisih_rek > 1e-6:
        raise RuntimeError(f"Rekonstruksi W x + b tidak sama dengan predict_proba (selisih {selisih_rek:.2e}).")

    Wq, s = kuantisasi(W)

    # cek muat di anggaran memori atau nggak
    bobot_byte = 2 * F * 4 + K * F + 4 + K * 4
    penyangga_byte = F * 4 + 2 * K * 4
    ang = cfg["anggaran"]
    lolos_anggaran = bobot_byte <= ang["bobot_byte"] and penyangga_byte <= ang["penyangga_kerja_byte"]
    if not lolos_anggaran:
        raise SystemExit(f"GERBANG G3 GAGAL: bobot {bobot_byte} B / penyangga {penyangga_byte} B melampaui anggaran {ang}.")

    # bandingin f32 vs int8 di batch uji
    uji = np.zeros(len(y), bool)
    uji[json.loads(BERKAS_MANIFES.read_text(encoding="utf-8"))["indeks_baris_uji"]] = True
    pred_f32 = model.predict(X[uji])
    skor_int8 = np.array([inferensi_referensi(x, rerata, inv, Wq, s, b) for x in X[uji]])
    pred_int8 = skor_int8.argmax(1)
    p_f32_penuh = np.zeros((uji.sum(), K))
    p_f32_penuh[:, kelas_model] = p_sk[uji]

    blob = blob_bobot(rerata, inv, Wq, s, b)
    (DIR_HASIL / "bobot_P1.bin").write_bytes(blob)
    h_bobot = tulis_sha256(DIR_HASIL / "bobot_P1.bin")
    model_id = f"P1-{'lda' if paket['info']['jenis'].startswith('LDA') else 'logreg'}-v1"

    tulis_json(DIR_HASIL / "dampak_kuantisasi.json", {
        "batch_uji_beku": json.loads(BERKAS_MANIFES.read_text(encoding="utf-8"))["batch_uji"],
        "python_f32": metrik_lipatan(y[uji], pred_f32),
        "simulasi_int8": metrik_lipatan(y[uji], pred_int8),
        "papan_int8": None,
        "beda_label_f32_vs_int8": int((pred_f32 != pred_int8).sum()),
        "selisih_skor_maks_f32_vs_int8": float(np.abs(p_f32_penuh - skor_int8).max()),
        "ukuran_bobot_byte": {"python_f32": 2 * F * 4 + K * F * 4 + K * 4, "int8": bobot_byte},
        "penyangga_kerja_byte": penyangga_byte,
        "anggaran": ang,
        "skala_bobot": float(s),
        "sha256_bobot": h_bobot,
    })

    # vektor acuan buat tes kesamaan di papan
    rng = np.random.default_rng(cfg["seed"])
    vektor, asal, acuan = [], [], []
    for i in np.r_[np.where(uji)[0], np.where(~uji)[0]]:
        vektor.append(X[i]); asal.append("uji_beku" if uji[i] else "latih"); acuan.append(int(y[i]))
    mu, sd = X.mean(0), X.std(0)
    for nama, v in (("sintetis_min", X.min(0)), ("sintetis_maks", X.max(0)), ("sintetis_rerata", mu),
                    ("sintetis_nol", np.zeros(F)), ("sintetis_plus3sd", mu + 3 * sd), ("sintetis_minus3sd", mu - 3 * sd)):
        vektor.append(v); asal.append(nama); acuan.append(-1)
    jarang = np.where(np.isin(y, np.argsort(np.bincount(y, minlength=K))[:3]))[0]
    while len(vektor) < cfg["vektor_acuan"]["jumlah_min"]:
        i = rng.choice(jarang); j = rng.integers(len(X)); t = rng.uniform(0, 1)
        vektor.append((1 - t) * X[i] + t * X[j]); asal.append("sintetis_interpolasi"); acuan.append(-1)
    V = np.asarray(vektor).astype(F32)
    S = np.array([inferensi_referensi(v, rerata, inv, Wq, s, b) for v in V])
    L = S.argmax(1)

    kepala = ["id", "asal", "label_acuan_idx"] + [f"x{j}" for j in range(F)] + [f"skor{k}" for k in range(K)] + ["label_python_idx"]
    with open(DIR_HASIL / "vektor_acuan.csv", "w", encoding="utf-8") as f:
        f.write(",".join(kepala) + "\n")
        for n in range(len(V)):
            f.write(",".join([str(n), asal[n], str(acuan[n])] + [f32_rs(v) for v in V[n]] + [f32_rs(v) for v in S[n]] + [str(L[n])]) + "\n")

    # tulis file .rs
    kepala_rs = f"""// DIBANGKITKAN OLEH tools/ekspor_bobot.py -- JANGAN DIEDIT MANUAL.
// sumber_model   : hasil/model_P1.joblib
// sha256_model   : {sha256_berkas(DIR_HASIL / 'model_P1.joblib')}
// sha256_bobot   : {h_bobot}  (hasil/bobot_P1.bin)
// sha256_manifes : {paket['manifes_sha256']}
// model          : {paket['info']}
// seed           : {cfg['seed']}
// skema          : bobot int8 simetris, satu skala untuk seluruh matriks; penskalaan dan akumulasi f32
"""
    W_rs = ",\n".join("    [" + ", ".join(str(int(v)) for v in Wq[k]) + "]" for k in range(K))
    model_rs = kepala_rs + f"""
pub const MODEL_ID: &str = "{model_id}";
pub const MODEL_SHA256: &str = "{h_bobot}";
pub const JUMLAH_FITUR: usize = {F};
pub const JUMLAH_KELAS: usize = {K};

/// Urutan mengikat sesuai kontrak_mqtt_v1.0.md Bagian 5 (daftar label P1).
pub static LABEL: [&str; JUMLAH_KELAS] = [{", ".join(f'"{n}"' for n in label)}];

/// Parameter penskalaan, dihitung HANYA dari batch latih.
pub static FITUR_RERATA: [f32; JUMLAH_FITUR] = {larik_rs(rerata)};
pub static FITUR_SKALA_INV: [f32; JUMLAH_FITUR] = {larik_rs(inv)};

/// Bobot terkuantisasi int8 [kelas][fitur] dan skala dekuantisasinya.
pub static BOBOT_Q: [[i8; JUMLAH_FITUR]; JUMLAH_KELAS] = [
{W_rs}
];
pub const BOBOT_SKALA: f32 = {f32_rs(s)};
pub static BIAS: [f32; JUMLAH_KELAS] = {larik_rs(b)};
"""
    (ROOT / "firmware" / "src").mkdir(parents=True, exist_ok=True)
    (ROOT / "firmware" / "src" / "model.rs").write_text(model_rs, encoding="utf-8")

    V_rs = ",\n".join("    " + larik_rs(v) for v in V)
    S_rs = ",\n".join("    " + larik_rs(v) for v in S)
    vektor_rs = f"""// DIBANGKITKAN OLEH tools/ekspor_bobot.py -- JANGAN DIEDIT MANUAL.
// sumber : hasil/vektor_acuan.csv ; sha256_bobot : {h_bobot}
use crate::model::{{JUMLAH_FITUR, JUMLAH_KELAS}};

pub const JUMLAH_VEKTOR: usize = {len(V)};
pub const AMBANG_SELISIH_SKOR: f32 = {f32_rs(cfg['ambang_kesetaraan']['selisih_skor_maks'])};
pub const AMBANG_BEDA_LABEL: u32 = {int(cfg['ambang_kesetaraan']['beda_label_maks'])};

pub static VEKTOR_UJI: [[f32; JUMLAH_FITUR]; JUMLAH_VEKTOR] = [
{V_rs}
];
pub static KELUARAN_ACUAN: [[f32; JUMLAH_KELAS]; JUMLAH_VEKTOR] = [
{S_rs}
];
pub static LABEL_ACUAN_IDX: [u8; JUMLAH_VEKTOR] = [{", ".join(str(int(v)) for v in L)}];
"""
    (ROOT / "firmware" / "src" / "vektor_acuan.rs").write_text(vektor_rs, encoding="utf-8")

    # data replay: semua cuplikan D1, batch uji ditaruh paling depan
    import re as _re
    k = cfg["kolom"]
    urut = np.r_[np.where(uji)[0], np.where(~uji)[0]]
    bersih = lambda v: _re.sub(r"[^A-Za-z0-9._-]", "_", str(v))
    sumber = [f"D1:{bersih(df[k['grup']].iloc[i])}:{bersih(pengenal[i])}" for i in urut]
    RX_rs = ",\n".join("    " + larik_rs(X[i].astype(F32)) for i in urut)
    replay_rs = f"""// DIBANGKITKAN OLEH tools/ekspor_bobot.py -- JANGAN DIEDIT MANUAL.
// Cuplikan D1 untuk mode replay (Panduan Bagian 8.2). Sumber: {cfg['dataset']['nama_berkas_fitur']},
// urutan: batch uji beku ({int(uji.sum())} cuplikan, REPLAY_UJI = true) lalu batch latih.
// Hanya cuplikan dengan REPLAY_UJI = true yang sah dipakai untuk klaim akurasi.
use crate::model::JUMLAH_FITUR;

pub const JUMLAH_REPLAY: usize = {len(urut)};

pub static REPLAY_X: [[f32; JUMLAH_FITUR]; JUMLAH_REPLAY] = [
{RX_rs}
];
pub static REPLAY_LABEL_IDX: [u8; JUMLAH_REPLAY] = [{", ".join(str(int(y[i])) for i in urut)}];
pub static REPLAY_SUMBER: [&str; JUMLAH_REPLAY] = [{", ".join(f'"{s_}"' for s_ in sumber)}];
pub static REPLAY_UJI: [bool; JUMLAH_REPLAY] = [{", ".join("true" if uji[i] else "false" for i in urut)}];
"""
    (ROOT / "firmware" / "src" / "replay_d1.rs").write_text(replay_rs, encoding="utf-8")

    print(f"Model {model_id}: {K} kelas x {F} fitur, skala int8 {float(s):.4e}")
    print(f"Anggaran: bobot {bobot_byte} B (maks {ang['bobot_byte']}), penyangga {penyangga_byte} B (maks {ang['penyangga_kerja_byte']})")
    print(f"Batch uji beku: Macro-F1 f32 {metrik_lipatan(y[uji], pred_f32)['macro_f1']:.3f} | "
          f"int8 {metrik_lipatan(y[uji], pred_int8)['macro_f1']:.3f} | beda label {int((pred_f32 != pred_int8).sum())}")
    print(f"Vektor acuan: {len(V)} ({asal.count('uji_beku')} uji beku, {asal.count('latih')} latih, "
          f"{sum(a.startswith('sintetis') for a in asal)} sintetis)")
    print(f"sha256 bobot (model_sha256 MQTT): {h_bobot}")


if __name__ == "__main__":
    main()
