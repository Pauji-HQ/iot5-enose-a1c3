// setting yang bukan rahasia, aman di-commit.
// password wifi / mqtt taruh di config.rs (udah di .gitignore).
// nilai di sini harus sama dengan kontrak_mqtt_v1.0.md

// tenant di topik: 5A kel 1 - 5C kel 3
pub const TENANT: &str = "a1-c3";
// device_id: kelompok 01 papan 01. kalau ada papan baru jadi g01-b02 dst
pub const DEVICE_ID: &str = "g01-b01";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    // pakai data D1 dari flash, kunci jawabannya ada
    Replay,
    // baca sensor beneran lewat ADS1115 (belum bisa dihitung akurasinya)
    Live,
}

// pilih mode di sini
pub const MODE: Mode = Mode::Replay;

// true = cuma data uji (8 data). false = semua 58 data, yang latih ditandai cuplikan_uji: false
pub const REPLAY_HANYA_UJI: bool = false;

// jeda kirim, sesuai kontrak bagian 3
pub const PERIODE_INFERENSI_MS: u64 = 1_000; // inference, max 1x/detik
pub const PERIODE_RAW_MS: u64 = 1_000; // raw (mode live), batasnya 10x/detik
pub const PERIODE_HEALTH_MS: u64 = 30_000; // health tiap 30 detik

// ADS1115: pin ADDR ke GND -> alamat 0x48, pakai kanal A0
pub const ADS_ADDRESS: u8 = 0x48;
pub const ADS_CHANNEL: u8 = 0;

// true = firmware ini sengaja gagal uji mandiri habis OTA (buat uji I4 / T-OTA-04).
// build 1 firmware versi lebih tinggi dengan true, kirim lewat OTA, papan harus balik ke slot lama
// dan lapor ROLLED_BACK. firmware normal WAJIB false
pub const PAKSA_GAGAL_UJI_MANDIRI: bool = false;

// true = pas nyala tes vektor acuan + ukur waktu dulu sebelum wifi.
// log serialnya disimpan, terus diolah pakai tools/bandingkan_acuan.py & tools/ambil_waktu.py
pub const UJI_SAAT_BOOT: bool = true;
// berapa kali ngukur waktu inferensi (panduan minta minimal 1000)
pub const PENGULANGAN_WAKTU: usize = 1000;
