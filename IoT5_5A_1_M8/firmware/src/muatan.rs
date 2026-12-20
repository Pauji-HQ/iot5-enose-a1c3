// nyusun topik + isi JSON sesuai kontrak_mqtt_v1.0.md + skema muatan_v1.0.json punya 5C
// cuma pakai core, jadi bisa dites di laptop (tools/uji_host)

use core::fmt::Write as _;

use crate::inferensi::Keluaran;
use crate::logic::FixedBuf;
use crate::model::{JUMLAH_KELAS, LABEL, MODEL_ID, MODEL_SHA256};

pub const SCHEMA_VERSION: &str = "1.0";

// data yang tetap selama 1x nyala
pub struct Identitas<'a> {
    pub tenant: &'a str,
    pub device_id: &'a str,
    pub fw_version: &'a str,
    // angka acak tiap boot (dari TRNG), biar msg_id ga dobel walaupun restart
    pub boot_id: u32,
    // "replay" / "live"
    pub mode: &'a str,
}

// nomor urut pesan sejak nyala, dipakai bareng semua topik
pub struct Penghitung(u32);

impl Penghitung {
    pub const fn new() -> Self {
        Self(0)
    }
    pub fn berikut(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(1);
        self.0
    }
}

impl Default for Penghitung {
    fn default() -> Self {
        Self::new()
    }
}

// bikin topik iot5/{tenant}/{device_id}/{sub}
pub fn topik<const N: usize>(out: &mut FixedBuf<N>, id: &Identitas, sub: &str) -> core::fmt::Result {
    write!(out, "iot5/{}/{}/{}", id.tenant, id.device_id, sub)
}

// field yang sama di semua pesan (kontrak bag. 4), kurung tutupnya belum
// ts masih null soalnya belum ada sinkron jam (SNTP), makanya ts_sync false
fn kepala<const N: usize>(out: &mut FixedBuf<N>, id: &Identitas, seq: u32, uptime_ms: u64) -> core::fmt::Result {
    write!(
        out,
        "{{\"schema_version\":\"{}\",\"device_id\":\"{}\",\"msg_id\":\"{}-{:08x}-{:09}\",\
\"ts\":null,\"ts_sync\":false,\"uptime_ms\":{},\"fw_version\":\"{}\",\"mode\":\"{}\",\"synthetic\":false",
        SCHEMA_VERSION, id.device_id, id.device_id, id.boot_id, seq, uptime_ms, id.fw_version, id.mode
    )
}

// isi telemetry/inference (skema 5C: definisi inference)
#[allow(clippy::too_many_arguments)]
pub fn inference<const N: usize>(
    out: &mut FixedBuf<N>,
    id: &Identitas,
    seq: u32,
    uptime_ms: u64,
    k: &Keluaran,
    latensi_us: u32,
    sumber_cuplikan: Option<&str>,
    label_acuan: Option<u8>,
    cuplikan_uji: Option<bool>,
) -> core::fmt::Result {
    kepala(out, id, seq, uptime_ms)?;
    write!(
        out,
        ",\"model_id\":\"{}\",\"model_sha256\":\"{}\",\"tugas\":\"klasifikasi\",\"label\":\"{}\",\"label_idx\":{},\"skor\":[",
        MODEL_ID, MODEL_SHA256, LABEL[k.label_idx as usize], k.label_idx
    )?;
    for c in 0..JUMLAH_KELAS {
        if c > 0 {
            out.write_str(",")?;
        }
        write!(out, "{:.6}", k.skor[c])?;
    }
    write!(out, "],\"nilai\":null,\"nilai_satuan\":null,\"latensi_inferensi_us\":{}", latensi_us)?;
    match sumber_cuplikan {
        Some(s) => write!(out, ",\"sumber_cuplikan\":\"{}\"", s)?,
        None => out.write_str(",\"sumber_cuplikan\":null")?,
    }
    match label_acuan {
        Some(i) => write!(out, ",\"label_acuan\":\"{}\"", LABEL[i as usize])?,
        None => out.write_str(",\"label_acuan\":null")?,
    }
    match cuplikan_uji {
        Some(b) => write!(out, ",\"cuplikan_uji\":{}}}", b),
        None => out.write_str(",\"cuplikan_uji\":null}"),
    }
}

// isi telemetry/health (skema 5C: health)
pub struct Kesehatan<'a> {
    pub heap_bebas_byte: u32,
    pub rssi_dbm: Option<i32>,
    pub reconnect_count: u32,
    pub publish_gagal_count: u32,
    pub inferensi_count: u32,
    pub reset_reason: &'a str,
    pub slot_aktif: &'a str,
}

