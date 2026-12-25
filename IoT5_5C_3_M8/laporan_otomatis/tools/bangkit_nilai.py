import argparse
import datetime
import hashlib
import json
import os

def latex_escape(val: str) -> str:
    replacements = {
        "\\": r"\textbackslash{}",
        "&": r"\&",
        "%": r"\%",
        "$": r"\$",
        "#": r"\#",
        "_": r"\_",
        "{": r"\{",
        "}": r"\}",
    }
    return "".join(replacements.get(ch, ch) for ch in val)

def write_tabel_kelas(out_dir: str, kelas_detail: list, total_baris: int):
    path = os.path.join(out_dir, "tabel_kelas.tex")
    with open(path, "w", encoding="utf-8") as f:
        f.write("\\begin{tabularx}{0.82\\textwidth}{@{} r >{\\raggedright\\arraybackslash}X r r @{}}\n")
        f.write("\\toprule\n")
        f.write("Indeks & Label Kelas & Jumlah & Proporsi \\\\\n")
        f.write("\\midrule\n")
        if not kelas_detail:
            f.write("\\multicolumn{4}{c}{Belum ada data kelas pada periode ini.} \\\\\n")
        else:
            for idx, item in enumerate(kelas_detail):
                lbl = latex_escape(str(item.get("label", "-")))
                cnt = int(item.get("jumlah", 0))
                pct = (cnt / total_baris * 100.0) if total_baris > 0 else 0.0
                f.write(f"{idx} & \\texttt{{{lbl}}} & {cnt} & {pct:.2f}\\% \\\\\n")
        f.write("\\bottomrule\n")
        f.write("\\end{tabularx}\n")

def write_tabel_ota(out_dir: str, ota_detail: list):
    path = os.path.join(out_dir, "tabel_ota.tex")
    with open(path, "w", encoding="utf-8") as f:
        f.write("\\begin{tabularx}{\\textwidth}{@{} >{\\raggedright\\arraybackslash}p{1.5cm} >{\\raggedright\\arraybackslash}p{3.9cm} >{\\raggedright\\arraybackslash}p{2.3cm} r r >{\\raggedright\\arraybackslash}X @{}}\n")
        f.write("\\toprule\n")
        f.write("Device & Campaign ID & Status & Masuk & Total & Alasan \\\\\n")
        f.write("\\midrule\n")
        if not ota_detail:
            f.write("\\multicolumn{6}{c}{Belum ada kampanye OTA pada periode ini.} \\\\\n")
        else:
            for item in ota_detail:
                dev = latex_escape(str(item.get("device_id", "-")))
                cmp_id = latex_escape(str(item.get("campaign_id", "-")))
                st = latex_escape(str(item.get("state", "-")))
                c_ok = int(item.get("chunk_diterima", 0))
                c_tot = int(item.get("chunk_total", 0))
                alasan = latex_escape(str(item.get("alasan", "-")))
                f.write(f"{dev} & \\texttt{{{cmp_id}}} & \\texttt{{{st}}} & {c_ok} & {c_tot} & {alasan} \\\\\n")
        f.write("\\bottomrule\n")
        f.write("\\end{tabularx}\n")

def write_tabel_alarm(out_dir: str, alarm_detail: list):
    path = os.path.join(out_dir, "tabel_alarm.tex")
    with open(path, "w", encoding="utf-8") as f:
        f.write("\\begin{tabularx}{\\textwidth}{@{} >{\\raggedright\\arraybackslash}p{1.6cm} >{\\raggedright\\arraybackslash}p{1.6cm} >{\\raggedright\\arraybackslash}p{1.8cm} >{\\raggedright\\arraybackslash}p{1.4cm} >{\\raggedright\\arraybackslash}X @{}}\n")
        f.write("\\toprule\n")
        f.write("Device & Sumber & Tingkat & Status & Pesan \\\\\n")
        f.write("\\midrule\n")
        if not alarm_detail:
            f.write("\\multicolumn{5}{c}{Tidak ada catatan alarm pada periode ini.} \\\\\n")
        else:
            for item in alarm_detail:
                dev = latex_escape(str(item.get("device_id", "-")))
                sumber = latex_escape(str(item.get("sumber", "-")))
                tingkat = latex_escape(str(item.get("tingkat", "-")))
                status = latex_escape(str(item.get("status", "-")))
                pesan = latex_escape(str(item.get("pesan", "-")))
                f.write(f"{dev} & {sumber} & {tingkat} & {status} & {pesan} \\\\\n")
        f.write("\\bottomrule\n")
        f.write("\\end{tabularx}\n")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--stat", required=True)
    parser.add_argument("--keluar", required=True)
    args = parser.parse_args()

    with open(args.stat, "rb") as f:
        raw_bytes = f.read()
    sha256_stat = hashlib.sha256(raw_bytes).hexdigest()
    stat = json.loads(raw_bytes.decode("utf-8"))

    kelas_detail = stat.get("kelas_detail", [])
    ota_detail = stat.get("ota_detail", [])
    alarm_detail = stat.get("alarm_detail", [])
    total_baris = int(stat.get("baris_dipakai", 0))

    macros = [
        ("periodeAwal", stat["periode_awal"]),
        ("periodeAkhir", stat["periode_akhir"]),
        ("waktuBangkit", datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")),
        ("versiPembangkit", stat["versi_pembangkit"]),
        ("jumlahPerangkat", stat["jumlah_perangkat"]),
        ("jumlahMenitAktif", stat.get("jumlah_menit_aktif", 0)),
        ("barisDipakai", total_baris),
        ("barisDikecualikan", stat["baris_dikecualikan"]),
        ("hashStat", sha256_stat),
        ("pesanDiterima", stat["pesan_diterima"]),
        ("pesanDitolak", stat["pesan_ditolak"]),
        ("pesanDuplikat", stat["pesan_duplikat"]),
        ("lajuPenolakan", f"{stat['laju_penolakan_persen']:.2f}"),
        ("latensiMin", f"{stat.get('latensi_min_ms', 0.0):.3f}"),
        ("latensiRerata", f"{stat.get('latensi_rerata_ms', 0.0):.3f}"),
        ("latensiMedian", f"{stat['latensi_median_ms']:.3f}"),
        ("latensiPsembilanlima", f"{stat['latensi_p95_ms']:.3f}"),
        ("latensiMaks", f"{stat['latensi_maks_ms']:.3f}"),
        ("skorRerata", f"{stat.get('skor_rerata_persen', 0.0):.2f}"),
        ("kampanyeOtaBerhasil", stat["kampanye_ota_berhasil"]),
        ("kampanyeOtaRollback", stat["kampanye_ota_rollback"]),
        ("totalOtaKampanye", len(ota_detail)),
        ("totalAlarm", stat.get("total_alarm", 0)),
        ("alarmAktif", stat.get("alarm_aktif", 0)),
        ("totalSuratMati", stat.get("total_surat_mati", stat["pesan_ditolak"])),
    ]

    out_path = os.path.abspath(args.keluar)
    out_dir = os.path.dirname(out_path)
    os.makedirs(out_dir, exist_ok=True)

    with open(out_path, "w", encoding="utf-8") as f:
        for name, val in macros:
            f.write(f"\\newcommand{{\\{name}}}{{{latex_escape(str(val))}}}\n")

    write_tabel_kelas(out_dir, kelas_detail, total_baris)
    write_tabel_ota(out_dir, ota_detail)
    write_tabel_alarm(out_dir, alarm_detail)

if __name__ == "__main__":
    main()