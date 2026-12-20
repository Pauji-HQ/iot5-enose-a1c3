// bagian yang ga butuh hardware: buffer teks, parser JSON kecil, SHA-256, base64,
// state OTA (kontrak_ota_v1.0.md punya 5C), dan catatan OTA yang disimpan di flash.
// bisa dites di laptop:
//   rustc --edition 2024 --test src/logic.rs -o logic_tests && ./logic_tests
//
// alur OTA (topik iot5/{tenant}/{device_id}/ota/...):
//   offer  (5C -> papan)  manifes: versi, sha256 total, ukuran, jumlah potongan, timeout
//   chunk  (5C -> papan)  {"seq":N,"data":"<base64>","chunk_sha256":"..."} 1024 byte per potongan
//   ack    (papan -> 5C)  {"campaign_id","seq","diterima","chunk_hash_cocok"} tiap potongan
//   status (papan -> 5C)  10 state: IDLE .. CONFIRMED / FAILED / ROLLED_BACK
// file ini cuma ngurus logika. nulis flash, reboot, kirim mqtt ada di ota.rs & telemetri.rs

use core::fmt::Write as _;

// buffer teks ukuran tetap. kalau penuh write! balikin error, ga panic
#[derive(Clone)]
pub struct FixedBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> FixedBuf<N> {
    pub const fn new() -> Self {
        Self { buf: [0; N], len: 0 }
    }

    // isi dari string, kepotong kalau kepanjangan
    pub fn dari(s: &str) -> Self {
        let mut b = Self::new();
        let n = s.len().min(N);
        b.buf[..n].copy_from_slice(&s.as_bytes()[..n]);
        b.len = n;
        b
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("<utf8?>")
    }
}

impl<const N: usize> Default for FixedBuf<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> core::fmt::Write for FixedBuf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let b = s.as_bytes();
        if self.len + b.len() > N {
            return Err(core::fmt::Error);
        }
        self.buf[self.len..self.len + b.len()].copy_from_slice(b);
        self.len += b.len();
        Ok(())
    }
}

// ambil nilai dari "key": nilai di JSON simpel (ga ada escape / nested). string tanpa kutip
pub fn json_raw<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let mut pat: FixedBuf<40> = FixedBuf::new();
    write!(pat, "\"{}\"", key).ok()?;
    let idx = s.find(pat.as_str())?;
    let rest = s[idx + pat.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    if let Some(r) = rest.strip_prefix('"') {
        let end = r.find('"')?;
        Some(&r[..end])
    } else {
        let end = rest
            .find(|c: char| c == ',' || c == '}' || c.is_whitespace())
            .unwrap_or(rest.len());
        Some(&rest[..end])
    }
}

// ambil angka bulat dari "key": 300 (300.0 juga bisa)
pub fn json_u32(s: &str, key: &str) -> Option<u32> {
    let raw = json_raw(s, key)?;
    raw.parse::<u32>()
        .ok()
        .or_else(|| raw.parse::<f32>().ok().filter(|f| *f >= 0.0).map(|f| f as u32))
}

pub fn json_bool(s: &str, key: &str) -> Option<bool> {
    match json_raw(s, key)? {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

// CRC32 (sama kayak zlib.crc32 di python). sekarang cuma dipakai buat ngecek catatan OTA di flash

pub const CRC32_INIT: u32 = 0xFFFF_FFFF;

pub fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    crc
}

pub fn crc32_finish(crc: u32) -> u32 {
    crc ^ 0xFFFF_FFFF
}

// SHA-256 (FIPS 180-4), ditulis sendiri biar ga nambah crate & bisa dites pakai rustc doang

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub struct Sha256 {
    h: [u32; 8],
    blok: [u8; 64],
    isi: usize,
    total: u64,
}

impl Sha256 {
    pub const fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            blok: [0; 64],
            isi: 0,
            total: 0,
        }
    }

    fn proses(&mut self) {
        let mut w = [0u32; 64];
        for (i, k) in self.blok.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([k[0], k[1], k[2], k[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K256[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in self.h.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *x = x.wrapping_add(y);
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total += data.len() as u64;
        while !data.is_empty() {
            let n = (64 - self.isi).min(data.len());
            self.blok[self.isi..self.isi + n].copy_from_slice(&data[..n]);
            self.isi += n;
            data = &data[n..];
            if self.isi == 64 {
                self.proses();
                self.isi = 0;
            }
        }
    }

    pub fn finish(mut self) -> [u8; 32] {
        let bit = self.total * 8;
        self.update(&[0x80]);
        while self.isi != 56 {
            self.update(&[0]);
        }
        self.update(&bit.to_be_bytes());
        let mut out = [0u8; 32];
        for (i, v) in self.h.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
        }
        out
    }
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finish()
}

// "ab12.." (64 karakter hex) -> 32 byte. huruf besar/kecil boleh
pub fn hex32(s: &str) -> Option<[u8; 32]> {
    let b = s.as_bytes();
    if b.len() != 64 {
        return None;
    }
    let nilai = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    };
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = nilai(b[2 * i])? << 4 | nilai(b[2 * i + 1])?;
    }
    Some(out)
}

