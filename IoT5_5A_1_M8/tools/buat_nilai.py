#!/usr/bin/env python3
"""Ambil semua angka buat laporan dari folder hasil/, biar ga ngetik angka manual di .tex.

jalankan dari folder utama: python tools/buat_nilai.py

yang dibikin:
  dok/nilai.tex, dok/tabel_per_kelas.tex, dok/tabel_uji_beku.tex
  dok/dat/*.dat (data grafik)
  hasil/prediksi_uji_beku.csv
"""
from __future__ import annotations

import csv
import datetime as dt
import hashlib
import json
import re
import sys
from pathlib import Path

import joblib
import numpy as np

AKAR = Path(__file__).resolve().parents[1]
HASIL, DOK = AKAR / "hasil", AKAR / "dok"
DAT = DOK / "dat"
sys.path.insert(0, str(AKAR / "tools"))
sys.path.insert(0, str(AKAR / "src"))
import ekspor_bobot as eb  # noqa: E402

LABEL = ["eth-0.1", "eth-0.3", "eth-1", "ace-0.1", "ace-0.3", "ace-1", "ace-0.1-eth-0.1",
         "ace-0.1-eth-0.3", "ace-0.3-eth-0.1", "ace-0.1-eth-1", "ace-1-eth-0.1", "air"]


def baca_json(nama: str) -> dict:
    return json.loads((HASIL / nama).read_text(encoding="utf-8"))


