import argparse
import json
import math
import os

def percentile(sorted_vals, p):
    if not sorted_vals:
        return 0.0
    k = (len(sorted_vals) - 1) * p
    f = math.floor(k)
    c = math.ceil(k)
    if f == c:
        return sorted_vals[int(k)]
    return sorted_vals[f] * (c - k) + sorted_vals[c] * (k - f)

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--masukan", required=True)
    parser.add_argument("--keluar", required=True)
    args = parser.parse_args()

    with open(os.path.join(args.masukan, "ringkasan_raw.json"), "r", encoding="utf-8") as f:
        raw = json.load(f)

    diterima, ditolak, duplikat = 0, 0, 0
    with open(os.path.join(args.masukan, "penerimaan.dat"), "r", encoding="utf-8") as f:
        for line in f:
            parts = line.strip().split()
            if len(parts) >= 5:
                diterima += int(parts[2])
                ditolak += int(parts[3])
                duplikat += int(parts[4])

    latencies = []
    with open(os.path.join(args.masukan, "latensi_cdf.dat"), "r", encoding="utf-8") as f:
        for line in f:
            parts = line.strip().split()
            if len(parts) >= 2:
                latencies.append(float(parts[0]))
    latencies.sort()

    total_attempted = diterima + ditolak
    laju_tolak = (ditolak / total_attempted * 100.0) if total_attempted > 0 else 0.0

    stat = {
        "periode_awal": raw["periode_awal"],
        "periode_akhir": raw["periode_akhir"],
        "versi_pembangkit": "platform5c-0.2.0",
        "jumlah_perangkat": raw["jumlah_perangkat"],
        "jumlah_menit_aktif": raw.get("jumlah_menit_aktif", 0),
        "baris_dipakai": raw["baris_dipakai"],
        "baris_dikecualikan": raw["baris_dikecualikan"],
        "pesan_diterima": diterima,
        "pesan_ditolak": ditolak,
        "pesan_duplikat": duplikat,
        "laju_penolakan_persen": round(laju_tolak, 2),
        "latensi_min_ms": round(latencies[0], 3) if latencies else 0.0,
        "latensi_rerata_ms": round(raw.get("latensi_rerata_ms", 0.0), 3),
        "latensi_median_ms": round(percentile(latencies, 0.50), 3),
        "latensi_p95_ms": round(percentile(latencies, 0.95), 3),
        "latensi_maks_ms": round(latencies[-1], 3) if latencies else 0.0,
        "skor_rerata_persen": round(raw.get("skor_rerata_persen", 0.0), 2),
        "kampanye_ota_berhasil": raw["ota_berhasil"],
        "kampanye_ota_rollback": raw["ota_rollback"],
        "total_alarm": raw.get("total_alarm", 0),
        "alarm_aktif": raw.get("alarm_aktif", 0),
        "total_surat_mati": raw.get("total_surat_mati", ditolak),
        "kelas_detail": raw.get("kelas_detail", []),
        "ota_detail": raw.get("ota_detail", []),
        "alarm_detail": raw.get("alarm_detail", []),
    }

    os.makedirs(os.path.dirname(os.path.abspath(args.keluar)), exist_ok=True)
    with open(args.keluar, "w", encoding="utf-8") as f:
        json.dump(stat, f, indent=2)

if __name__ == "__main__":
    main()