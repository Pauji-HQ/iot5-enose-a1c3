use crate::config::AppConfig;
use crate::penerimaan::{menit, LABEL_P1};
use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub const SKEMA_SQL: &str = include_str!("../basisdata/skema.sql");

pub type Db = Arc<Mutex<Connection>>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeviceConnectivity {
    Online,
    OfflineShutdown,
    LostContact,
    Unknown,
}

#[derive(Clone, Debug)]
pub struct DeviceRow {
    pub device_id: String,
    pub connectivity: DeviceConnectivity,
    pub fw_version: String,
    pub slot_aktif: String,
    pub mode: String,
    pub terakhir_terlihat: i64,
}

#[derive(Clone, Debug)]
pub struct InferenceRow {
    pub device_id: String,
    pub ts_terima: i64,
    pub label: String,
    pub label_acuan: Option<String>,
    pub skor_maks: f64,
    pub latensi_us: i64,
    pub mode: String,
    pub synthetic: bool,
    pub penanda: Option<String>,
}

#[derive(Clone, Debug)]
pub struct OtaProgressRow {
    pub device_id: String,
    pub campaign_id: String,
    pub state: String,
    pub state_sejak: i64,
    pub chunk_diterima: i64,
    pub chunk_total: i64,
    pub alasan: Option<String>,
    pub mandek: bool,
}

#[derive(Clone, Debug, Default)]
pub struct IngestionStats {
    pub total_diterima: i64,
    pub total_ditolak: i64,
    pub total_duplikat: i64,
    pub menit_diterima: i64,
    pub menit_ditolak: i64,
    pub menit_duplikat: i64,
    pub laju_tolak_jendela: f64,
}

#[derive(Clone, Debug)]
pub struct DeadLetterRow {
    pub ts_terima: i64,
    pub topik: String,
    pub alasan: String,
    pub muatan_preview: String,
}

#[derive(Clone, Debug)]
pub struct AlarmRow {
    pub device_id: String,
    pub sumber: String,
    pub jenis: String,
    pub tingkat: String,
    pub mulai: i64,
    pub selesai: Option<i64>,
    pub pesan: String,
}

#[derive(Clone, Debug, Default)]
pub struct DashboardSnapshot {
    pub devices: Vec<DeviceRow>,
    pub inferences: Vec<InferenceRow>,
    pub class_counts: Vec<(String, usize)>,
    pub ota_rows: Vec<OtaProgressRow>,
    pub ingestion: IngestionStats,
    pub dead_letters: Vec<DeadLetterRow>,
    pub alarms: Vec<AlarmRow>,
    pub active_alarm_count: usize,
}

pub fn buka(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir)?;
        }
    }
    let conn = Connection::open(path).with_context(|| format!("membuka {}", path.display()))?;
    conn.execute_batch(SKEMA_SQL)
        .context("menerapkan basisdata/skema.sql")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(conn)
}

pub fn sekarang_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn format_ts_wib(ts_ms: i64) -> String {
    let dt = chrono::DateTime::from_timestamp_millis(ts_ms)
        .unwrap_or_else(chrono::Utc::now)
        .with_timezone(&chrono::FixedOffset::east_opt(7 * 3600).unwrap());
    dt.format("%H:%M:%S").to_string()
}

fn upsert_platform_alarm(
    conn: &Connection,
    device_id: Option<&str>,
    jenis: &str,
    tingkat: &str,
    now_ms: i64,
    nilai_pemicu: Option<f64>,
    ambang: Option<f64>,
    pesan: &str,
) -> Result<()> {
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM alarm
         WHERE selesai IS NULL AND sumber = 'platform' AND jenis = ?1
           AND IFNULL(device_id, '') = IFNULL(?2, '')",
        params![jenis, device_id],
        |r| r.get(0),
    )?;
    if exists == 0 {
        conn.execute(
            "INSERT INTO alarm (device_id, sumber, jenis, tingkat, mulai, nilai_pemicu, ambang, pesan)
             VALUES (?1, 'platform', ?2, ?3, ?4, ?5, ?6, ?7)",
            params![device_id, jenis, tingkat, now_ms, nilai_pemicu, ambang, pesan],
        )?;
    }
    Ok(())
}

