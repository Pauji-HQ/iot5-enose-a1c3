use anyhow::{anyhow, Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Deserialize)]
pub struct AppConfig {
    pub broker: BrokerConfig,
    pub langganan: LanggananConfig,
    pub basisdata: BasisdataConfig,
    pub alarm: AlarmConfig,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BrokerConfig {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    pub client_id: String,
    pub keep_alive_s: u64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LanggananConfig {
    pub tenant: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BasisdataConfig {
    pub berkas: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AlarmConfig {
    pub luring_tanpa_kabar_s: i64,
    pub skor_rendah: f64,
    pub heap_rendah_byte: i64,
    pub laju_tolak_maks: f64,
    pub jendela_laju_menit: i64,
    pub min_pesan_jendela: i64,
    pub ota_mandek_s: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SecretConfig {
    pub mqtt_user: String,
    pub mqtt_pass: String,
}

fn resolve_file(name: &str) -> Option<PathBuf> {
    let direct = Path::new(name);
    if direct.exists() {
        return Some(direct.to_path_buf());
    }
    let parent = Path::new("..").join(name);
    if parent.exists() {
        return Some(parent);
    }
    None
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        let path = resolve_file("konfigurasi.toml")
            .ok_or_else(|| anyhow!("konfigurasi.toml tidak ditemukan"))?;
        let raw = std::fs::read_to_string(&path)
            .with_context(|| format!("gagal membaca {}", path.display()))?;
        toml::from_str(&raw).with_context(|| "format konfigurasi.toml tidak sah")
    }
}

impl SecretConfig {
    pub fn load() -> Result<Self> {
        if let (Ok(user), Ok(pass)) = (std::env::var("MQTT_USER"), std::env::var("MQTT_PASS")) {
            if !user.is_empty() && !pass.is_empty() {
                return Ok(Self {
                    mqtt_user: user,
                    mqtt_pass: pass,
                });
            }
        }
        let path = resolve_file("rahasia.toml").ok_or_else(|| {
            anyhow!("rahasia.toml tidak ditemukan; salin dari rahasia.example.toml")
        })?;
        let raw = std::fs::read_to_string(&path)
            .with_context(|| format!("gagal membaca {}", path.display()))?;
        let secret: SecretConfig =
            toml::from_str(&raw).with_context(|| "format rahasia.toml tidak sah")?;
        if secret.mqtt_user.trim().is_empty() || secret.mqtt_pass.trim().is_empty() {
            return Err(anyhow!("mqtt_user atau mqtt_pass di rahasia.toml kosong"));
        }
        Ok(secret)
    }
}