// base64 standar (A-Z a-z 0-9 + /, pakai '='). balikin jumlah byte, None kalau rusak / ga muat
pub fn base64_decode(s: &str, out: &mut [u8]) -> Option<usize> {
    let b = s.as_bytes();
    if !b.len().is_multiple_of(4) {
        return None;
    }
    let nilai = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let mut n = 0;
    for (i, g) in b.chunks_exact(4).enumerate() {
        let akhir = i == b.len() / 4 - 1;
        let pad = if akhir { g.iter().rev().take_while(|&&c| c == b'=').count() } else { 0 };
        if pad > 2 {
            return None;
        }
        let mut v = 0u32;
        for (j, &c) in g.iter().enumerate() {
            v <<= 6;
            if j < 4 - pad {
                v |= nilai(c)?;
            }
        }
        let byte = [(v >> 16) as u8, (v >> 8) as u8, v as u8];
        let jumlah = 3 - pad;
        if n + jumlah > out.len() {
            return None;
        }
        out[n..n + jumlah].copy_from_slice(&byte[..jumlah]);
        n += jumlah;
    }
    Some(n)
}

// versi "X.Y.Z" -> kode angka buat dibandingin. disamain sama contoh di kontrak OTA
// (1.0.2 -> 2): kode = (X-1)*10000 + Y*100 + Z
pub fn kode_versi(v: &str) -> Option<u32> {
    let inti = v.split(['-', '+']).next()?;
    let mut it = inti.split('.');
    let x: u32 = it.next()?.parse().ok()?;
    let y: u32 = it.next()?.parse().ok()?;
    let z: u32 = it.next()?.parse().ok()?;
    if it.next().is_some() || y > 99 || z > 99 {
        return None;
    }
    Some((x * 10_000 + y * 100 + z).saturating_sub(10_000))
}

// ===== OTA (kontrak_ota_v1.0.md) =====

pub const UKURAN_POTONGAN_MAKS: usize = 1024;
// 2048 potongan x 1 KB = 2 MB = ukuran slot ota_0/ota_1
pub const JUMLAH_POTONGAN_MAKS: u32 = 2048;
// tiap berapa potongan kirim status DOWNLOADING (biar dasbor D4 jalan, ga nyepam)
pub const LAPOR_TIAP_POTONGAN: u32 = 64;
// ga ada potongan baru segini lama (server berhenti ngirim) -> FAILED, telemetri jalan lagi
pub const BATAS_DIAM_MS: u64 = 30_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OtaState {
    Idle,
    Offered,
    Downloading,
    Verifying,
    ReadyToBoot,
    Rebooting,
    SelfTest,
    Confirmed,
    Failed,
    RolledBack,
}

impl OtaState {
    pub fn as_str(self) -> &'static str {
        match self {
            OtaState::Idle => "IDLE",
            OtaState::Offered => "OFFERED",
            OtaState::Downloading => "DOWNLOADING",
            OtaState::Verifying => "VERIFYING",
            OtaState::ReadyToBoot => "READY_TO_BOOT",
            OtaState::Rebooting => "REBOOTING",
            OtaState::SelfTest => "SELF_TEST",
            OtaState::Confirmed => "CONFIRMED",
            OtaState::Failed => "FAILED",
            OtaState::RolledBack => "ROLLED_BACK",
        }
    }
}

#[derive(Clone)]
pub struct Manifes {
    pub campaign_id: FixedBuf<48>,
    pub fw_version: FixedBuf<24>,
    pub fw_version_code: u32,
    pub fw_sha256: [u8; 32],
    pub ukuran: u32,
    pub ukuran_potongan: u32,
    pub jumlah_potongan: u32,
    pub min_kode: u32,
    pub boleh_turun: bool,
    pub timeout_unduh_s: u32,
    pub timeout_uji_s: u32,
}

