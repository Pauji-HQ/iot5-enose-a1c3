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

    penerimaan_rows = cur.execute(
        "SELECT menit * 60000, diterima, ditolak, duplikat FROM penghitung_menit "
        "WHERE (menit * 60000) BETWEEN ? AND ? ORDER BY menit ASC",
        (awal_ms, akhir_ms),
    ).fetchall()
    with open(os.path.join(args.keluar, "penerimaan.dat"), "w", encoding="utf-8") as f:
        for idx, (ts_ms, ok, rej, dup) in enumerate(penerimaan_rows):
            f.write(f"{idx} {ts_ms} {ok} {rej} {dup}\n")

    lat_rows = cur.execute(
        "SELECT latensi_us / 1000.0, skor_maks FROM telemetri_inferensi "
        "WHERE ts_terima BETWEEN ? AND ? AND synthetic = 0 AND (penanda IS NULL OR penanda = '') "
        "ORDER BY latensi_us ASC",
        (awal_ms, akhir_ms),
    ).fetchall()
    n_lat = len(lat_rows)
    with open(os.path.join(args.keluar, "latensi_cdf.dat"), "w", encoding="utf-8") as f:
        for i, (lat_ms, _skor) in enumerate(lat_rows, start=1):
            f.write(f"{lat_ms:.4f} {i / n_lat:.6f}\n")

    skor_vals = [float(r[1]) for r in lat_rows]
    skor_rerata = (sum(skor_vals) / len(skor_vals) * 100.0) if skor_vals else 0.0
    lat_rerata = (sum(float(r[0]) for r in lat_rows) / n_lat) if n_lat else 0.0

    kelas_rows = cur.execute(
        "SELECT label, COUNT(*) FROM telemetri_inferensi "
        "WHERE ts_terima BETWEEN ? AND ? AND synthetic = 0 GROUP BY label",
        (awal_ms, akhir_ms),
    ).fetchall()
    kelas_map = {k: int(v) for k, v in kelas_rows}
    kelas_detail = [{"label": lbl, "jumlah": kelas_map.get(lbl, 0)} for lbl in LABEL_P1]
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

    ota_rows = cur.execute(
        "SELECT device_id, campaign_id, state, chunk_diterima, chunk_total, COALESCE(alasan, '-') "
        "FROM ota_kemajuan WHERE diperbarui BETWEEN ? AND ? ORDER BY diperbarui ASC",
        (awal_ms, akhir_ms),
    ).fetchall()
    ota_detail = [
        {
            "device_id": r[0],
            "campaign_id": r[1],
            "state": r[2],
            "chunk_diterima": int(r[3]),
            "chunk_total": int(r[4]),
            "alasan": r[5],
        }
        for r in ota_rows
    ]

    alarm_rows = cur.execute(
        "SELECT COALESCE(device_id, 'platform'), sumber, jenis, tingkat, "
        "CASE WHEN selesai IS NULL THEN 'AKTIF' ELSE 'Selesai' END, pesan "
        "FROM alarm WHERE mulai BETWEEN ? AND ? ORDER BY id DESC LIMIT 15",
        (awal_ms, akhir_ms),
    ).fetchall()
    alarm_detail = [
        {
            "device_id": r[0],
            "sumber": r[1],
            "jenis": r[2],
            "tingkat": r[3],
            "status": r[4],
            "pesan": r[5],
        }
        for r in alarm_rows
    ]

    total_alarm = cur.execute(
        "SELECT COUNT(*) FROM alarm WHERE mulai BETWEEN ? AND ?",
        (awal_ms, akhir_ms),
    ).fetchone()[0]
    alarm_aktif = cur.execute(
        "SELECT COUNT(*) FROM alarm WHERE mulai BETWEEN ? AND ? AND selesai IS NULL",
        (awal_ms, akhir_ms),
    ).fetchone()[0]
    total_surat_mati = cur.execute(
        "SELECT COUNT(*) FROM surat_mati WHERE ts_terima BETWEEN ? AND ?",
        (awal_ms, akhir_ms),
    ).fetchone()[0]

    perangkat_aktif = cur.execute(
        "SELECT COUNT(DISTINCT device_id) FROM pesan WHERE ts_terima BETWEEN ? AND ?",
        (awal_ms, akhir_ms),
    ).fetchone()[0]
    total_perangkat = cur.execute("SELECT COUNT(*) FROM perangkat").fetchone()[0]

    summary = {
        "periode_awal": args.awal,
        "periode_akhir": args.akhir,
        "jumlah_perangkat": int(perangkat_aktif if perangkat_aktif > 0 else total_perangkat),
        "jumlah_menit_aktif": len(penerimaan_rows),
        "baris_dipakai": int(n_lat),
        "baris_dikecualikan": int(
            cur.execute(
                "SELECT COUNT(*) FROM telemetri_inferensi WHERE ts_terima BETWEEN ? AND ? AND (synthetic = 1 OR (penanda IS NOT NULL AND penanda != ''))",
                (awal_ms, akhir_ms),
            ).fetchone()[0]
        ),
        "latensi_rerata_ms": round(lat_rerata, 3),
        "skor_rerata_persen": round(skor_rerata, 2),
        "ota_berhasil": int(
            cur.execute(
                "SELECT COUNT(*) FROM ota_kemajuan WHERE state = 'CONFIRMED' AND diperbarui BETWEEN ? AND ?",
                (awal_ms, akhir_ms),
            ).fetchone()[0]
        ),
        "ota_rollback": int(
            cur.execute(
                "SELECT COUNT(*) FROM ota_kemajuan WHERE state = 'ROLLED_BACK' AND diperbarui BETWEEN ? AND ?",
                (awal_ms, akhir_ms),
            ).fetchone()[0]
        ),
        "total_alarm": int(total_alarm),
        "alarm_aktif": int(alarm_aktif),
        "total_surat_mati": int(total_surat_mati),
        "kelas_detail": kelas_detail,
        "ota_detail": ota_detail,
        "alarm_detail": alarm_detail,
    }
    with open(os.path.join(args.keluar, "ringkasan_raw.json"), "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=2)

    conn.close()

if __name__ == "__main__":
    main()