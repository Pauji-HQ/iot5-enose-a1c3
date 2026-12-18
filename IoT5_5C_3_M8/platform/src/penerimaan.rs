use anyhow::Result;
use regex::Regex;
use rusqlite::{params, Connection, ErrorCode};
use serde_json::Value;
use std::sync::OnceLock;

use crate::validasi::{Validasi, SUBTOPIK, VERSI_SKEMA};

pub const UKURAN_MAKS: usize = 4096;

pub const LABEL_P1: [&str; 12] = [
    "eth-0.1",
    "eth-0.3",
    "eth-1",
    "ace-0.1",
    "ace-0.3",
    "ace-1",
    "ace-0.1-eth-0.1",
    "ace-0.1-eth-0.3",
    "ace-0.3-eth-0.1",
    "ace-0.1-eth-1",
    "ace-1-eth-0.1",
    "air",
];

#[derive(Debug, PartialEq, Eq)]
pub enum Hasil {
    Diterima,
    Duplikat,
    Ditolak(String),
}

fn pola_id() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^[a-z0-9-]{1,32}$").unwrap())
}

pub fn menit(ts_ms: i64) -> i64 {
    ts_ms.div_euclid(60_000)
}

fn tambah_penghitung(conn: &Connection, ts: i64, kolom: &str) -> rusqlite::Result<()> {
    let sql = format!(
        "INSERT INTO penghitung_menit (menit, {kolom}) VALUES (?1, 1)
         ON CONFLICT(menit) DO UPDATE SET {kolom} = {kolom} + 1"
    );
    conn.execute(&sql, params![menit(ts)])?;
    Ok(())
}

pub fn tolak(conn: &Connection, ts: i64, topik: &str, muatan: &[u8], alasan: &str) -> Result<Hasil> {
    conn.execute(
        "INSERT INTO surat_mati (ts_terima, topik, muatan, alasan, versi_skema_diharapkan)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![ts, topik, muatan, alasan, VERSI_SKEMA],
    )?;
    tambah_penghitung(conn, ts, "ditolak")?;
    Ok(Hasil::Ditolak(alasan.to_string()))
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}
fn i(v: &Value, k: &str) -> Option<i64> {
    v.get(k).and_then(Value::as_i64)
}
fn b(v: &Value, k: &str) -> Option<bool> {
    v.get(k).and_then(Value::as_bool)
}