// hasil baca ota/offer
pub enum Tawaran {
    // bukan buat papan ini, atau ga kebaca sama sekali
    Abaikan,
    // kebaca tapi ditolak. campaign_id tetap dibawa biar status FAILED-nya nyambung
    Ditolak { campaign_id: FixedBuf<48>, fw_sasaran: FixedBuf<24>, alasan: &'static str },
    Diterima,
}

pub fn parse_manifes(s: &str, device_id: &str) -> Result<Manifes, &'static str> {
    let ambil = |k| json_raw(s, k).ok_or("manifes_tidak_sah");
    let angka = |k| json_u32(s, k).ok_or("manifes_tidak_sah");
    if ambil("schema_version")? != "1.0" {
        return Err("versi_skema_tidak_dikenal");
    }
    if ambil("device_id")? != device_id {
        return Err("device_id_lain");
    }
    if ambil("chunk_encoding")? != "base64" {
        return Err("encoding_tidak_didukung");
    }
    let m = Manifes {
        campaign_id: FixedBuf::dari(ambil("campaign_id")?),
        fw_version: FixedBuf::dari(ambil("fw_version")?),
        fw_version_code: angka("fw_version_code")?,
        fw_sha256: hex32(ambil("fw_sha256")?).ok_or("manifes_tidak_sah")?,
        ukuran: angka("fw_size_byte")?,
        ukuran_potongan: angka("chunk_size_byte")?,
        jumlah_potongan: angka("chunk_count")?,
        min_kode: json_u32(s, "min_fw_version_code").unwrap_or(0),
        boleh_turun: json_bool(s, "allow_downgrade").unwrap_or(false),
        timeout_unduh_s: json_u32(s, "timeout_unduh_s").unwrap_or(300),
        timeout_uji_s: json_u32(s, "timeout_self_test_s").unwrap_or(30),
    };
    if m.ukuran_potongan == 0 || m.ukuran_potongan as usize > UKURAN_POTONGAN_MAKS {
        return Err("ukuran_potongan_tidak_didukung");
    }
    if m.ukuran == 0 || m.jumlah_potongan != m.ukuran.div_ceil(m.ukuran_potongan) {
        return Err("manifes_tidak_sah");
    }
    Ok(m)
}

// pemeriksaan wajib di kontrak OTA bagian 2
pub fn periksa_manifes(m: &Manifes, kode_berjalan: u32, kapasitas_slot: u32) -> Result<(), &'static str> {
    if m.fw_version_code <= kode_berjalan && !m.boleh_turun {
        return Err("versi_turun");
    }
    if kode_berjalan < m.min_kode {
        return Err("versi_berjalan_terlalu_lama");
    }
    if m.ukuran > kapasitas_slot || m.jumlah_potongan > JUMLAH_POTONGAN_MAKS {
        return Err("ukuran_melebihi_slot");
    }
    Ok(())
}

pub struct Potongan<'a> {
    pub campaign_id: &'a str,
    pub seq: u32,
    pub total: u32,
    pub data: &'a str,
    pub sha: &'a str,
}

pub fn parse_potongan(s: &str) -> Option<Potongan<'_>> {
    Some(Potongan {
        campaign_id: json_raw(s, "campaign_id")?,
        seq: json_u32(s, "seq")?,
        total: json_u32(s, "total")?,
        data: json_raw(s, "data")?,
        sha: json_raw(s, "chunk_sha256")?,
    })
}

// tempat nulis firmware (slot OTA berikutnya di flash, memori pas tes)
pub trait FirmwareSink {
    fn capacity(&mut self) -> u32;
    fn write_at(&mut self, offset: u32, data: &[u8]) -> bool;
    fn read_at(&mut self, offset: u32, buf: &mut [u8]) -> bool;
}

// balasan buat 1 potongan
#[derive(Debug, PartialEq, Eq)]
pub enum HasilPotongan {
    // bukan kampanye yang lagi jalan, ga usah dibales
    Abaikan,
    Ack {
        seq: u32,
        diterima: bool,
        hash_cocok: bool,
        // Some = OTA gagal (kirim FAILED)
        gagal: Option<&'static str>,
        // semua potongan udah masuk, lanjut VERIFYING
        lengkap: bool,
        // waktunya lapor progress DOWNLOADING
        lapor: bool,
    },
}

// state machine sisi papan. ga nyentuh jaringan / flash langsung
pub struct KlienOta {
    pub state: OtaState,
    pub manifes: Option<Manifes>,
    tanda: [u8; (JUMLAH_POTONGAN_MAKS / 8) as usize],
    pub diterima: u32,
    mulai_ms: u64,
    terakhir_ms: u64,
}

impl KlienOta {
    pub const fn new() -> Self {
        Self { state: OtaState::Idle, manifes: None, tanda: [0; (JUMLAH_POTONGAN_MAKS / 8) as usize], diterima: 0, mulai_ms: 0, terakhir_ms: 0 }
    }

    // lagi download? (telemetri distop dulu selama ini)
    pub fn sibuk(&self) -> bool {
        matches!(self.state, OtaState::Downloading | OtaState::Verifying)
    }

    pub fn total(&self) -> u32 {
        self.manifes.as_ref().map_or(0, |m| m.jumlah_potongan)
    }