def sha(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def angka(v: float, d: int = 3) -> str:
    # pakai koma buat desimal
    return f"{v:.{d}f}".replace(".", "{,}")


def ribuan(v: int) -> str:
    return f"{v:,}".replace(",", ".")


def tex_aman(s: str) -> str:
    return s.replace("_", r"\_").replace("%", r"\%").replace("#", r"\#")


def main() -> None:
    DAT.mkdir(parents=True, exist_ok=True)
    m = baca_json("metrik_P1.json")
    dq = baca_json("dampak_kuantisasi.json")
    w = baca_json("ringkasan_waktu_inferensi.json")
    ap = baca_json("ringkasan_log_serial_papan.json")
    ah = baca_json("ringkasan_uji_acuan_host.json")
    mf = baca_json("manifes_uji.json")
    nilai: dict[str, str] = {}

    # data
    nilai["JumlahSeri"] = "58"
    nilai["JumlahFitur"] = str(mf["jumlah_fitur"])
    nilai["JumlahBarisLatih"] = str(mf["jumlah_baris_latih"])
    nilai["JumlahBarisUji"] = str(mf["jumlah_baris_uji"])
    nilai["BatchUji"] = mf["batch_uji"][0]
    nilai["ManifesSha"] = mf["manifes_sha256"] if "manifes_sha256" in mf else sha(HASIL / "manifes_uji.json")
    nilai["ManifesShaPendek"] = nilai["ManifesSha"][:16]
    nilai["Seed"] = str(mf["seed"])
    nilai["DibekukanPada"] = mf["dibekukan_pada"]

    # validasi silang
    for kunci, awal in (("utama", "U"), ("garis_dasar", "D")):
        for met, nama in (("macro_f1", "MF"), ("balanced_accuracy", "BA"), ("akurasi", "Ak")):
            s = m[kunci][met]
            nilai[f"{nama}{awal}Rerata"] = angka(s["rerata"])
            nilai[f"{nama}{awal}Sb"] = angka(s["simpangan_baku"])
            nilai[f"{nama}{awal}Min"] = angka(s["min"])
            nilai[f"{nama}{awal}Maks"] = angka(s["maks"])
    with open(DAT / "skor_lipatan_batch.dat", "w") as f:
        f.write("# Sumber: hasil/metrik_P1.json kunci per_lipatan (dibangkitkan src/latih.py)\n")
        f.write("# kolom: lipatan batch_uji n_uji macro_f1_utama balanced_acc_utama macro_f1_dasar balanced_acc_dasar\n")
        for L in m["per_lipatan"]:
            f.write(f"{L['lipatan']} {L['batch_uji']} {L['n_uji']} {L['macro_f1_utama']:.4f} {L['balanced_acc_utama']:.4f} "
                    f"{L['macro_f1_dasar']:.4f} {L['balanced_acc_dasar']:.4f}\n")
    terpasang = m["model_terpasang"]
    nilai["ShrinkTerpasang"] = angka(terpasang["shrinkage"], 2)
    nilai["ModelSha"] = terpasang["sha256_model"][:16]

    # kuantisasi
    for kol, awal in (("python_f32", "F"), ("simulasi_int8", "S"), ("papan_int8", "P")):
        nilai[f"MF{awal}Uji"] = angka(dq[kol]["macro_f1"])
        nilai[f"BA{awal}Uji"] = angka(dq[kol]["balanced_accuracy"])
        nilai[f"Ak{awal}Uji"] = angka(dq[kol]["akurasi"])
    nilai["BobotFByte"] = ribuan(dq["ukuran_bobot_byte"]["python_f32"])
    nilai["BobotQByte"] = ribuan(dq["ukuran_bobot_byte"]["int8"])
    nilai["PenyanggaByte"] = ribuan(dq["penyangga_kerja_byte"])
    nilai["AnggaranBobot"] = ribuan(dq["anggaran"]["bobot_byte"])
    nilai["AnggaranPenyangga"] = ribuan(dq["anggaran"]["penyangga_kerja_byte"])
    nilai["AnggaranWaktu"] = str(dq["anggaran"]["waktu_inferensi_ms"])
    nilai["BedaLabelFQ"] = str(dq["beda_label_f32_vs_int8"])
    nilai["SelisihSkorFQ"] = angka(dq["selisih_skor_maks_f32_vs_int8"])
    nilai["BedaLabelPapanSim"] = str(dq["papan_int8"]["beda_label_vs_simulasi_int8"])
    nilai["BobotSha"] = dq["sha256_bobot"][:16]

    # uji kesamaan papan vs python
    nilai["AcuanJumlah"] = str(ap["jumlah_vektor"])
    nilai["AcuanSelisihMaks"] = f"{ap['selisih_skor_maks']:.2e}".replace(".", "{,}").replace("e-0", r"\times 10^{-").replace("e-", r"\times 10^{-") + "}"
    nilai["AcuanSelisihRerata"] = f"{ap['selisih_skor_rerata']:.2e}".replace(".", "{,}").replace("e-", r"\times 10^{-") + "}"
    nilai["AcuanBedaLabel"] = str(ap["jumlah_beda_label"])
    nilai["AcuanAmbangSkor"] = r"10^{-3}"
    nilai["AcuanStatus"] = ap["status"]
    nilai["HostSelisihMaks"] = f"{ah['selisih_skor_maks']:.2e}".replace(".", "{,}").replace("e-0", r"\times 10^{-").replace("e-", r"\times 10^{-") + "}"
    nilai["LogSha"] = ap["sha256_sumber"][:16]
    asal = {}
    with open(HASIL / "vektor_acuan.csv", newline="") as f:
        for r in csv.DictReader(f):
            k = "sintetis" if r["asal"].startswith("sintetis") else r["asal"]
            asal[k] = asal.get(k, 0) + 1
    nilai["AcuanLatih"] = str(asal.get("latih", 0))
    nilai["AcuanUjiBeku"] = str(asal.get("uji_beku", 0))
    nilai["AcuanSintetis"] = str(asal.get("sintetis", 0))

    # waktu inferensi
    nilai["WaktuUlangan"] = ribuan(w["jumlah_ulangan"])
    nilai["WaktuMedian"] = str(int(w["cache_panas"]["median_us"]))
    nilai["WaktuPsembilanlima"] = str(int(round(w["cache_panas"]["p95_us"])))
    nilai["WaktuMaks"] = str(int(w["cache_panas"]["maks_us"]))
    nilai["WaktuDingin"] = str(int(w["ulangan_0_cache_dingin_us"]))
    nilai["WaktuPsembilanlimaMs"] = angka(w["cache_panas"]["p95_us"] / 1000, 2)

    # matriks kerancuan -> tabel per kelas + data grafik
    with open(HASIL / "matriks_kerancuan_utama.csv", newline="") as f:
        baris = list(csv.reader(f))
    M = np.array([[int(v) for v in r[1:]] for r in baris[1:]])
    with open(DAT / "matriks_kerancuan.dat", "w") as f:
        f.write("# Sumber: hasil/matriks_kerancuan_utama.csv (gabungan 5 lipatan luar, LDA-shrinkage)\n")
        f.write("# kolom: indeks_prediksi indeks_acuan jumlah proporsi_baris\n")
        for i in range(12):
            tot = M[i].sum()
            for j in range(12):
                f.write(f"{j} {i} {M[i, j]} {M[i, j] / tot if tot else 0:.4f}\n")
            f.write("\n")
    with open(DOK / "tabel_per_kelas.tex", "w", encoding="utf-8") as f:
        f.write("% Dibangkitkan tools/buat_nilai.py dari hasil/matriks_kerancuan_utama.csv. Jangan disunting.\n")
        for k, nm in enumerate(LABEL):
            tp, n_acuan, n_pred = M[k, k], M[k].sum(), M[:, k].sum()
            p = tp / n_pred if n_pred else float("nan")
            r = tp / n_acuan if n_acuan else float("nan")
            f1 = 2 * p * r / (p + r) if n_pred and n_acuan and (p + r) > 0 else 0.0
            ps = angka(p, 2) if n_pred else "--"
            f.write(f"\\texttt{{{nm}}} & {n_acuan} & {ps} & {angka(r, 2)} & {angka(f1, 2)} \\\\\n")
    nilai["CVBenar"] = str(int(np.trace(M)))
    nilai["CVTotal"] = str(int(M.sum()))

    # 8 data uji: tebakan f32, int8, dan papan (dari log)
    paket = joblib.load(HASIL / "model_P1.joblib")
    model, rerata, inv, W, b, _ = eb.ambil_linier(paket, 12)
    Wq, s = eb.kuantisasi(W)
    import pandas as pd
    df = pd.read_csv(AKAR / "data" / "mentah" / "features.csv")
    kol = [c for c in df.columns if re.match(r"^S\d+_", c)]
    papan = {}
    log = (HASIL / "log_serial_papan.txt").read_text(encoding="utf-8", errors="replace").splitlines()
    for ln in log:
        g = re.search(r"\[Data\] D1:day-4-afternoon:(\d+) -> (\S+) \((\d+) us\)", ln)
        if g and g.group(1) not in papan:
            papan[g.group(1)] = (g.group(2), int(g.group(3)))
    baris_uji = []
    for idx, pid in zip(mf["indeks_baris_uji"], mf["pengenal_uji"]):
        r = df.iloc[idx]
        assert str(r["exp"]) == pid, (r["exp"], pid)
        x = r[kol].to_numpy(dtype=float)
        f32 = LABEL[int(model.predict(x.reshape(1, -1))[0])]
        q = LABEL[int(np.argmax(eb.inferensi_referensi(x.astype(np.float32), rerata, inv, Wq, s, b)))]
        pp = papan.get(pid, ("?", 0))[0]
        baris_uji.append((pid, r["lab"], f32, q, pp))
    with open(HASIL / "prediksi_uji_beku.csv", "w", newline="") as f:
        cw = csv.writer(f)
        cw.writerow(["exp", "acuan", "python_f32", "simulasi_int8", "papan_int8"])
        cw.writerows(baris_uji)
    with open(DOK / "tabel_uji_beku.tex", "w", encoding="utf-8") as f:
        f.write("% Dibangkitkan tools/buat_nilai.py -> hasil/prediksi_uji_beku.csv. Jangan disunting.\n")
        for pid, ac, f32, q, pp in baris_uji:
            sel = lambda v: f"\\textbf{{\\texttt{{{v}}}}}" if v == ac else f"\\texttt{{{v}}}"
            f.write(f"{pid} & \\texttt{{{ac}}} & {sel(f32)} & {sel(q)} & {sel(pp)} \\\\\n")
    nilai["UjiBenarF"] = str(sum(1 for r in baris_uji if r[2] == r[1]))
    nilai["UjiBenarS"] = str(sum(1 for r in baris_uji if r[3] == r[1]))
    nilai["UjiBenarP"] = str(sum(1 for r in baris_uji if r[4] == r[1]))

    # uji integrasi I2 bareng platform 5C (2026-12-18): log serial papan vs angka dasbor 5C
    log = (HASIL / "log_serial_integrasi.txt").read_bytes().decode("utf-16")
    kelas_5a: dict[str, int] = {}
    for m in re.finditer(r"\[Data\] \S+ -> (\S+) \(", log):
        kelas_5a[m.group(1)] = kelas_5a.get(m.group(1), 0) + 1
    c5 = baca_json("penerimaan_5c_I2.json")
    terbit, simpan = sum(kelas_5a.values()), sum(c5["inferensi_per_kelas"].values())
    sama = all(kelas_5a.get(k, 0) == v for k, v in c5["inferensi_per_kelas"].items())
    nilai["ItTerbit"] = ribuan(terbit)
    nilai["ItSimpan"] = ribuan(simpan)
    nilai["ItSelisih"] = str(terbit - simpan)
    nilai["ItKelasSama"] = "sama persis" if sama else "berbeda"
    # total per menit dari ekspor platform.db 5C (tabel penghitung_menit)
    with open(HASIL / "penghitung_penerimaan_5c_I2.csv", newline="") as f:
        pm = list(csv.DictReader(f))
    tot = {k: sum(int(r[k]) for r in pm) for k in ("diterima", "ditolak", "duplikat")}
    assert tot["diterima"] == c5["diterima"], "angka dasbor 5C beda dengan CSV 5C"
    # data grafik per menit (menit tanpa pesan diisi 0). CSV dalam UTC, ditulis ke grafik dalam WIB
    t_awal = dt.datetime.fromisoformat(pm[0]["menit_utc"])
    per_menit = {dt.datetime.fromisoformat(r["menit_utc"]): r for r in pm}
    n_menit = int((dt.datetime.fromisoformat(pm[-1]["menit_utc"]) - t_awal).total_seconds() // 60) + 1
    with open(DAT / "penerimaan_5c_i2.dat", "w") as f:
        f.write("# Sumber: hasil/penghitung_penerimaan_5c_I2.csv (ekspor penghitung_menit platform 5C, uji I2 2026-12-18)\n")
        f.write("# kolom: menit_ke jam_wib(jam laptop 5C) diterima ditolak duplikat\n")
        for i in range(n_menit):
            t = t_awal + dt.timedelta(minutes=i)
            r = per_menit.get(t, {"diterima": 0, "ditolak": 0, "duplikat": 0})
            f.write(f"{i} {t + dt.timedelta(hours=7):%H:%M} {r['diterima']} {r['ditolak']} {r['duplikat']}\n")
    penuh_5c = [int(r["diterima"]) for r in pm[2:-3]]
    nilai["ItMedian"] = str(int(np.median(penuh_5c)))
    nilai["ItDiterima"] = ribuan(tot["diterima"])
    nilai["ItLain"] = str(tot["diterima"] - simpan)
    nilai["ItDitolak"] = str(tot["ditolak"])
    nilai["ItDuplikat"] = str(tot["duplikat"])
    nilai["ItPutus"] = str(log.count("--- sambung") - 1)
    nilai["ItLogSha"] = sha(HASIL / "log_serial_integrasi.txt")[:12]

    # uji pakai platform uji sementara (platform5c buatan sendiri): jumlah pesan per menit
    wib = dt.timezone(dt.timedelta(hours=7))
    with open(HASIL / "penghitung_penerimaan_integrasi.csv", newline="") as f:
        pr = list(csv.DictReader(f))
    ep = [int(r["menit_epoch"]) for r in pr]
    terima = {int(r["menit_epoch"]): (int(r["diterima"]), int(r["ditolak"]), int(r["duplikat"])) for r in pr}
    with open(DAT / "penghitung_penerimaan.dat", "w") as f:
        f.write("# Sumber: hasil/penghitung_penerimaan_integrasi.csv (ekspor platform5c, sesi 2026-12-12)\n")
        f.write("# kolom: menit_ke jam_wib diterima ditolak duplikat (menit tanpa pesan = 0)\n")
        for i, e in enumerate(range(ep[0], ep[-1] + 1)):
            d, t, u = terima.get(e, (0, 0, 0))
            jam = dt.datetime.fromtimestamp(e * 60, wib).strftime("%H:%M")
            f.write(f"{i} {jam} {d} {t} {u}\n")
    penuh = [terima[e][0] for e in ep[1:-1]]
    nilai["IntMenit"] = str(ep[-1] - ep[0] + 1)
    nilai["IntDiterima"] = ribuan(sum(v[0] for v in terima.values()))
    nilai["IntDitolak"] = str(sum(v[1] for v in terima.values()))
    nilai["IntDuplikat"] = str(sum(v[2] for v in terima.values()))
    nilai["IntMedian"] = str(int(np.median(penuh)))
    nilai["IntMulai"] = dt.datetime.fromtimestamp(ep[0] * 60, wib).strftime("%H.%M")
    nilai["IntSelesai"] = dt.datetime.fromtimestamp(ep[-1] * 60, wib).strftime("%H.%M")
    hilang = [dt.datetime.fromtimestamp(e * 60, wib).strftime("%H.%M") for e in range(ep[0], ep[-1]) if e not in terima]
    nilai["IntMenitKosong"] = ", ".join(hilang) if hilang else "tidak ada"

    # OTA, ambil dari log terminal
    ota = (HASIL / "ota_kirim_v1.0.1.log").read_text(encoding="utf-8")
    g = re.findall(r"ukuran (\d+) byte\s+CRC32 (0x[0-9a-f]+)", ota)
    nilai["OtaUkuran"] = ribuan(int(g[-1][0]))
    nilai["OtaCrc"] = g[-1][1]
    d = re.search(r"Berhasil dalam (\d+) detik", ota)
    nilai["OtaDetik"] = d.group(1)
    nilai["OtaLaju"] = angka(int(g[-1][0]) / 1024 / int(d.group(1)), 1)

    with open(DOK / "nilai.tex", "w", encoding="utf-8") as f:
        f.write("% Dibangkitkan tools/buat_nilai.py dari berkas hasil/. JANGAN disunting tangan.\n")
        for k, v in nilai.items():
            assert re.fullmatch(r"[A-Za-z]+", k), k
            f.write(f"\\newcommand{{\\{k}}}{{{tex_aman(v) if 'times' not in v and '{,}' not in v else v}}}\n")
    print(f"{len(nilai)} nilai -> dok/nilai.tex; tabel dan dat diperbarui.")


if __name__ == "__main__":
    main()
