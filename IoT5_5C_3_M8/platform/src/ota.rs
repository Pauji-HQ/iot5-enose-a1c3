use crate::mqtt::MqttCommand;
use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use rumqttc::QoS;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{create_dir_all, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ServerOtaState {
    Idle,
    Publishing,
    Completed,
    Failed,
}

#[derive(Clone, Debug, Deserialize)]
pub struct OtaAckPayload {
    pub campaign_id: String,
    pub seq: usize,
    pub diterima: bool,
    pub chunk_hash_cocok: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct OtaManifest {
    pub schema_version: String,
    pub campaign_id: String,
    pub device_id: String,
    pub ts: String,
    pub fw_version: String,
    pub fw_version_code: u32,
    pub fw_sha256: String,
    pub fw_size_byte: usize,
    pub chunk_size_byte: usize,
    pub chunk_count: usize,
    pub chunk_encoding: String,
    pub min_fw_version_code: u32,
    pub allow_downgrade: bool,
    pub timeout_unduh_s: u32,
    pub timeout_self_test_s: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct OtaChunkPayload {
    pub schema_version: String,
    pub campaign_id: String,
    pub device_id: String,
    pub seq: usize,
    pub total: usize,
    pub data: String,
    pub chunk_sha256: String,
}

#[derive(Clone, Debug)]
pub struct OtaFirmwareFile {
    pub file_name: String,
    pub bytes: Vec<u8>,
    pub sha256: String,
}

pub enum OtaUiEvent {
    Progress(f32, usize, usize),
    AckObserved(OtaAckPayload),
    Finished(Result<(), String>),
}

pub type SharedOtaAck = Arc<Mutex<Option<Sender<OtaAckPayload>>>>;

pub fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest.iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn load_firmware_bin(path: &Path) -> Result<OtaFirmwareFile> {
    let bytes = std::fs::read(path).with_context(|| format!("membaca {}", path.display()))?;
    let sha256 = sha256_hex(&bytes);
    let file_name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "firmware.bin".to_string());
    Ok(OtaFirmwareFile {
        file_name,
        bytes,
        sha256,
    })
}

pub fn append_registri_csv(
    campaign_id: &str,
    device_id: &str,
    fw_version: &str,
    fw_version_code: u32,
    fw_size_byte: usize,
    fw_sha256: &str,
    chunk_size_byte: usize,
    chunk_count: usize,
    file_name: &str,
) -> Result<()> {
    let dir = if Path::new("hasil").exists() {
        PathBuf::from("hasil")
    } else if Path::new("../hasil").exists() {
        PathBuf::from("../hasil")
    } else {
        create_dir_all("hasil")?;
        PathBuf::from("hasil")
    };
    let csv_path = dir.join("registri_firmware.csv");
    let need_header = !csv_path.exists();
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&csv_path)?;
    if need_header {
        writeln!(
            file,
            "timestamp_utc,campaign_id,device_id,fw_version,fw_version_code,fw_size_byte,fw_sha256,chunk_size_byte,chunk_count,file_name"
        )?;
    }
    let ts = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    writeln!(
        file,
        "{},{},{},{},{},{},{},{},{},{}",
        ts,
        campaign_id,
        device_id,
        fw_version,
        fw_version_code,
        fw_size_byte,
        fw_sha256,
        chunk_size_byte,
        chunk_count,
        file_name
    )?;
    Ok(())
}

pub struct OtaCampaignParams {
    pub tenant: String,
    pub device_id: String,
    pub fw_version: String,
    pub fw_version_code: u32,
    pub min_fw_version_code: u32,
    pub allow_downgrade: bool,
    pub timeout_unduh_s: u32,
    pub timeout_self_test_s: u32,
    pub rate_limit_ms: u64,
    pub wait_ack: bool,
    pub firmware: OtaFirmwareFile,
}

pub fn spawn_ota_campaign(
    params: OtaCampaignParams,
    tx_cmd: Sender<MqttCommand>,
    tx_ota_ui: Sender<OtaUiEvent>,
    shared_ack: SharedOtaAck,
    egui_ctx: eframe::egui::Context,
) {
    let campaign_id = format!("ota-{}", chrono::Utc::now().format("%Y%m%d-%H%M%S"));
    let chunk_size: usize = 1024;
    let total_bytes = params.firmware.bytes.len();
    let chunk_count = total_bytes.div_ceil(chunk_size);

    let _ = append_registri_csv(
        &campaign_id,
        &params.device_id,
        &params.fw_version,
        params.fw_version_code,
        total_bytes,
        &params.firmware.sha256,
        chunk_size,
        chunk_count,
        &params.firmware.file_name,
    );

    let manifest = OtaManifest {
        schema_version: "1.0".to_string(),
        campaign_id: campaign_id.clone(),
        device_id: params.device_id.clone(),
        ts: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        fw_version: params.fw_version,
        fw_version_code: params.fw_version_code,
        fw_sha256: params.firmware.sha256.clone(),
        fw_size_byte: total_bytes,
        chunk_size_byte: chunk_size,
        chunk_count,
        chunk_encoding: "base64".to_string(),
        min_fw_version_code: params.min_fw_version_code,
        allow_downgrade: params.allow_downgrade,
        timeout_unduh_s: params.timeout_unduh_s,
        timeout_self_test_s: params.timeout_self_test_s,
    };

    let (tx_ack, rx_ack): (Sender<OtaAckPayload>, Receiver<OtaAckPayload>) = channel();
    if let Ok(mut guard) = shared_ack.lock() {
        *guard = Some(tx_ack);
    }

    thread::spawn(move || {
        let offer_topic = format!("iot5/{}/{}/ota/offer", params.tenant, params.device_id);
        let chunk_topic = format!("iot5/{}/{}/ota/chunk", params.tenant, params.device_id);

        let manifest_bytes = match serde_json::to_vec(&manifest) {
            Ok(b) => b,
            Err(e) => {
                if let Ok(mut guard) = shared_ack.lock() {
                    *guard = None;
                }
                let _ = tx_ota_ui.send(OtaUiEvent::Finished(Err(e.to_string())));
                egui_ctx.request_repaint();
                return;
            }
        };

        if tx_cmd
            .send(MqttCommand::Publish {
                topic: offer_topic,
                payload: manifest_bytes,
                qos: QoS::AtLeastOnce,
            })
            .is_err()
        {
            if let Ok(mut guard) = shared_ack.lock() {
                *guard = None;
            }
            let _ = tx_ota_ui.send(OtaUiEvent::Finished(Err(
                "Kanal perintah MQTT tertutup".to_string(),
            )));
            egui_ctx.request_repaint();
            return;
        }

        thread::sleep(Duration::from_millis(250));

        for (seq, chunk) in params.firmware.bytes.chunks(chunk_size).enumerate() {
            let chunk_msg = OtaChunkPayload {
                schema_version: "1.0".to_string(),
                campaign_id: campaign_id.clone(),
                device_id: params.device_id.clone(),
                seq,
                total: chunk_count,
                data: STANDARD.encode(chunk),
                chunk_sha256: sha256_hex(chunk),
            };
            let payload_bytes = match serde_json::to_vec(&chunk_msg) {
                Ok(b) => b,
                Err(e) => {
                    if let Ok(mut guard) = shared_ack.lock() {
                        *guard = None;
                    }
                    let _ = tx_ota_ui.send(OtaUiEvent::Finished(Err(e.to_string())));
                    egui_ctx.request_repaint();
                    return;
                }
            };

            if tx_cmd
                .send(MqttCommand::Publish {
                    topic: chunk_topic.clone(),
                    payload: payload_bytes,
                    qos: QoS::AtLeastOnce,
                })
                .is_err()
            {
                if let Ok(mut guard) = shared_ack.lock() {
                    *guard = None;
                }
                let _ = tx_ota_ui.send(OtaUiEvent::Finished(Err(
                    "Gagal mengirim potongan OTA ke antrean MQTT".to_string(),
                )));
                egui_ctx.request_repaint();
                return;
            }

            if params.wait_ack {
                let mut acked = false;
                let deadline = std::time::Instant::now() + Duration::from_secs(10);
                while std::time::Instant::now() < deadline {
                    let rem = deadline.saturating_duration_since(std::time::Instant::now());
                    match rx_ack.recv_timeout(rem) {
                        Ok(ack) => {
                            let matches_seq = ack.campaign_id == campaign_id && ack.seq == seq;
                            let _ = tx_ota_ui.send(OtaUiEvent::AckObserved(ack.clone()));
                            if matches_seq {
                                if !ack.diterima || !ack.chunk_hash_cocok {
                                    if let Ok(mut guard) = shared_ack.lock() {
                                        *guard = None;
                                    }
                                    let _ = tx_ota_ui.send(OtaUiEvent::Finished(Err(format!(
                                        "Potongan {} ditolak perangkat (diterima={}, hash={})",
                                        seq, ack.diterima, ack.chunk_hash_cocok
                                    ))));
                                    egui_ctx.request_repaint();
                                    return;
                                }
                                acked = true;
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                if !acked {
                    if let Ok(mut guard) = shared_ack.lock() {
                        *guard = None;
                    }
                    let _ = tx_ota_ui.send(OtaUiEvent::Finished(Err(format!(
                        "Timeout ACK potongan {} (10s)",
                        seq
                    ))));
                    egui_ctx.request_repaint();
                    return;
                }
            } else {
                while let Ok(ack) = rx_ack.try_recv() {
                    let _ = tx_ota_ui.send(OtaUiEvent::AckObserved(ack));
                }
                if params.rate_limit_ms > 0 {
                    thread::sleep(Duration::from_millis(params.rate_limit_ms));
                }
            }

            let sent = seq + 1;
            let progress = sent as f32 / chunk_count.max(1) as f32;
            let _ = tx_ota_ui.send(OtaUiEvent::Progress(progress, sent, chunk_count));
            egui_ctx.request_repaint();
        }

        if let Ok(mut guard) = shared_ack.lock() {
            *guard = None;
        }
        let _ = tx_ota_ui.send(OtaUiEvent::Finished(Ok(())));
        egui_ctx.request_repaint();
    });
}