    // tawaran baru selalu ngereset sesi lama (server cuma jalanin 1 kampanye per papan)
    pub fn on_offer<S: FirmwareSink>(&mut self, payload: &[u8], device_id: &str, kode_berjalan: u32, sink: &mut S, now_ms: u64) -> Tawaran {
        let Ok(s) = core::str::from_utf8(payload) else { return Tawaran::Abaikan };
        let m = match parse_manifes(s, device_id) {
            Ok(m) => m,
            Err("device_id_lain") => return Tawaran::Abaikan,
            Err(alasan) => {
                let Some(c) = json_raw(s, "campaign_id") else { return Tawaran::Abaikan };
                *self = Self::new();
                self.state = OtaState::Failed;
                return Tawaran::Ditolak {
                    campaign_id: FixedBuf::dari(c),
                    fw_sasaran: FixedBuf::dari(json_raw(s, "fw_version").unwrap_or("")),
                    alasan,
                };
            }
        };
        *self = Self::new();
        if let Err(alasan) = periksa_manifes(&m, kode_berjalan, sink.capacity()) {
            self.state = OtaState::Failed;
            return Tawaran::Ditolak { campaign_id: m.campaign_id.clone(), fw_sasaran: m.fw_version.clone(), alasan };
        }
        self.manifes = Some(m);
        self.state = OtaState::Downloading;
        self.mulai_ms = now_ms;
        self.terakhir_ms = now_ms;
        Tawaran::Diterima
    }

    pub fn on_chunk<S: FirmwareSink>(&mut self, payload: &[u8], sink: &mut S, now_ms: u64) -> HasilPotongan {
        let Ok(s) = core::str::from_utf8(payload) else { return HasilPotongan::Abaikan };
        let Some(p) = parse_potongan(s) else { return HasilPotongan::Abaikan };
        let Some(m) = self.manifes.as_ref() else { return HasilPotongan::Abaikan };
        if self.state != OtaState::Downloading || p.campaign_id != m.campaign_id.as_str() {
            return HasilPotongan::Abaikan;
        }
        let tolak = |seq, cocok, alasan| HasilPotongan::Ack { seq, diterima: false, hash_cocok: cocok, gagal: Some(alasan), lengkap: false, lapor: false };
        if p.seq >= m.jumlah_potongan || p.total != m.jumlah_potongan {
            self.state = OtaState::Failed;
            return tolak(p.seq, false, "potongan_tidak_sah");
        }
        let mut isi = [0u8; UKURAN_POTONGAN_MAKS];
        let harus = if p.seq == m.jumlah_potongan - 1 {
            m.ukuran - p.seq * m.ukuran_potongan
        } else {
            m.ukuran_potongan
        } as usize;
        let n = match base64_decode(p.data, &mut isi) {
            Some(n) if n == harus => n,
            _ => {
                self.state = OtaState::Failed;
                return tolak(p.seq, false, "potongan_tidak_sah");
            }
        };
        if hex32(p.sha) != Some(sha256(&isi[..n])) {
            self.state = OtaState::Failed;
            return tolak(p.seq, false, "hash_potongan_tidak_cocok");
        }
        // nulis di offset seq*ukuran -> kalau potongan dikirim ulang, hasilnya tetap sama
        if !sink.write_at(p.seq * m.ukuran_potongan, &isi[..n]) {
            self.state = OtaState::Failed;
            return tolak(p.seq, true, "flash_error");
        }
        self.terakhir_ms = now_ms;
        let (i, bit) = ((p.seq / 8) as usize, 1u8 << (p.seq % 8));
        if self.tanda[i] & bit == 0 {
            self.tanda[i] |= bit;
            self.diterima += 1;
        }
        let lengkap = self.diterima == m.jumlah_potongan;
        if lengkap {
            self.state = OtaState::Verifying;
        }
        HasilPotongan::Ack { seq: p.seq, diterima: true, hash_cocok: true, gagal: None, lengkap, lapor: self.diterima.is_multiple_of(LAPOR_TIAP_POTONGAN) }
    }

    // dipanggil berkala. Some(alasan) kalau download kelamaan / server berhenti ngirim
    pub fn tick(&mut self, now_ms: u64) -> Option<&'static str> {
        let m = self.manifes.as_ref()?;
        let lewat_batas = now_ms.saturating_sub(self.mulai_ms) > m.timeout_unduh_s as u64 * 1000;
        let diam = now_ms.saturating_sub(self.terakhir_ms) > BATAS_DIAM_MS;
        if self.state == OtaState::Downloading && (lewat_batas || diam) {
            self.state = OtaState::Failed;
            return Some("unduh_tidak_lengkap");
        }
        None
    }

    // baca ulang slot dari flash terus hitung sha256 total. yang dicek isi flash beneran
    pub fn verifikasi<S: FirmwareSink>(&mut self, sink: &mut S) -> Result<(), &'static str> {
        let Some(m) = self.manifes.as_ref() else { return Err("manifes_tidak_sah") };
        let mut h = Sha256::new();
        let mut buf = [0u8; UKURAN_POTONGAN_MAKS];
        let mut off = 0u32;
        while off < m.ukuran {
            let n = ((m.ukuran - off) as usize).min(buf.len());
            if !sink.read_at(off, &mut buf[..n]) {
                self.state = OtaState::Failed;
                return Err("flash_error");
            }
            h.update(&buf[..n]);
            off += n as u32;
        }
        if h.finish() != m.fw_sha256 {
            self.state = OtaState::Failed;
            return Err("hash_tidak_cocok");
        }
        self.state = OtaState::ReadyToBoot;
        Ok(())
    }
}