fn resolve_platform_alarm(conn: &Connection, device_id: Option<&str>, jenis: &str, now_ms: i64) -> Result<()> {
    conn.execute(
        "UPDATE alarm SET selesai = ?1
         WHERE selesai IS NULL AND sumber = 'platform' AND jenis = ?2
           AND IFNULL(device_id, '') = IFNULL(?3, '')",
        params![now_ms, jenis, device_id],
    )?;
    Ok(())
}

pub fn evaluasi_alarm_platform(conn: &Connection, cfg: &AppConfig) -> Result<()> {
    let now_ms = sekarang_ms();
    let lost_ms = cfg.alarm.luring_tanpa_kabar_s * 1000;
    let mandek_ms = cfg.alarm.ota_mandek_s * 1000;

    let mut stmt = conn.prepare(
        "SELECT device_id, status, alasan_status, terakhir_terlihat FROM perangkat",
    )?;
    let devs: Vec<(String, String, Option<String>, i64)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .filter_map(|r| r.ok())
        .collect();

    for (dev_id, status, alasan, last_seen) in devs {
        let silent_ms = now_ms - last_seen;
        let is_lost = (status == "offline" && alasan.as_deref() == Some("will"))
            || (status == "online" && silent_ms > lost_ms);
        if is_lost {
            upsert_platform_alarm(
                conn,
                Some(&dev_id),
                "hilang_kontak",
                "kritis",
                now_ms,
                Some((silent_ms as f64) / 1000.0),
                Some(cfg.alarm.luring_tanpa_kabar_s as f64),
                &format!("Perangkat {} hilang kontak", dev_id),
            )?;
        } else {
            resolve_platform_alarm(conn, Some(&dev_id), "hilang_kontak", now_ms)?;
        }

        if let Ok(skor_maks) = conn.query_row::<f64, _, _>(
            "SELECT skor_maks FROM telemetri_inferensi WHERE device_id = ?1 ORDER BY id DESC LIMIT 1",
            params![dev_id],
            |r| r.get(0),
        ) {
            if skor_maks < cfg.alarm.skor_rendah {
                upsert_platform_alarm(
                    conn,
                    Some(&dev_id),
                    "skor_rendah",
                    "info",
                    now_ms,
                    Some(skor_maks),
                    Some(cfg.alarm.skor_rendah),
                    &format!("Skor inferensi {} rendah ({:.2})", dev_id, skor_maks),
                )?;
            } else {
                resolve_platform_alarm(conn, Some(&dev_id), "skor_rendah", now_ms)?;
            }
        }

        if let Ok(heap) = conn.query_row::<i64, _, _>(
            "SELECT heap_bebas_byte FROM telemetri_kesehatan WHERE device_id = ?1 ORDER BY id DESC LIMIT 1",
            params![dev_id],
            |r| r.get(0),
        ) {
            if heap < cfg.alarm.heap_rendah_byte {
                upsert_platform_alarm(
                    conn,
                    Some(&dev_id),
                    "heap_rendah",
                    "peringatan",
                    now_ms,
                    Some(heap as f64),
                    Some(cfg.alarm.heap_rendah_byte as f64),
                    &format!("Heap bebas {} rendah ({} byte)", dev_id, heap),
                )?;
            } else {
                resolve_platform_alarm(conn, Some(&dev_id), "heap_rendah", now_ms)?;
            }
        }
    }

    let cur_min = menit(now_ms);
    let win_start = cur_min - cfg.alarm.jendela_laju_menit;
    let (sum_ok, sum_rej): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(diterima),0), COALESCE(SUM(ditolak),0)
         FROM penghitung_menit WHERE menit >= ?1",
        params![win_start],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let total_win = sum_ok + sum_rej;
    if total_win >= cfg.alarm.min_pesan_jendela {
        let rate = sum_rej as f64 / total_win as f64;
        if rate > cfg.alarm.laju_tolak_maks {
            upsert_platform_alarm(
                conn,
                None,
                "laju_tolak_tinggi",
                "peringatan",
                now_ms,
                Some(rate),
                Some(cfg.alarm.laju_tolak_maks),
                &format!("Laju penolakan skema {:.1}% melebihi ambang", rate * 100.0),
            )?;
        } else {
            resolve_platform_alarm(conn, None, "laju_tolak_tinggi", now_ms)?;
        }
    }

    let mut ota_stmt = conn.prepare(
        "SELECT device_id, state, state_sejak FROM ota_kemajuan
         WHERE state NOT IN ('IDLE', 'CONFIRMED', 'FAILED', 'ROLLED_BACK')",
    )?;
    let ota_active: Vec<(String, String, i64)> = ota_stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .filter_map(|r| r.ok())
        .collect();
    for (dev_id, state, state_sejak) in ota_active {
        let dur_ms = now_ms - state_sejak;
        if dur_ms > mandek_ms {
            upsert_platform_alarm(
                conn,
                Some(&dev_id),
                "ota_mandek",
                "kritis",
                now_ms,
                Some((dur_ms as f64) / 1000.0),
                Some(cfg.alarm.ota_mandek_s as f64),
                &format!("OTA {} mandek di state {} selama {}s", dev_id, state, dur_ms / 1000),
            )?;
        } else {
            resolve_platform_alarm(conn, Some(&dev_id), "ota_mandek", now_ms)?;
        }
    }

    Ok(())
}

