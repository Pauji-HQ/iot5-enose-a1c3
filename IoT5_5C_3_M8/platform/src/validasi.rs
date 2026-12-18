use anyhow::{anyhow, Context, Result};
use jsonschema::error::ValidationErrorKind;
use jsonschema::Validator;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

pub const VERSI_SKEMA: &str = "1.0";
const SKEMA_TERTANAM: &str = include_str!("../skema/muatan_v1.0.json");

pub const SUBTOPIK: [(&str, &str); 6] = [
    ("telemetry/inference", "inference"),
    ("telemetry/health", "health"),
    ("telemetry/raw", "raw"),
    ("state/online", "state"),
    ("event/alarm", "alarm"),
    ("ota/status", "ota_status"),
];

pub struct Validasi {
    per_definisi: HashMap<&'static str, Validator>,
}

impl Validasi {
    pub fn muat(path: &Path) -> Result<Self> {
        let teks = if path.exists() {
            std::fs::read_to_string(path).with_context(|| format!("membaca {}", path.display()))?
        } else {
            SKEMA_TERTANAM.to_string()
        };
        let skema: Value = serde_json::from_str(&teks)?;
        let defs = skema
            .get("$defs")
            .cloned()
            .ok_or_else(|| anyhow!("skema tanpa $defs"))?;
        let mut per_definisi = HashMap::new();
        for (_, def) in SUBTOPIK {
            let akar = json!({"$ref": format!("#/$defs/{def}"), "$defs": defs.clone()});
            let v = jsonschema::validator_for(&akar)
                .map_err(|e| anyhow!("skema {def} tidak sah: {e}"))?;
            per_definisi.insert(def, v);
        }
        Ok(Self { per_definisi })
    }

    pub fn periksa(&self, definisi: &str, muatan: &Value) -> Result<(), String> {
        let v = self
            .per_definisi
            .get(definisi)
            .ok_or_else(|| "topik_tidak_dikenal".to_string())?;
        let Some(err) = v.iter_errors(muatan).next() else {
            return Ok(());
        };
        let lokasi = err.instance_path().as_str().trim_start_matches('/').to_string();
        Err(match err.kind() {
            ValidationErrorKind::Required { property } => {
                format!("medan_hilang:{}", property.as_str().unwrap_or("?"))
            }
            ValidationErrorKind::Type { .. } => format!("tipe_salah:{lokasi}"),
            ValidationErrorKind::Enum { .. } | ValidationErrorKind::Constant { .. } => {
                if lokasi == "schema_version" {
                    "versi_tidak_dikenal".to_string()
                } else {
                    format!("nilai_tidak_diizinkan:{lokasi}")
                }
            }
            ValidationErrorKind::MinItems { .. } | ValidationErrorKind::MaxItems { .. } => {
                format!("tipe_salah:{lokasi}")
            }
            ValidationErrorKind::Pattern { .. } => format!("format_salah:{lokasi}"),
            _ => format!("skema:{lokasi}"),
        })
    }
}