impl Default for KlienOta {
    fn default() -> Self {
        Self::new()
    }
}

// ===== catatan OTA di flash (partisi nvs, ga dipakai buat hal lain) =====
// dibutuhin biar firmware tahu habis reboot: lagi uji mandiri? atau habis dibalikin (rollback)?

pub const UKURAN_CATATAN: usize = 160;
const MAGIC_CATATAN: &[u8; 4] = b"OTA1";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tahap {
    // baru pindah ke slot baru, belum lulus uji mandiri
    UjiMandiri = 1,
    // uji mandiri gagal, udah balik ke slot lama, tinggal lapor ROLLED_BACK
    Dibatalkan = 2,
}

#[derive(Clone)]
pub struct Catatan {
    pub tahap: Tahap,
    // 0 = factory, 1 = ota_0, 2 = ota_1
    pub slot_lama: u8,
    pub slot_baru: u8,
    // udah berapa kali boot di slot baru tanpa lulus (jaga-jaga kalau crash terus)
    pub percobaan: u8,
    pub timeout_uji_s: u16,
    // jumlah potongan kampanye, biar status SELF_TEST/CONFIRMED tetap nunjukin n/n di dasbor
    pub jumlah_potongan: u16,
    pub campaign_id: FixedBuf<48>,
    pub fw_lama: FixedBuf<24>,
    pub fw_baru: FixedBuf<24>,
    pub alasan: FixedBuf<32>,
}

fn taruh<const N: usize>(out: &mut [u8], pos: &mut usize, t: &FixedBuf<N>) {
    out[*pos] = t.len() as u8;
    out[*pos + 1..*pos + 1 + t.len()].copy_from_slice(t.as_bytes());
    *pos += 1 + N;
}

fn ambil<const N: usize>(src: &[u8], pos: &mut usize) -> Option<FixedBuf<N>> {
    let n = src[*pos] as usize;
    if n > N {
        return None;
    }
    let s = core::str::from_utf8(&src[*pos + 1..*pos + 1 + n]).ok()?;
    *pos += 1 + N;
    Some(FixedBuf::dari(s))
}

impl Catatan {
    pub fn simpan(&self) -> [u8; UKURAN_CATATAN] {
        let mut b = [0xFFu8; UKURAN_CATATAN];
        b[..4].copy_from_slice(MAGIC_CATATAN);
        b[4] = self.tahap as u8;
        b[5] = self.slot_lama;
        b[6] = self.slot_baru;
        b[7] = self.percobaan;
        b[8..10].copy_from_slice(&self.timeout_uji_s.to_le_bytes());
        b[10..12].copy_from_slice(&self.jumlah_potongan.to_le_bytes());
        let mut pos = 12;
        taruh(&mut b, &mut pos, &self.campaign_id);
        taruh(&mut b, &mut pos, &self.fw_lama);
        taruh(&mut b, &mut pos, &self.fw_baru);
        taruh(&mut b, &mut pos, &self.alasan);
        let crc = crc32_finish(crc32_update(CRC32_INIT, &b[..pos]));
        b[pos..pos + 4].copy_from_slice(&crc.to_le_bytes());
        b
    }

