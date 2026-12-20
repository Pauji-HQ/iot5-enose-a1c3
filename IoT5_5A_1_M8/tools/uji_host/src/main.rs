// tes kode firmware di laptop (tanpa ESP32):
//   1. inferensi.rs vs jawaban python pakai vektor acuan, hasil CSV ke layar
//   2. muatan.rs: tiap JSON yang dibikin dicek valid & field wajibnya lengkap
//      (termasuk ota/status + ota/ack). kalau env CONTOH_MUATAN=<folder> diisi, contoh tiap
//      topik ditulis ke situ buat dicek pakai skema JSON punya 5C (tools/cek_skema_5c.py)
//
// jalankan dari folder utama:
//   cargo run --release --manifest-path tools/uji_host/Cargo.toml > hasil/uji_acuan_host.csv
//
// tes OTA ujung ke ujung (logika firmware asli, flash diganti memori):
//   py tools/kirim_ota.py firmware/firmware.bin --versi 1.0.1 --simpan-pesan /tmp/pesan_ota
//   cargo run --release --manifest-path tools/uji_host/Cargo.toml -- ota /tmp/pesan_ota firmware/firmware.bin

#![allow(dead_code)]

#[path = "../../../firmware/src/model.rs"]
mod model;
#[path = "../../../firmware/src/vektor_acuan.rs"]
mod vektor_acuan;
#[path = "../../../firmware/src/replay_d1.rs"]
mod replay_d1;
#[path = "../../../firmware/src/inferensi.rs"]
mod inferensi;
#[path = "../../../firmware/src/logic.rs"]
mod logic;
#[path = "../../../firmware/src/muatan.rs"]
mod muatan;

use logic::FixedBuf;
use muatan::{Identitas, Kesehatan};
use serde_json::Value;
use std::time::Instant;

const WAJIB: [&str; 9] = ["schema_version", "device_id", "msg_id", "ts", "ts_sync", "uptime_ms", "fw_version", "mode", "synthetic"];

fn periksa(nama: &str, teks: &str, tambahan: &[&str]) -> Value {
    assert!(teks.len() <= 4096, "{nama}: muatan {} byte > 4096", teks.len());
    let v: Value = serde_json::from_str(teks).unwrap_or_else(|e| panic!("{nama}: bukan JSON sah: {e}\n{teks}"));
    for m in WAJIB.iter().chain(tambahan) {
        assert!(v.get(*m).is_some(), "{nama}: medan `{m}` hilang");
    }
    assert_eq!(v["schema_version"], "1.0");
    assert!(v["ts"].is_null() && v["ts_sync"] == false, "{nama}: ts harus null bila ts_sync false");
    v
}

fn simpan_contoh(nama: &str, teks: &str) {
    if let Ok(dir) = std::env::var("CONTOH_MUATAN") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(format!("{dir}/{nama}.json"), teks).unwrap();
    }
}

