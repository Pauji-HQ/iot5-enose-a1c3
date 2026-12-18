import argparse
import datetime
import hashlib
import json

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

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--stat", required=True)
    parser.add_argument("--keluar", required=True)
    args = parser.parse_args()

    with open(args.stat, "rb") as f:
        raw_bytes = f.read()
    sha256_stat = hashlib.sha256(raw_bytes).hexdigest()
    stat = json.loads(raw_bytes.decode("utf-8"))

    macros = [
        ("periodeAwal", stat["periode_awal"]),
        ("periodeAkhir", stat["periode_akhir"]),
        ("waktuBangkit", datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")),
        ("versiPembangkit", stat["versi_pembangkit"]),
        ("jumlahPerangkat", stat["jumlah_perangkat"]),
        ("barisDipakai", stat["baris_dipakai"]),
        ("barisDikecualikan", stat["baris_dikecualikan"]),
        ("hashStat", sha256_stat),
        ("pesanDiterima", stat["pesan_diterima"]),
        ("pesanDitolak", stat["pesan_ditolak"]),
        ("pesanDuplikat", stat["pesan_duplikat"]),
        ("lajuPenolakan", f"{stat['laju_penolakan_persen']:.2f}"),
        ("latensiMedian", f"{stat['latensi_median_ms']:.3f}"),
        ("latensiPsembilanlima", f"{stat['latensi_p95_ms']:.3f}"),
        ("latensiMaks", f"{stat['latensi_maks_ms']:.3f}"),
        ("kampanyeOtaBerhasil", stat["kampanye_ota_berhasil"]),
        ("kampanyeOtaRollback", stat["kampanye_ota_rollback"]),
    ]

    with open(args.keluar, "w", encoding="utf-8") as f:
        for name, val in macros:
            f.write(f"\\newcommand{{\\{name}}}{{{latex_escape(str(val))}}}\n")

if __name__ == "__main__":
    main()