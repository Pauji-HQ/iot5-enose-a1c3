import argparse
import datetime
import json
import os
import sqlite3

LABEL_P1 = [
    "eth-0.1", "eth-0.3", "eth-1", "ace-0.1", "ace-0.3", "ace-1",
    "ace-0.1-eth-0.1", "ace-0.1-eth-0.3", "ace-0.3-eth-0.1",
    "ace-0.1-eth-1", "ace-1-eth-0.1", "air",
]

def to_utc_ms(date_str: str, end_of_day: bool = False) -> int:
    dt = datetime.datetime.strptime(date_str, "%Y-%m-%d").replace(tzinfo=datetime.timezone.utc)
    if end_of_day:
        dt = dt + datetime.timedelta(days=1) - datetime.timedelta(milliseconds=1)
    return int(dt.timestamp() * 1000)

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--db", required=True)
    parser.add_argument("--awal", required=True)
    parser.add_argument("--akhir", required=True)
    parser.add_argument("--keluar", required=True)
    args = parser.parse_args()

    os.makedirs(args.keluar, exist_ok=True)
    awal_ms = to_utc_ms(args.awal, False)
    akhir_ms = to_utc_ms(args.akhir, True)

    conn = sqlite3.connect(args.db)
    cur = conn.cursor()

    with open(os.path.join(args.keluar, "penerimaan.dat"), "w", encoding="utf-8") as f:
        rows = cur.execute(
            "SELECT menit * 60000, diterima, ditolak, duplikat FROM penghitung_menit "
            "WHERE (menit * 60000) BETWEEN ? AND ? ORDER BY menit ASC",
            (awal_ms, akhir_ms),
        ).fetchall()
        for idx, (ts_ms, ok, rej, dup) in enumerate(rows):
            f.write(f"{idx} {ts_ms} {ok} {rej} {dup}\n")

    lat_rows = cur.execute(
        "SELECT latensi_us / 1000.0 FROM telemetri_inferensi "
        "WHERE ts_terima BETWEEN ? AND ? AND synthetic = 0 AND (penanda IS NULL OR penanda = '') "
        "ORDER BY latensi_us ASC",
        (awal_ms, akhir_ms),
    ).fetchall()
    n_lat = len(lat_rows)
    with open(os.path.join(args.keluar, "latensi_cdf.dat"), "w", encoding="utf-8") as f:
        for i, (lat_ms,) in enumerate(lat_rows, start=1):
            f.write(f"{lat_ms:.4f} {i / n_lat:.6f}\n")

    kelas_rows = cur.execute(
        "SELECT label, COUNT(*) FROM telemetri_inferensi "
        "WHERE ts_terima BETWEEN ? AND ? AND synthetic = 0 GROUP BY label",
        (awal_ms, akhir_ms),
    ).fetchall()
    kelas_map = {k: v for k, v in kelas_rows}
    with open(os.path.join(args.keluar, "inferensi_kelas.dat"), "w", encoding="utf-8") as f:
        for idx, lbl in enumerate(LABEL_P1):
            f.write(f"{idx} {lbl} {kelas_map.get(lbl, 0)}\n")

    state_code = {
        "DOWNLOADING": 1,
        "VERIFYING": 2,
        "SELF_TEST": 3,
        "CONFIRMED": 4,
        "FAILED": 5,
        "ROLLED_BACK": 6,
    }
    ota_events = cur.execute(
        "SELECT device_id, ts_terima, json_extract(isi_json, '$.state') "
        "FROM kejadian WHERE jenis = 'ota_status' AND ts_terima BETWEEN ? AND ? AND IFNULL(synthetic, 0) = 0 "
        "ORDER BY device_id, ts_terima ASC",
        (awal_ms, akhir_ms),
    ).fetchall()
    dev_index = {}
    t0 = ota_events[0][1] if ota_events else awal_ms
    with open(os.path.join(args.keluar, "ota_timeline.dat"), "w", encoding="utf-8") as f:
        for i, (dev_id, ts_start, st) in enumerate(ota_events):
            if st not in state_code:
                continue
            if dev_id not in dev_index:
                dev_index[dev_id] = len(dev_index)
            ts_end = ota_events[i + 1][1] if (i + 1 < len(ota_events) and ota_events[i + 1][0] == dev_id) else ts_start + 1000
            f.write(
                f"{dev_index[dev_id]} {(ts_start - t0) / 1000.0:.3f} {(ts_end - t0) / 1000.0:.3f} {state_code[st]}\n"
            )

    summary = {
        "periode_awal": args.awal,
        "periode_akhir": args.akhir,
        "jumlah_perangkat": cur.execute("SELECT COUNT(*) FROM perangkat").fetchone()[0],
        "baris_dipakai": cur.execute(
            "SELECT COUNT(*) FROM telemetri_inferensi WHERE ts_terima BETWEEN ? AND ? AND synthetic = 0 AND (penanda IS NULL OR penanda = '')",
            (awal_ms, akhir_ms),
        ).fetchone()[0],
        "baris_dikecualikan": cur.execute(
            "SELECT COUNT(*) FROM telemetri_inferensi WHERE ts_terima BETWEEN ? AND ? AND (synthetic = 1 OR penanda IS NOT NULL)",
            (awal_ms, akhir_ms),
        ).fetchone()[0],
        "ota_berhasil": cur.execute(
            "SELECT COUNT(*) FROM ota_kemajuan WHERE state = 'CONFIRMED' AND diperbarui BETWEEN ? AND ?",
            (awal_ms, akhir_ms),
        ).fetchone()[0],
        "ota_rollback": cur.execute(
            "SELECT COUNT(*) FROM ota_kemajuan WHERE state = 'ROLLED_BACK' AND diperbarui BETWEEN ? AND ?",
            (awal_ms, akhir_ms),
        ).fetchone()[0],
    }
    with open(os.path.join(args.keluar, "ringkasan_raw.json"), "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=2)

    conn.close()

if __name__ == "__main__":
    main()