fn uji_muatan() {
    let id = Identitas { tenant: "a1-c3", device_id: "g01-b01", fw_version: "1.0.0", boot_id: 0x1234abcd, mode: "replay" };
    let mut t: FixedBuf<96> = FixedBuf::new();
    muatan::topik(&mut t, &id, "telemetry/inference").unwrap();
    assert_eq!(t.as_str(), "iot5/a1-c3/g01-b01/telemetry/inference");

    // inference: 1 per data replay
    for i in 0..replay_d1::JUMLAH_REPLAY {
        let k = inferensi::inferensi(&replay_d1::REPLAY_X[i]);
        let mut b: FixedBuf<1024> = FixedBuf::new();
        muatan::inference(&mut b, &id, i as u32 + 1, 1000, &k, 57, Some(replay_d1::REPLAY_SUMBER[i]),
                          Some(replay_d1::REPLAY_LABEL_IDX[i]), Some(replay_d1::REPLAY_UJI[i])).unwrap();
        let v = periksa("telemetry/inference", b.as_str(), &["model_id", "model_sha256", "tugas", "label", "label_idx", "skor",
            "nilai", "nilai_satuan", "latensi_inferensi_us", "sumber_cuplikan", "label_acuan", "cuplikan_uji"]);
        let skor = v["skor"].as_array().unwrap();
        assert_eq!(skor.len(), model::JUMLAH_KELAS);
        let idx = v["label_idx"].as_u64().unwrap() as usize;
        assert_eq!(v["label"], model::LABEL[idx]);
        assert_eq!(v["model_sha256"].as_str().unwrap().len(), 64);
        if i == 0 {
            eprintln!("# contoh telemetry/inference ({} byte): {}", b.as_str().len(), b.as_str());
            simpan_contoh("inference", b.as_str());
        }
    }
    eprintln!("# muatan telemetry/inference: {} cuplikan replay OK", replay_d1::JUMLAH_REPLAY);
    let mut b: FixedBuf<512> = FixedBuf::new();
    muatan::health(&mut b, &id, 99, 30000, &Kesehatan { heap_bebas_byte: 100000, rssi_dbm: None, reconnect_count: 0,
        publish_gagal_count: 0, inferensi_count: 58, reset_reason: "ChipPowerOn", slot_aktif: "factory" }).unwrap();
    eprintln!("# contoh telemetry/health: {}", b.as_str());
    simpan_contoh("health", b.as_str());
    periksa("telemetry/health", b.as_str(), &["heap_bebas_byte", "rssi_dbm", "reconnect_count", "publish_gagal_count",
        "inferensi_count", "reset_reason", "slot_aktif"]);
    for (st, al) in [("online", "boot"), ("offline", "will"), ("offline", "shutdown")] {
        let mut b: FixedBuf<512> = FixedBuf::new();
        muatan::state(&mut b, &id, 1, 0, st, al, "A").unwrap();
        periksa("state/online", b.as_str(), &["status", "alasan", "slot_aktif"]);
        simpan_contoh(&format!("state_{al}"), b.as_str());
    }
    let mut b: FixedBuf<1024> = FixedBuf::new();
    muatan::raw(&mut b, &Identitas { mode: "live", ..id }, 5, 10, "a0", 12345, 1.5431).unwrap();
    periksa("telemetry/raw", b.as_str(), &["kanal", "nilai_adc", "nilai_satuan"]);
    simpan_contoh("raw", b.as_str());
    eprintln!("# muatan health, state/online (online/will/shutdown), raw: OK");

    // ota/status: semua 10 state, ada yang pakai alasan
    let kasus = [("IDLE", None, None), ("OFFERED", Some("IDLE"), None), ("DOWNLOADING", Some("OFFERED"), None),
        ("VERIFYING", Some("DOWNLOADING"), None), ("READY_TO_BOOT", Some("VERIFYING"), None),
        ("REBOOTING", Some("READY_TO_BOOT"), None), ("SELF_TEST", Some("REBOOTING"), None),
        ("CONFIRMED", Some("SELF_TEST"), None), ("FAILED", Some("DOWNLOADING"), Some("hash_tidak_cocok")),
        ("ROLLED_BACK", Some("SELF_TEST"), Some("uji_mandiri_dipaksa_gagal"))];
    for (st, sebelum, alasan) in kasus {
        let mut b: FixedBuf<768> = FixedBuf::new();
        muatan::ota_status(&mut b, &id, 7, 1234, "ota-20261218-041500", st, sebelum, alasan, 640, 1209, "1.0.2").unwrap();
        let v = periksa("ota/status", b.as_str(), &["campaign_id", "state", "state_sebelumnya", "alasan", "chunk_diterima",
            "chunk_total", "fw_version_berjalan", "fw_version_sasaran"]);
        assert_eq!(v["state"], st);
        simpan_contoh(&format!("ota_status_{}", st.to_lowercase()), b.as_str());
    }
    let mut b: FixedBuf<256> = FixedBuf::new();
    muatan::ota_ack(&mut b, &id, "ota-20261218-041500", 17, true, true).unwrap();
    let v: Value = serde_json::from_str(b.as_str()).unwrap();
    assert!(v["campaign_id"].is_string() && v["seq"].is_u64() && v["diterima"].is_boolean() && v["chunk_hash_cocok"].is_boolean());
    simpan_contoh("ota_ack", b.as_str());
    eprintln!("# contoh ota/ack: {}", b.as_str());
    eprintln!("# muatan ota/status (10 state) + ota/ack: OK");
}