    // None = kosong / rusak (flash yang baru dihapus isinya 0xFF semua)
    pub fn baca(b: &[u8; UKURAN_CATATAN]) -> Option<Self> {
        if &b[..4] != MAGIC_CATATAN {
            return None;
        }
        let tahap = match b[4] {
            1 => Tahap::UjiMandiri,
            2 => Tahap::Dibatalkan,
            _ => return None,
        };
        let mut pos = 12;
        let campaign_id = ambil::<48>(b, &mut pos)?;
        let fw_lama = ambil::<24>(b, &mut pos)?;
        let fw_baru = ambil::<24>(b, &mut pos)?;
        let alasan = ambil::<32>(b, &mut pos)?;
        let crc = u32::from_le_bytes([b[pos], b[pos + 1], b[pos + 2], b[pos + 3]]);
        if crc != crc32_finish(crc32_update(CRC32_INIT, &b[..pos])) {
            return None;
        }
        Some(Self {
            tahap,
            slot_lama: b[5],
            slot_baru: b[6],
            percobaan: b[7],
            timeout_uji_s: u16::from_le_bytes([b[8], b[9]]),
            jumlah_potongan: u16::from_le_bytes([b[10], b[11]]),
            campaign_id,
            fw_lama,
            fw_baru,
            alasan,
        })
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::string::String;
    use std::vec;
    use std::vec::Vec;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| std::format!("{:02x}", x)).collect()
    }

    // encoder base64 cuma buat bikin data tes
    fn b64(data: &[u8]) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in data.chunks(3) {
            let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= c.len() {
                    s.push(T[(v >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    s.push('=');
                }
            }
        }
        s
    }

    struct MemSink {
        mem: Vec<u8>,
        rusak: bool,
    }

    impl FirmwareSink for MemSink {
        fn capacity(&mut self) -> u32 {
            self.mem.len() as u32
        }
        fn write_at(&mut self, off: u32, data: &[u8]) -> bool {
            if self.rusak {
                return false;
            }
            self.mem[off as usize..off as usize + data.len()].copy_from_slice(data);
            true
        }
        fn read_at(&mut self, off: u32, buf: &mut [u8]) -> bool {
            buf.copy_from_slice(&self.mem[off as usize..off as usize + buf.len()]);
            true
        }
    }

    fn sink() -> MemSink {
        MemSink { mem: vec![0xFF; 64 * 1024], rusak: false }
    }

    fn firmware(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 7 + i / 300) as u8).collect()
    }

    fn manifes(fw: &[u8], versi: &str, kode: u32) -> String {
        std::format!(
            "{{\"schema_version\":\"1.0\",\"campaign_id\":\"ota-20261218-01\",\"device_id\":\"g01-b01\",\
\"ts\":\"2026-12-18T00:00:00Z\",\"fw_version\":\"{}\",\"fw_version_code\":{},\"fw_sha256\":\"{}\",\
\"fw_size_byte\":{},\"chunk_size_byte\":1024,\"chunk_count\":{},\"chunk_encoding\":\"base64\",\
\"min_fw_version_code\":0,\"allow_downgrade\":false,\"timeout_unduh_s\":300,\"timeout_self_test_s\":30}}",
            versi, kode, hex(&sha256(fw)), fw.len(), fw.len().div_ceil(1024)
        )
    }

    fn potongan(fw: &[u8], seq: usize) -> String {
        let c = fw.chunks(1024).nth(seq).unwrap();
        std::format!(
            "{{\"schema_version\":\"1.0\",\"campaign_id\":\"ota-20261218-01\",\"device_id\":\"g01-b01\",\
\"seq\":{},\"total\":{},\"data\":\"{}\",\"chunk_sha256\":\"{}\"}}",
            seq, fw.len().div_ceil(1024), b64(c), hex(&sha256(c))
        )
    }

    #[test]
    fn sha256_vektor_standar() {
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let panjang = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(hex(&sha256(panjang)), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
        let juta = vec![b'a'; 1_000_000];
        assert_eq!(hex(&sha256(&juta)), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    }

    #[test]
    fn sha256_bertahap_sama_dengan_sekaligus() {
        let d = firmware(5000);
        let mut h = Sha256::new();
        for c in d.chunks(333) {
            h.update(c);
        }
        assert_eq!(h.finish(), sha256(&d));
    }

    #[test]
    fn base64_bolak_balik() {
        let mut out = [0u8; 16];
        for n in 0..12 {
            let d = firmware(n);
            let k = base64_decode(&b64(&d), &mut out).unwrap();
            assert_eq!(&out[..k], &d[..]);
        }
        assert_eq!(base64_decode("TWFu", &mut out), Some(3));
        assert_eq!(&out[..3], b"Man");
        assert_eq!(base64_decode("TWE", &mut out), None);
        assert_eq!(base64_decode("TW!u", &mut out), None);
        assert_eq!(base64_decode("TWFuTWFu", &mut [0u8; 5]), None);
    }

    #[test]
    fn hex_dan_kode_versi() {
        assert!(hex32(&"Ab".repeat(32)).is_some());
        assert!(hex32("abc").is_none());
        assert_eq!(kode_versi("1.0.2"), Some(2));
        assert_eq!(kode_versi("1.0.0"), Some(0));
        assert_eq!(kode_versi("1.2.3"), Some(203));
        assert_eq!(kode_versi("2.0.0"), Some(10_000));
        assert_eq!(kode_versi("1.0.3-uji"), Some(3));
        assert_eq!(kode_versi("1.0"), None);
    }

    #[test]
    fn json_dasar() {
        let s = r#"{"a":"x","n":300,"f":1.0,"b":true}"#;
        assert_eq!(json_raw(s, "a"), Some("x"));
        assert_eq!(json_u32(s, "n"), Some(300));
        assert_eq!(json_u32(s, "f"), Some(1));
        assert_eq!(json_bool(s, "b"), Some(true));
        assert_eq!(json_bool(s, "a"), None);
    }

    #[test]
    fn ota_lengkap_berhasil() {
        let fw = firmware(5 * 1024 + 77);
        let mut s = sink();
        let mut k = KlienOta::new();
        assert!(matches!(k.on_offer(manifes(&fw, "1.0.1", 1).as_bytes(), "g01-b01", 0, &mut s, 0), Tawaran::Diterima));
        assert_eq!(k.state, OtaState::Downloading);
        assert_eq!(k.total(), 6);
        for seq in 0..6 {
            let h = k.on_chunk(potongan(&fw, seq).as_bytes(), &mut s, 0);
            assert_eq!(h, HasilPotongan::Ack { seq: seq as u32, diterima: true, hash_cocok: true, gagal: None, lengkap: seq == 5, lapor: false });
        }
        assert_eq!(k.state, OtaState::Verifying);
        assert_eq!(k.verifikasi(&mut s), Ok(()));
        assert_eq!(k.state, OtaState::ReadyToBoot);
        assert_eq!(&s.mem[..fw.len()], &fw[..]);
    }

    #[test]
    fn potongan_dobel_dan_acak_tetap_benar() {
        let fw = firmware(4 * 1024);
        let mut s = sink();
        let mut k = KlienOta::new();
        k.on_offer(manifes(&fw, "1.0.1", 1).as_bytes(), "g01-b01", 0, &mut s, 0);
        for seq in [2, 0, 0, 3, 2] {
            k.on_chunk(potongan(&fw, seq).as_bytes(), &mut s, 0);
        }
        assert_eq!(k.diterima, 3);
        assert_eq!(k.state, OtaState::Downloading);
        assert!(matches!(k.on_chunk(potongan(&fw, 1).as_bytes(), &mut s, 0), HasilPotongan::Ack { lengkap: true, .. }));
        assert_eq!(k.verifikasi(&mut s), Ok(()));
    }

    #[test]
    fn tolak_versi_turun_ukuran_dan_device_lain() {
        let fw = firmware(2048);
        let mut s = sink();
        let mut k = KlienOta::new();
        match k.on_offer(manifes(&fw, "1.0.1", 1).as_bytes(), "g01-b01", 1, &mut s, 0) {
            Tawaran::Ditolak { alasan, campaign_id, .. } => {
                assert_eq!(alasan, "versi_turun");
                assert_eq!(campaign_id.as_str(), "ota-20261218-01");
            }
            _ => panic!(),
        }
        assert_eq!(k.state, OtaState::Failed);
        let mut kecil = MemSink { mem: vec![0; 1024], rusak: false };
        assert!(matches!(k.on_offer(manifes(&fw, "1.0.2", 2).as_bytes(), "g01-b01", 0, &mut kecil, 0),
            Tawaran::Ditolak { alasan: "ukuran_melebihi_slot", .. }));
        assert!(matches!(k.on_offer(manifes(&fw, "1.0.2", 2).as_bytes(), "g01-b02", 0, &mut s, 0), Tawaran::Abaikan));
        let rusak = manifes(&fw, "1.0.2", 2).replace("base64", "hex");
        assert!(matches!(k.on_offer(rusak.as_bytes(), "g01-b01", 0, &mut s, 0),
            Tawaran::Ditolak { alasan: "encoding_tidak_didukung", .. }));
    }

    #[test]
    fn boleh_turun_kalau_diizinkan() {
        let fw = firmware(1000);
        let m = manifes(&fw, "1.0.0", 0).replace("\"allow_downgrade\":false", "\"allow_downgrade\":true");
        let mut k = KlienOta::new();
        assert!(matches!(k.on_offer(m.as_bytes(), "g01-b01", 3, &mut sink(), 0), Tawaran::Diterima));
    }

    #[test]
    fn hash_potongan_salah_gagal() {
        let fw = firmware(3000);
        let mut s = sink();
        let mut k = KlienOta::new();
        k.on_offer(manifes(&fw, "1.0.1", 1).as_bytes(), "g01-b01", 0, &mut s, 0);
        let salah = potongan(&fw, 0).replace(&hex(&sha256(&fw[..1024])), &"0".repeat(64));
        assert_eq!(k.on_chunk(salah.as_bytes(), &mut s, 0),
            HasilPotongan::Ack { seq: 0, diterima: false, hash_cocok: false, gagal: Some("hash_potongan_tidak_cocok"), lengkap: false, lapor: false });
        assert_eq!(k.state, OtaState::Failed);
        assert_eq!(k.on_chunk(potongan(&fw, 1).as_bytes(), &mut s, 0), HasilPotongan::Abaikan);
    }

    #[test]
    fn hash_total_salah_ketahuan_saat_verifikasi() {
        let fw = firmware(2500);
        let mut lain = fw.clone();
        lain[10] ^= 1;
        let m = manifes(&fw, "1.0.1", 1).replace(&hex(&sha256(&fw)), &hex(&sha256(&lain)));
        let mut s = sink();
        let mut k = KlienOta::new();
        k.on_offer(m.as_bytes(), "g01-b01", 0, &mut s, 0);
        for seq in 0..3 {
            k.on_chunk(potongan(&fw, seq).as_bytes(), &mut s, 0);
        }
        assert_eq!(k.verifikasi(&mut s), Err("hash_tidak_cocok"));
        assert_eq!(k.state, OtaState::Failed);
    }

    #[test]
    fn flash_rusak_dan_timeout() {
        let fw = firmware(2000);
        let mut s = sink();
        let mut k = KlienOta::new();
        k.on_offer(manifes(&fw, "1.0.1", 1).as_bytes(), "g01-b01", 0, &mut s, 1_000);
        assert_eq!(k.tick(20_000), None);
        // server berhenti ngirim > 30 detik
        assert_eq!(k.tick(32_000), Some("unduh_tidak_lengkap"));
        assert_eq!(k.state, OtaState::Failed);
        // potongan terus dateng tapi total lewat timeout_unduh_s (300 s)
        k.on_offer(manifes(&fw, "1.0.1", 1).as_bytes(), "g01-b01", 0, &mut s, 1_000);
        for t in (10_000..=300_000).step_by(10_000) {
            k.on_chunk(potongan(&fw, 0).as_bytes(), &mut s, t);
            assert_eq!(k.tick(t + 1), None);
        }
        assert_eq!(k.tick(302_000), Some("unduh_tidak_lengkap"));
        assert_eq!(k.state, OtaState::Failed);
        k.on_offer(manifes(&fw, "1.0.1", 1).as_bytes(), "g01-b01", 0, &mut s, 0);
        s.rusak = true;
        assert!(matches!(k.on_chunk(potongan(&fw, 0).as_bytes(), &mut s, 0), HasilPotongan::Ack { gagal: Some("flash_error"), .. }));
    }

    #[test]
    fn potongan_kampanye_lain_diabaikan_dan_tawaran_baru_reset() {
        let fw = firmware(2048);
        let mut s = sink();
        let mut k = KlienOta::new();
        k.on_offer(manifes(&fw, "1.0.1", 1).as_bytes(), "g01-b01", 0, &mut s, 0);
        let lain = potongan(&fw, 0).replace("ota-20261218-01", "ota-lain");
        assert_eq!(k.on_chunk(lain.as_bytes(), &mut s, 0), HasilPotongan::Abaikan);
        k.on_chunk(potongan(&fw, 0).as_bytes(), &mut s, 0);
        assert_eq!(k.diterima, 1);
        k.on_offer(manifes(&fw, "1.0.1", 1).as_bytes(), "g01-b01", 0, &mut s, 0);
        assert_eq!(k.diterima, 0);
    }

    #[test]
    fn lapor_progres_tiap_64_potongan() {
        let fw = firmware(64 * 1024);
        let mut s = sink();
        let mut k = KlienOta::new();
        k.on_offer(manifes(&fw, "1.0.1", 1).as_bytes(), "g01-b01", 0, &mut s, 0);
        let mut lapor = 0;
        for seq in 0..64 {
            if let HasilPotongan::Ack { lapor: true, .. } = k.on_chunk(potongan(&fw, seq).as_bytes(), &mut s, 0) {
                lapor += 1;
            }
        }
        assert_eq!(lapor, 1);
    }

    #[test]
    fn catatan_simpan_baca() {
        let c = Catatan {
            tahap: Tahap::UjiMandiri,
            slot_lama: 0,
            slot_baru: 1,
            percobaan: 2,
            timeout_uji_s: 30,
            jumlah_potongan: 1209,
            campaign_id: FixedBuf::dari("ota-20261218-01"),
            fw_lama: FixedBuf::dari("1.0.0"),
            fw_baru: FixedBuf::dari("1.0.1"),
            alasan: FixedBuf::new(),
        };
        let mut b = c.simpan();
        let d = Catatan::baca(&b).unwrap();
        assert_eq!(d.tahap, Tahap::UjiMandiri);
        assert_eq!((d.slot_lama, d.slot_baru, d.percobaan, d.timeout_uji_s, d.jumlah_potongan), (0, 1, 2, 30, 1209));
        assert_eq!(d.campaign_id.as_str(), "ota-20261218-01");
        assert_eq!(d.fw_baru.as_str(), "1.0.1");
        assert!(Catatan::baca(&[0xFF; UKURAN_CATATAN]).is_none());
        b[20] ^= 1;
        assert!(Catatan::baca(&b).is_none());
    }

    #[test]
    fn nama_state_sesuai_kontrak() {
        let semua = [OtaState::Idle, OtaState::Offered, OtaState::Downloading, OtaState::Verifying, OtaState::ReadyToBoot,
            OtaState::Rebooting, OtaState::SelfTest, OtaState::Confirmed, OtaState::Failed, OtaState::RolledBack];
        let nama: Vec<&str> = semua.iter().map(|s| s.as_str()).collect();
        assert_eq!(nama, ["IDLE", "OFFERED", "DOWNLOADING", "VERIFYING", "READY_TO_BOOT", "REBOOTING", "SELF_TEST", "CONFIRMED", "FAILED", "ROLLED_BACK"]);
    }
}