pub fn muat_snapshot(
    conn: &Connection,
    cfg: &AppConfig,
    exclude_synthetic: bool,
) -> Result<DashboardSnapshot> {
    let now_ms = sekarang_ms();
    let lost_ms = cfg.alarm.luring_tanpa_kabar_s * 1000;
    let mandek_ms = cfg.alarm.ota_mandek_s * 1000;

    let mut devices = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT device_id, status, alasan_status, fw_version, slot_aktif, mode, terakhir_terlihat
             FROM perangkat ORDER BY terakhir_terlihat DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let status: String = r.get(1)?;
            let alasan: Option<String> = r.get(2)?;
            let fw: Option<String> = r.get(3)?;
            let slot: Option<String> = r.get(4)?;
            let mode: Option<String> = r.get(5)?;
            let last: i64 = r.get(6)?;
            let connectivity = match status.as_str() {
                "online" => {
                    if now_ms - last > lost_ms {
                        DeviceConnectivity::LostContact
                    } else {
                        DeviceConnectivity::Online
                    }
                }
                "offline" => match alasan.as_deref() {
                    Some("shutdown") => DeviceConnectivity::OfflineShutdown,
                    _ => DeviceConnectivity::LostContact,
                },
                _ => DeviceConnectivity::Unknown,
            };
            Ok(DeviceRow {
                device_id: r.get(0)?,
                connectivity,
                fw_version: fw.unwrap_or_else(|| "-".to_string()),
                slot_aktif: slot.unwrap_or_else(|| "-".to_string()),
                mode: mode.unwrap_or_else(|| "-".to_string()),
                terakhir_terlihat: last,
            })
        })?;
        for row in rows.flatten() {
            devices.push(row);
        }
    }

    let mut inferences = Vec::new();
    {
        let sql = if exclude_synthetic {
            "SELECT device_id, ts_terima, label, label_acuan, skor_maks, latensi_us, mode, synthetic, penanda
             FROM telemetri_inferensi WHERE synthetic = 0 ORDER BY id DESC LIMIT 120"
        } else {
            "SELECT device_id, ts_terima, label, label_acuan, skor_maks, latensi_us, mode, synthetic, penanda
             FROM telemetri_inferensi ORDER BY id DESC LIMIT 120"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |r| {
            let syn: i64 = r.get(7)?;
            Ok(InferenceRow {
                device_id: r.get(0)?,
                ts_terima: r.get(1)?,
                label: r.get(2)?,
                label_acuan: r.get(3)?,
                skor_maks: r.get(4)?,
                latensi_us: r.get(5)?,
                mode: r.get(6)?,
                synthetic: syn != 0,
                penanda: r.get(8)?,
            })
        })?;
        for row in rows.flatten() {
            inferences.push(row);
        }
    }

    let mut class_counts: Vec<(String, usize)> = LABEL_P1
        .iter()
        .map(|l| ((*l).to_string(), 0usize))
        .collect();
    {
        let sql = if exclude_synthetic {
            "SELECT label, COUNT(*) FROM telemetri_inferensi WHERE synthetic = 0 GROUP BY label"
        } else {
            "SELECT label, COUNT(*) FROM telemetri_inferensi GROUP BY label"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?.max(0) as usize)))?;
        for (lbl, cnt) in rows.flatten() {
            if let Some(entry) = class_counts.iter_mut().find(|(k, _)| k == &lbl) {
                entry.1 = cnt;
            }
        }
    }

    let mut ota_rows = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT device_id, campaign_id, state, state_sejak, chunk_diterima, chunk_total, alasan
             FROM ota_kemajuan ORDER BY diperbarui DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let state: String = r.get(2)?;
            let state_sejak: i64 = r.get(3)?;
            let in_progress = !matches!(
                state.as_str(),
                "IDLE" | "CONFIRMED" | "FAILED" | "ROLLED_BACK"
            );
            let mandek = in_progress && (now_ms - state_sejak > mandek_ms);
            Ok(OtaProgressRow {
                device_id: r.get(0)?,
                campaign_id: r.get(1)?,
                state,
                state_sejak,
                chunk_diterima: r.get(4)?,
                chunk_total: r.get(5)?,
                alasan: r.get(6)?,
                mandek,
            })
        })?;
        for row in rows.flatten() {
            ota_rows.push(row);
        }
    }

    let (total_diterima, total_ditolak, total_duplikat): (i64, i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(diterima),0), COALESCE(SUM(ditolak),0), COALESCE(SUM(duplikat),0)
         FROM penghitung_menit",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let cur_min = menit(now_ms);
    let (menit_diterima, menit_ditolak, menit_duplikat): (i64, i64, i64) = conn
        .query_row(
            "SELECT diterima, ditolak, duplikat FROM penghitung_menit WHERE menit = ?1",
            params![cur_min],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap_or((0, 0, 0));
    let win_start = cur_min - cfg.alarm.jendela_laju_menit;
    let (win_ok, win_rej): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(diterima),0), COALESCE(SUM(ditolak),0)
         FROM penghitung_menit WHERE menit >= ?1",
        params![win_start],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let laju_tolak_jendela = if win_ok + win_rej > 0 {
        (win_rej as f64 / (win_ok + win_rej) as f64) * 100.0
    } else {
        0.0
    };

    let mut dead_letters = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT ts_terima, topik, alasan, muatan FROM surat_mati ORDER BY id DESC LIMIT 50",
        )?;
        let rows = stmt.query_map([], |r| {
            let blob: Vec<u8> = r.get(3)?;
            let preview = String::from_utf8_lossy(&blob)
                .chars()
                .take(120)
                .collect::<String>();
            Ok(DeadLetterRow {
                ts_terima: r.get(0)?,
                topik: r.get(1)?,
                alasan: r.get(2)?,
                muatan_preview: preview,
            })
        })?;
        for row in rows.flatten() {
            dead_letters.push(row);
        }
    }

    let mut alarms = Vec::new();
    let mut active_alarm_count = 0usize;
    {
        let mut stmt = conn.prepare(
            "SELECT device_id, sumber, jenis, tingkat, mulai, selesai, pesan
             FROM alarm ORDER BY CASE WHEN selesai IS NULL THEN 0 ELSE 1 END, id DESC LIMIT 50",
        )?;
        let rows = stmt.query_map([], |r| {
            let dev: Option<String> = r.get(0)?;
            let selesai: Option<i64> = r.get(5)?;
            Ok(AlarmRow {
                device_id: dev.unwrap_or_else(|| "platform".to_string()),
                sumber: r.get(1)?,
                jenis: r.get(2)?,
                tingkat: r.get(3)?,
                mulai: r.get(4)?,
                selesai,
                pesan: r.get(6)?,
            })
        })?;
        for row in rows.flatten() {
            if row.selesai.is_none() {
                active_alarm_count += 1;
            }
            alarms.push(row);
        }
    }

    Ok(DashboardSnapshot {
        devices,
        inferences,
        class_counts,
        ota_rows,
        ingestion: IngestionStats {
            total_diterima,
            total_ditolak,
            total_duplikat,
            menit_diterima,
            menit_ditolak,
            menit_duplikat,
            laju_tolak_jendela,
        },
        dead_letters,
        alarms,
        active_alarm_count,
    })
}