struct MemSink(Vec<u8>);

impl logic::FirmwareSink for MemSink {
    fn capacity(&mut self) -> u32 {
        self.0.len() as u32
    }
    fn write_at(&mut self, off: u32, data: &[u8]) -> bool {
        self.0[off as usize..off as usize + data.len()].copy_from_slice(data);
        true
    }
    fn read_at(&mut self, off: u32, buf: &mut [u8]) -> bool {
        buf.copy_from_slice(&self.0[off as usize..off as usize + buf.len()]);
        true
    }
}

fn uji_ota(dir: &str, bin: &str) {
    use logic::{HasilPotongan, KlienOta, OtaState, Tawaran};
    let mut slot = MemSink(vec![0xFF; 2 * 1024 * 1024]);
    let mut k = KlienOta::new();
    let offer = std::fs::read(format!("{dir}/offer.json")).unwrap();
    match k.on_offer(&offer, "g01-b01", logic::kode_versi("1.0.0").unwrap(), &mut slot, 0) {
        Tawaran::Diterima => {}
        Tawaran::Ditolak { alasan, .. } => panic!("tawaran ditolak: {alasan}"),
        Tawaran::Abaikan => panic!("tawaran diabaikan"),
    }
    let total = k.total();
    let mut acks = 0;
    for seq in 0..total {
        let c = std::fs::read(format!("{dir}/chunk_{seq:05}.json")).unwrap();
        match k.on_chunk(&c, &mut slot, seq as u64 * 10) {
            HasilPotongan::Ack { diterima: true, hash_cocok: true, gagal: None, lengkap, .. } => {
                acks += 1;
                assert_eq!(lengkap, seq == total - 1);
            }
            h => panic!("potongan {seq}: {h:?}"),
        }
    }
    k.verifikasi(&mut slot).unwrap();
    assert_eq!(k.state, OtaState::ReadyToBoot);
    let asli = std::fs::read(bin).unwrap();
    assert_eq!(&slot.0[..asli.len()], &asli[..], "isi slot beda dengan firmware.bin");
    println!("OTA OK: {acks}/{total} potongan di-ack, sha256 total cocok, isi slot = {bin} ({} byte)", asli.len());
}

fn main() {
    let arg: Vec<String> = std::env::args().collect();
    if arg.get(1).map(String::as_str) == Some("ota") {
        uji_ota(&arg[2], &arg[3]);
        return;
    }
    println!("id,label_python_idx,label_rust_idx,selisih_skor_maks");
    let r = inferensi::jalankan_uji_acuan(|i, lp, lr, s| println!("{i},{lp},{lr},{s:.9e}"));

    let n = 1000;
    let mut t = Vec::with_capacity(n);
    for i in 0..n {
        let x = &vektor_acuan::VEKTOR_UJI[i % vektor_acuan::JUMLAH_VEKTOR];
        let t0 = Instant::now();
        let k = inferensi::inferensi(std::hint::black_box(x));
        std::hint::black_box(k);
        t.push(t0.elapsed().as_nanos() as f64 / 1000.0);
    }
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());

    uji_muatan();

    let lolos = r.selisih_maks <= vektor_acuan::AMBANG_SELISIH_SKOR && r.beda_label <= vektor_acuan::AMBANG_BEDA_LABEL;
    eprintln!(
        "# model {} | {} vektor | selisih maks {:.3e} | selisih rerata {:.3e} | beda label {} | ambang {:.1e}/{} -> {}",
        model::MODEL_ID, r.jumlah, r.selisih_maks, r.selisih_rerata, r.beda_label,
        vektor_acuan::AMBANG_SELISIH_SKOR, vektor_acuan::AMBANG_BEDA_LABEL, if lolos { "LULUS" } else { "GAGAL" }
    );
    eprintln!("# waktu host (us, BUKAN angka papan): median {:.2}, p95 {:.2}, maks {:.2}", t[n / 2], t[n * 95 / 100], t[n - 1]);
    if !lolos {
        std::process::exit(1);
    }
}