pub fn health<const N: usize>(out: &mut FixedBuf<N>, id: &Identitas, seq: u32, uptime_ms: u64, h: &Kesehatan) -> core::fmt::Result {
    kepala(out, id, seq, uptime_ms)?;
    write!(out, ",\"heap_bebas_byte\":{},", h.heap_bebas_byte)?;
    match h.rssi_dbm {
        Some(r) => write!(out, "\"rssi_dbm\":{},", r)?,
        None => out.write_str("\"rssi_dbm\":null,")?,
    }
    write!(
        out,
        "\"reconnect_count\":{},\"publish_gagal_count\":{},\"inferensi_count\":{},\"reset_reason\":\"{}\",\"slot_aktif\":\"{}\"}}",
        h.reconnect_count, h.publish_gagal_count, h.inferensi_count, h.reset_reason, h.slot_aktif
    )
}

// isi state/online (skema 5C: state). alasan: boot / reconnect / shutdown / will
pub fn state<const N: usize>(
    out: &mut FixedBuf<N>,
    id: &Identitas,
    seq: u32,
    uptime_ms: u64,
    status: &str,
    alasan: &str,
    slot_aktif: &str,
) -> core::fmt::Result {
    kepala(out, id, seq, uptime_ms)?;
    write!(out, ",\"status\":\"{}\",\"alasan\":\"{}\",\"slot_aktif\":\"{}\"}}", status, alasan, slot_aktif)
}

// isi telemetry/raw buat mode live (skema 5C: raw)
pub fn raw<const N: usize>(
    out: &mut FixedBuf<N>,
    id: &Identitas,
    seq: u32,
    uptime_ms: u64,
    kanal: &str,
    nilai_adc: i16,
    tegangan_v: f32,
) -> core::fmt::Result {
    kepala(out, id, seq, uptime_ms)?;
    write!(
        out,
        ",\"kanal\":[\"{}\"],\"nilai_adc\":[{}],\"nilai_satuan\":\"LSB\",\"tegangan_v\":[{:.5}],\
\"resistansi_kohm\":null,\"suhu_c\":null,\"kelembapan_rh\":null}}",
        kanal, nilai_adc, tegangan_v
    )
}

// nama partisi -> "factory" / "A" / "B"
pub fn nama_slot(debug_subtype: &str) -> &'static str {
    match debug_subtype {
        "Ota0" => "A",
        "Ota1" => "B",
        "Factory" => "factory",
        _ => "tidak_diketahui",
    }
}

// isi ota/status (kontrak OTA bagian 4 + skema ota_status 5C).
// field umum (ts, uptime_ms, dst) ikut ditaruh biar formatnya sama kayak pesan lain
#[allow(clippy::too_many_arguments)]
pub fn ota_status<const N: usize>(
    out: &mut FixedBuf<N>,
    id: &Identitas,
    seq: u32,
    uptime_ms: u64,
    campaign_id: &str,
    state: &str,
    state_sebelumnya: Option<&str>,
    alasan: Option<&str>,
    chunk_diterima: u32,
    chunk_total: u32,
    fw_sasaran: &str,
) -> core::fmt::Result {
    kepala(out, id, seq, uptime_ms)?;
    write!(out, ",\"campaign_id\":\"{}\",\"state\":\"{}\",\"state_sebelumnya\":", campaign_id, state)?;
    match state_sebelumnya {
        Some(s) => write!(out, "\"{}\"", s)?,
        None => out.write_str("null")?,
    }
    out.write_str(",\"alasan\":")?;
    match alasan {
        Some(a) => write!(out, "\"{}\"", a)?,
        None => out.write_str("null")?,
    }
    write!(
        out,
        ",\"chunk_diterima\":{},\"chunk_total\":{},\"fw_version_berjalan\":\"{}\",\"fw_version_sasaran\":\"{}\"}}",
        chunk_diterima, chunk_total, id.fw_version, fw_sasaran
    )
}

// isi ota/ack, 1 per potongan
pub fn ota_ack<const N: usize>(
    out: &mut FixedBuf<N>,
    id: &Identitas,
    campaign_id: &str,
    seq: u32,
    diterima: bool,
    hash_cocok: bool,
) -> core::fmt::Result {
    write!(
        out,
        "{{\"schema_version\":\"{}\",\"device_id\":\"{}\",\"campaign_id\":\"{}\",\"seq\":{},\"diterima\":{},\"chunk_hash_cocok\":{}}}",
        SCHEMA_VERSION, id.device_id, campaign_id, seq, diterima, hash_cocok
    )
}
