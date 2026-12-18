#![allow(dead_code)]

#[path = "../config.rs"]
mod config;
#[path = "../db.rs"]
mod db;
#[path = "../penerimaan.rs"]
mod penerimaan;
#[path = "../validasi.rs"]
mod validasi;

use db::{buka, sekarang_ms};
use penerimaan::{proses, Hasil};
use serde_json::{json, Value};
use std::fs::{create_dir_all, remove_file, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use validasi::Validasi;

fn csv_escape(s: &str) -> String {
    let escaped = s.replace('"', "\"\"");
    format!("\"{}\"", escaped)
}

fn payload_valid(seq: u32) -> Value {
    json!({
        "schema_version": "1.0",
        "device_id": "g01-b01",
        "msg_id": format!("g01-b01-abcd1234-{seq:09}"),
        "ts": null,
        "ts_sync": false,
        "uptime_ms": 10000 + seq,
        "fw_version": "1.0.2",
        "mode": "replay",
        "synthetic": true,
        "model_id": "P1-logreg-v1",
        "model_sha256": "a".repeat(64),
        "tugas": "klasifikasi",
        "label": "eth-0.3",
        "label_idx": 1,
        "skor": [0.05, 0.85, 0.02, 0.01, 0.01, 0.01, 0.01, 0.01, 0.01, 0.01, 0.01, 0.00],
        "nilai": null,
        "nilai_satuan": null,
        "latensi_inferensi_us": 450,
        "sumber_cuplikan": "D1:batch1:exp01",
        "label_acuan": "eth-0.3",
        "cuplikan_uji": true
    })
}

fn cleanup_db(path: &Path) {
    let s = path.to_string_lossy().to_string();
    let _ = remove_file(path);
    let _ = remove_file(format!("{s}-wal"));
    let _ = remove_file(format!("{s}-shm"));
}

fn main() -> anyhow::Result<()> {
    let hasil_dir = if Path::new("hasil").exists() || Path::new("platform").exists() {
        create_dir_all("hasil")?;
        PathBuf::from("hasil")
    } else {
        create_dir_all("../hasil")?;
        PathBuf::from("../hasil")
    };

    let skema_path = if Path::new("platform/skema/muatan_v1.0.json").exists() {
        Path::new("platform/skema/muatan_v1.0.json")
    } else {
        Path::new("skema/muatan_v1.0.json")
    };
    let validasi = Validasi::muat(skema_path)?;
    let tenant = "a1-c3";
    let topik = "iot5/a1-c3/g01-b01/telemetry/inference";

    let db_ing = hasil_dir.join("uji_ing_sementara.db");
    cleanup_db(&db_ing);
    {
        let mut conn = buka(&db_ing)?;
        let ts = sekarang_ms();

        let h1 = proses(&mut conn, &validasi, tenant, topik, b"{bukan json valid", ts)?;
        assert_eq!(h1, Hasil::Ditolak("json_tidak_sah".to_string()));

        let mut p2 = payload_valid(2);
        p2["schema_version"] = json!("9.9");
        let h2 = proses(
            &mut conn,
            &validasi,
            tenant,
            topik,
            p2.to_string().as_bytes(),
            ts + 1,
        )?;
        assert_eq!(h2, Hasil::Ditolak("versi_tidak_dikenal".to_string()));

        let mut p3 = payload_valid(3);
        p3.as_object_mut().unwrap().remove("msg_id");
        let h3 = proses(
            &mut conn,
            &validasi,
            tenant,
            topik,
            p3.to_string().as_bytes(),
            ts + 2,
        )?;
        assert_eq!(h3, Hasil::Ditolak("medan_hilang:msg_id".to_string()));

        let mut p4 = payload_valid(4);
        p4["device_id"] = json!("g99-b99");
        p4["msg_id"] = json!("g99-b99-abcd1234-000000004");
        let h4 = proses(
            &mut conn,
            &validasi,
            tenant,
            topik,
            p4.to_string().as_bytes(),
            ts + 3,
        )?;
        assert_eq!(h4, Hasil::Ditolak("id_tidak_cocok".to_string()));

        let mut p5 = payload_valid(5);
        p5["catatan_ekstra"] = json!("x".repeat(4200));
        let raw5 = p5.to_string();
        assert!(raw5.len() > 4096);
        let h5 = proses(&mut conn, &validasi, tenant, topik, raw5.as_bytes(), ts + 4)?;
        assert_eq!(h5, Hasil::Ditolak("terlalu_besar".to_string()));

        let csv_path = hasil_dir.join("surat_mati_contoh.csv");
        let mut csv = File::create(&csv_path)?;
        writeln!(
            csv,
            "id,ts_terima,topik,alasan,versi_skema_diharapkan,muatan_utuh"
        )?;

        let mut stmt = conn.prepare(
            "SELECT id, ts_terima, topik, alasan, versi_skema_diharapkan, muatan
             FROM surat_mati ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            let blob: Vec<u8> = r.get(5)?;
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                String::from_utf8_lossy(&blob).to_string(),
            ))
        })?;
        for row in rows {
            let (id, ts_r, top, als, ver, muat) = row?;
            writeln!(
                csv,
                "{},{},{},{},{},{}",
                id,
                ts_r,
                csv_escape(&top),
                csv_escape(&als),
                csv_escape(&ver),
                csv_escape(&muat)
            )?;
        }
    }
    cleanup_db(&db_ing);

    let db_dedup = hasil_dir.join("uji_dedup_sementara.db");
    cleanup_db(&db_dedup);
    {
        let mut conn = buka(&db_dedup)?;
        let ts = sekarang_ms();
        let mut log = File::create(hasil_dir.join("bukti_dedup.log"))?;

        writeln!(log, "=== UJI DEDUPLIKASI T-MQTT-04 ===")?;
        writeln!(log, "Topik: {}", topik)?;

        let mut total_kirim = 0usize;
        for seq in 1..=10u32 {
            let raw = payload_valid(seq).to_string();
            let res = proses(&mut conn, &validasi, tenant, topik, raw.as_bytes(), ts + seq as i64)?;
            assert_eq!(res, Hasil::Diterima);
            total_kirim += 1;
            writeln!(log, "Kirim unik seq={} -> {:?}", seq, res)?;
        }

        for seq in 1..=5u32 {
            let raw = payload_valid(seq).to_string();
            let res = proses(
                &mut conn,
                &validasi,
                tenant,
                topik,
                raw.as_bytes(),
                ts + 100 + seq as i64,
            )?;
            assert_eq!(res, Hasil::Duplikat);
            total_kirim += 1;
            writeln!(log, "Kirim ulang (simulasi QoS 1 retry) seq={} -> {:?}", seq, res)?;
        }

        let cnt_pesan: i64 = conn.query_row("SELECT COUNT(*) FROM pesan", [], |r| r.get(0))?;
        let cnt_inf: i64 =
            conn.query_row("SELECT COUNT(*) FROM telemetri_inferensi", [], |r| r.get(0))?;
        let (sum_ok, sum_dup): (i64, i64) = conn.query_row(
            "SELECT COALESCE(SUM(diterima),0), COALESCE(SUM(duplikat),0) FROM penghitung_menit",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        assert_eq!(cnt_pesan, 10);
        assert_eq!(cnt_inf, 10);
        assert_eq!(sum_ok, 10);
        assert_eq!(sum_dup, 5);

        writeln!(log, "--- RINGKASAN BASIS DATA ---")?;
        writeln!(log, "Total pengiriman masuk        : {}", total_kirim)?;
        writeln!(log, "Pesan unik tersimpan (pesan)  : {}", cnt_pesan)?;
        writeln!(log, "Baris telemetri_inferensi     : {}", cnt_inf)?;
        writeln!(log, "Penghitung diterima           : {}", sum_ok)?;
        writeln!(log, "Penghitung duplikat           : {}", sum_dup)?;
        writeln!(log, "STATUS                        : LULUS")?;
    }
    cleanup_db(&db_dedup);

    println!("T-ING-01..05 dan T-MQTT-04 selesai.");
    Ok(())
}