pub fn proses(
    conn: &mut Connection,
    validasi: &Validasi,
    tenant: &str,
    topik: &str,
    muatan: &[u8],
    ts: i64,
) -> Result<Hasil> {
    if muatan.len() > UKURAN_MAKS {
        return tolak(conn, ts, topik, muatan, "terlalu_besar");
    }
    if muatan.is_empty() {
        return tolak(conn, ts, topik, muatan, "muatan_kosong");
    }

    let bagian: Vec<&str> = topik.split('/').collect();
    if bagian.len() != 5 || bagian[0] != "iot5" {
        return tolak(conn, ts, topik, muatan, "topik_tidak_dikenal");
    }
    if bagian[1] != tenant {
        return tolak(conn, ts, topik, muatan, "tenant_tidak_dikenal");
    }
    let device_topik = bagian[2];
    if !pola_id().is_match(device_topik) {
        return tolak(conn, ts, topik, muatan, "device_id_tidak_sah");
    }
    let sub = format!("{}/{}", bagian[3], bagian[4]);
    let Some(&(_, definisi)) = SUBTOPIK.iter().find(|(t, _)| *t == sub) else {
        return tolak(conn, ts, topik, muatan, "topik_tidak_dikenal");
    };

    let v: Value = match std::str::from_utf8(muatan)
        .ok()
        .and_then(|t| serde_json::from_str(t).ok())
    {
        Some(v @ Value::Object(_)) => v,
        _ => return tolak(conn, ts, topik, muatan, "json_tidak_sah"),
    };

    if let Err(alasan) = validasi.periksa(definisi, &v) {
        return tolak(conn, ts, topik, muatan, &alasan);
    }

    let device_id = s(&v, "device_id").unwrap_or_default();
    if device_id != device_topik {
        return tolak(conn, ts, topik, muatan, "id_tidak_cocok");
    }
    let msg_id = s(&v, "msg_id").unwrap_or_default().to_string();

    let tx = conn.transaction()?;
    match tx.execute(
        "INSERT INTO pesan (device_id, msg_id, topik, subtopik, ts_terima) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![device_id, msg_id, topik, sub, ts],
    ) {
        Ok(_) => {}
        Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == ErrorCode::ConstraintViolation => {
            drop(tx);
            tambah_penghitung(conn, ts, "duplikat")?;
            return Ok(Hasil::Duplikat);
        }
        Err(e) => return Err(e.into()),
    }

    let sv = s(&v, "schema_version").unwrap_or(VERSI_SKEMA);
    let mode = s(&v, "mode");
    let synthetic = b(&v, "synthetic").map(|x| x as i64);
    let fw = s(&v, "fw_version");

    match definisi {
        "inference" => {
            let skor: Vec<f64> = v["skor"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_f64).collect())
                .unwrap_or_default();
            let skor_maks = skor.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let label = s(&v, "label").unwrap_or_default();
            let label_idx = i(&v, "label_idx").unwrap_or(-1);
            let mut penanda: Vec<&str> = Vec::new();
            if LABEL_P1.get(label_idx as usize) != Some(&label) {
                penanda.push("label_idx_tidak_sesuai");
            }
            if skor.iter().any(|x| !(0.0..=1.0).contains(x)) {
                penanda.push("skor_di_luar_rentang");
            }
            if i(&v, "latensi_inferensi_us").unwrap_or(0) > 1_000_000 {
                penanda.push("latensi_di_luar_rentang");
            }
            let skor_json = serde_json::to_string(&skor)?;
            tx.execute(
                "INSERT INTO telemetri_inferensi (device_id, msg_id, ts_terima, ts_perangkat, ts_sync, uptime_ms,
                    fw_version, schema_version, mode, synthetic, model_id, model_sha256, label, label_idx, skor_maks,
                    skor_json, latensi_us, sumber_cuplikan, label_acuan, cuplikan_uji, penanda)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)",
                params![
                    device_id,
                    msg_id,
                    ts,
                    s(&v, "ts"),
                    b(&v, "ts_sync").unwrap_or(false) as i64,
                    i(&v, "uptime_ms"),
                    fw,
                    sv,
                    mode,
                    synthetic,
                    s(&v, "model_id"),
                    s(&v, "model_sha256"),
                    label,
                    label_idx,
                    skor_maks,
                    skor_json,
                    i(&v, "latensi_inferensi_us"),
                    s(&v, "sumber_cuplikan"),
                    s(&v, "label_acuan"),
                    b(&v, "cuplikan_uji").map(|x| x as i64),
                    if penanda.is_empty() {
                        None
                    } else {
                        Some(penanda.join(";"))
                    },
                ],
            )?;
        }
        "health" => {
            tx.execute(
                "INSERT INTO telemetri_kesehatan (device_id, msg_id, ts_terima, fw_version, schema_version, mode,
                    synthetic, uptime_ms, heap_bebas_byte, rssi_dbm, reconnect_count, publish_gagal_count,
                    inferensi_count, reset_reason, slot_aktif)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
                params![
                    device_id,
                    msg_id,
                    ts,
                    fw,
                    sv,
                    mode,
                    synthetic,
                    i(&v, "uptime_ms"),
                    i(&v, "heap_bebas_byte"),
                    i(&v, "rssi_dbm"),
                    i(&v, "reconnect_count"),
                    i(&v, "publish_gagal_count"),
                    i(&v, "inferensi_count"),
                    s(&v, "reset_reason"),
                    s(&v, "slot_aktif"),
                ],
            )?;
        }
        "raw" => {
            tx.execute(
                "INSERT INTO telemetri_raw (device_id, msg_id, ts_terima, schema_version, mode, synthetic, kanal_json, nilai_adc_json)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![
                    device_id,
                    msg_id,
                    ts,
                    sv,
                    mode,
                    synthetic,
                    v["kanal"].to_string(),
                    v["nilai_adc"].to_string()
                ],
            )?;
        }
        jenis @ ("state" | "alarm" | "ota_status") => {
            let jenis_kejadian = match jenis {
                "state" => "state",
                "alarm" => "alarm_perangkat",
                _ => "ota_status",
            };
            tx.execute(
                "INSERT INTO kejadian (device_id, msg_id, ts_terima, jenis, schema_version, mode, synthetic, isi_json)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![
                    device_id,
                    msg_id,
                    ts,
                    jenis_kejadian,
                    sv,
                    mode,
                    synthetic,
                    v.to_string()
                ],
            )?;
            if jenis == "alarm" {
                tx.execute(
                    "INSERT INTO alarm (device_id, sumber, jenis, tingkat, mulai, nilai_pemicu, ambang, pesan)
                     VALUES (?1, 'perangkat', ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        device_id,
                        s(&v, "jenis"),
                        s(&v, "tingkat"),
                        ts,
                        v.get("nilai_pemicu").and_then(Value::as_f64),
                        v.get("ambang").and_then(Value::as_f64),
                        s(&v, "pesan").unwrap_or_default(),
                    ],
                )?;
            }
            if jenis == "ota_status" {
                tx.execute(
                    "INSERT INTO ota_kemajuan (device_id, campaign_id, state, state_sejak, chunk_diterima, chunk_total, alasan, diperbarui)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?4)
                     ON CONFLICT(device_id, campaign_id) DO UPDATE SET
                        state_sejak = CASE WHEN state <> excluded.state THEN excluded.state_sejak ELSE state_sejak END,
                        state = excluded.state, chunk_diterima = excluded.chunk_diterima,
                        chunk_total = excluded.chunk_total, alasan = excluded.alasan, diperbarui = excluded.diperbarui",
                    params![
                        device_id,
                        s(&v, "campaign_id"),
                        s(&v, "state"),
                        ts,
                        i(&v, "chunk_diterima"),
                        i(&v, "chunk_total"),
                        s(&v, "alasan"),
                    ],
                )?;
            }
        }
        _ => unreachable!(),
    }

    let (status, alasan) = if definisi == "state" {
        (s(&v, "status"), s(&v, "alasan"))
    } else {
        (None, None)
    };
    let slot = s(&v, "slot_aktif");
    tx.execute(
        "INSERT INTO perangkat (device_id, tenant, pertama_terlihat, terakhir_terlihat, status, alasan_status,
            status_sejak, fw_version, slot_aktif, mode)
         VALUES (?1, ?2, ?3, ?3, COALESCE(?4, 'tidak_diketahui'), ?5, ?3, ?6, ?7, ?8)
         ON CONFLICT(device_id) DO UPDATE SET
            terakhir_terlihat = excluded.terakhir_terlihat,
            status_sejak = CASE WHEN ?4 IS NOT NULL AND (status <> ?4 OR IFNULL(alasan_status,'') <> IFNULL(?5,''))
                                THEN excluded.terakhir_terlihat ELSE status_sejak END,
            status = COALESCE(?4, status),
            alasan_status = CASE WHEN ?4 IS NOT NULL THEN ?5 ELSE alasan_status END,
            fw_version = COALESCE(?6, fw_version),
            slot_aktif = COALESCE(?7, slot_aktif),
            mode = COALESCE(?8, mode)",
        params![device_id, tenant, ts, status, alasan, fw, slot, mode],
    )?;
    tambah_penghitung(&tx, ts, "diterima")?;
    tx.commit()?;
    Ok(Hasil::Diterima)
}