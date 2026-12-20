// wifi + mqtt ke HiveMQ (MQTT 5, TLS port 8883)
// asalnya dari hivemq.rs project ETS, yang diubah:
//  - topik iot5/{tenant}/{device_id}/... dan isi JSON ikut kontrak (muatan.rs)
//  - replay: tebak + kirim telemetry/inference (QoS 1) tiap PERIODE_INFERENSI_MS
//    live: kirim telemetry/raw (QoS 0), ga nebak
//  - telemetry/health (QoS 1) tiap PERIODE_HEALTH_MS
//  - state/online retained + pesan wasiat (will) offline
//  - OTA ikut kontrak_ota_v1.0.md punya 5C: ota/offer + ota/chunk masuk, ota/ack + ota/status keluar,
//    uji mandiri habis reboot, kalau gagal balik ke slot lama (ROLLED_BACK)
//
// catatan:
//  - pakai RawMqttClient, bukan MqttClient. MqttClient nunggu PUBACK sambil ngebuang pesan lain
//    yang masuk (offer/chunk bisa ilang + koneksi diputus). di sini PUBACK dicatat aja,
//    semua paket masuk diurus di satu tempat (tunggu_paket)
//  - sesi TLS mbedtls ga aman kalau dibatalin pas lagi baca. with_timeout cuma dipasang pas nunggu
//    paket, dan pas OTA batas tunggunya dibikin panjang (5 detik) biar jarang kepotong

use embassy_net::dns::DnsQueryType;
use embassy_net::tcp::TcpSocket;
use embassy_net::{IpEndpoint, Stack};
use embassy_time::{Duration, Instant, Timer, with_timeout};
use embedded_io_async_06::{
    Error as Error06, ErrorKind as ErrorKind06, ErrorType as ErrorType06, Read as Read06,
    Write as Write06,
};
use log::{info, warn};
use mbedtls_rs::{AuthMode, ClientSessionConfig, Session, SessionConfig, Tls, TlsVersion};
use rust_mqtt::client::client_config::{ClientConfig, MqttVersion};
use rust_mqtt::client::raw_client::{Event, RawMqttClient};
use rust_mqtt::packet::v5::publish_packet::QualityOfService;
use rust_mqtt::packet::v5::reason_codes::ReasonCode;
use rust_mqtt::utils::rng_generator::CountingRng;
use static_cell::StaticCell;

use crate::akuisisi::{Live, Replay};
use crate::config;
use crate::inferensi::{inferensi, jalankan_uji_acuan};
use crate::logic::{Catatan, FixedBuf, HasilPotongan, KlienOta, OtaState, Tahap, Tawaran, kode_versi};
use crate::muatan::{self, Identitas, Kesehatan, Penghitung};
use crate::ota::{Penyimpanan, nama_kode};
use crate::pengaturan::{
    MODE, Mode, PAKSA_GAGAL_UJI_MANDIRI, PERIODE_HEALTH_MS, PERIODE_INFERENSI_MS, PERIODE_RAW_MS,
};
use crate::vektor_acuan::{AMBANG_BEDA_LABEL, AMBANG_SELISIH_SKOR};

// versi firmware, ambil dari Cargo.toml
pub const FW_VERSION: &str = env!("CARGO_PKG_VERSION");

const PING_PERIOD_MS: u64 = 30_000;
// PUBACK ga dateng segini lama -> anggap koneksi mati
const BATAS_PUBACK_MS: u64 = 15_000;
// boot di slot baru berkali-kali tanpa lulus -> langsung balik ke slot lama
const MAKS_PERCOBAAN_BOOT: u8 = 3;

// buffer mqtt: 1 potongan OTA = 1024 byte -> base64 1368 karakter + JSON + topik + header ~ 1,7 KB
const MQTT_BUF: usize = 2048;

static TCP_RX: StaticCell<[u8; 4096]> = StaticCell::new();
static TCP_TX: StaticCell<[u8; 2048]> = StaticCell::new();
static MQTT_RX: StaticCell<[u8; MQTT_BUF]> = StaticCell::new();
static MQTT_TX: StaticCell<[u8; MQTT_BUF]> = StaticCell::new();
static MASUK: StaticCell<[u8; MQTT_BUF]> = StaticCell::new();
static OTA: StaticCell<KlienOta> = StaticCell::new();

type Raw<'a, T> = RawMqttClient<'a, T, 5, CountingRng>;

// hitungan buat telemetry/health
struct Statistik {
    reconnect: u32,
    publish_gagal: u32,
    inferensi: u32,
}

// PUBACK yang lagi ditunggu (id paket + batas waktu)
struct Tertunda([Option<(u16, u64)>; 8]);

impl Tertunda {
    fn catat(&mut self, id: u16, now: u64) {
        // kalau penuh, yang paling lama ditimpa
        let i = self.0.iter().position(Option::is_none).unwrap_or(0);
        self.0[i] = Some((id, now + BATAS_PUBACK_MS));
    }
    fn lepas(&mut self, id: u16) {
        if let Some(x) = self.0.iter_mut().find(|x| matches!(x, Some((i, _)) if *i == id)) {
            *x = None;
        }
    }
    // PUBACK kode 0x10 ("no matching subscribers") ga bawa id dari rust-mqtt, lepas yang paling lama
    fn lepas_tertua(&mut self) {
        if let Some(x) = self.0.iter_mut().filter(|x| x.is_some()).min_by_key(|x| x.map(|(_, t)| t)) {
            *x = None;
        }
    }
    fn kosong(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }
    fn kedaluwarsa(&self, now: u64) -> bool {
        self.0.iter().flatten().any(|(_, t)| now > *t)
    }
}

// keadaan habis boot, dibaca dari catatan OTA
enum Pasca {
    Normal,
    // lagi uji mandiri di slot baru. batas = kapan harus udah CONFIRMED
    UjiMandiri { c: Catatan, batas_ms: u64 },
    // habis rollback, tinggal lapor ROLLED_BACK
    LaporBatal { c: Catatan },
}

struct Topik {
    inf: FixedBuf<96>,
    raw: FixedBuf<96>,
    health: FixedBuf<96>,
    online: FixedBuf<96>,
    offer: FixedBuf<96>,
    chunk: FixedBuf<96>,
    ack: FixedBuf<96>,
    status: FixedBuf<96>,
}

impl Topik {
    fn new(id: &Identitas) -> Self {
        let buat = |sub| {
            let mut t = FixedBuf::new();
            let _ = muatan::topik(&mut t, id, sub);
            t
        };
        Self {
            inf: buat("telemetry/inference"),
            raw: buat("telemetry/raw"),
            health: buat("telemetry/health"),
            online: buat("state/online"),
            offer: buat("ota/offer"),
            chunk: buat("ota/chunk"),
            ack: buat("ota/ack"),
            status: buat("ota/status"),
        }
    }
}

// rollback: tandai slot ini invalid, pilih slot lama, simpan alasan, restart.
// yang lapor ROLLED_BACK nanti firmware lama habis nyala
fn batalkan(simpan: &mut Penyimpanan, mut c: Catatan, alasan: &str) -> ! {
    warn!("[OTA] Uji mandiri gagal ({}). Balik ke slot {}.", alasan, nama_kode(Some(c.slot_lama)));
    simpan.tandai(false);
    let ok = simpan.pilih_slot(c.slot_lama);
    c.tahap = Tahap::Dibatalkan;
    c.alasan = FixedBuf::dari(alasan);
    let _ = simpan.tulis_catatan(&c);
    if !ok {
        warn!("[OTA] Gagal pindah slot!");
    }
    esp_hal::system::software_reset();
}

fn cek_batas_uji(simpan: &mut Penyimpanan, pasca: &mut Pasca) {
    if let Pasca::UjiMandiri { c, batas_ms } = pasca {
        if Instant::now().as_millis() > *batas_ms {
            batalkan(simpan, c.clone(), "uji_mandiri_timeout");
        }
    }
}

// cek catatan OTA waktu nyala, sebelum wifi
fn cek_pasca_boot(simpan: &mut Penyimpanan, slot: Option<u8>) -> Pasca {
    let Some(mut c) = simpan.baca_catatan() else { return Pasca::Normal };
    match c.tahap {
        Tahap::Dibatalkan => Pasca::LaporBatal { c },
        Tahap::UjiMandiri if slot != Some(c.slot_baru) => {
            // otadata nunjuk slot baru tapi yang jalan slot lain -> bootloader ga mau boot slot baru
            c.tahap = Tahap::Dibatalkan;
            c.alasan = FixedBuf::dari("gagal_boot");
            let _ = simpan.tulis_catatan(&c);
            Pasca::LaporBatal { c }
        }
        Tahap::UjiMandiri => {
            info!("[OTA] Boot pertama di slot baru, uji mandiri (percobaan ke-{}).", c.percobaan + 1);
            if c.percobaan >= MAKS_PERCOBAAN_BOOT {
                batalkan(simpan, c, "gagal_boot_berulang");
            }
            c.percobaan += 1;
            let _ = simpan.tulis_catatan(&c);
            // uji 1: inferensi vektor acuan harus sama kayak Python
            let r = jalankan_uji_acuan(|_, _, _, _| {});
            if r.selisih_maks > AMBANG_SELISIH_SKOR || r.beda_label > AMBANG_BEDA_LABEL {
                batalkan(simpan, c, "uji_inferensi_gagal");
            }
            // buat uji I4: firmware yang sengaja dibikin gagal
            if PAKSA_GAGAL_UJI_MANDIRI {
                batalkan(simpan, c, "uji_mandiri_dipaksa_gagal");
            }
            // uji 2 (sensor) cuma di mode live, uji 3 (mqtt) dicek pas nyambung
            let batas_ms = Instant::now().as_millis() + c.timeout_uji_s as u64 * 1000;
            Pasca::UjiMandiri { c, batas_ms }
        }
    }
}

// loop terus, dipanggil dari main
pub async fn run(
    stack: Stack<'static>,
    tls: &Tls<'static>,
    mut live: Option<Live>,
    flash: esp_hal::peripherals::FLASH<'static>,
    boot_id: u32,
) -> ! {
    let tcp_rx = TCP_RX.init([0; 4096]);
    let tcp_tx = TCP_TX.init([0; 2048]);
    let mqtt_rx = MQTT_RX.init([0; MQTT_BUF]);
    let mqtt_tx = MQTT_TX.init([0; MQTT_BUF]);
    let masuk = MASUK.init([0; MQTT_BUF]);
    let ota = OTA.init(KlienOta::new());

    let id = Identitas {
        tenant: crate::pengaturan::TENANT,
        device_id: crate::pengaturan::DEVICE_ID,
        fw_version: FW_VERSION,
        boot_id,
        mode: if MODE == Mode::Replay { "replay" } else { "live" },
    };
    let kode_fw = kode_versi(FW_VERSION).unwrap_or(0);
    let t = Topik::new(&id);

    let mut reset_reason: FixedBuf<32> = FixedBuf::new();
    {
        use core::fmt::Write as _;
        match esp_hal::system::reset_reason() {
            Some(r) => { let _ = write!(reset_reason, "{:?}", r); }
            None => { let _ = reset_reason.write_str("tidak_diketahui"); }
        }
    }

    let mut simpan = Penyimpanan::new(flash);
    let ada_ota = simpan.ada_ota();
    if !ada_ota {
        warn!("[OTA] DIMATIKAN: tabel partisi tanpa slot OTA. Flash pakai partisi.csv.");
    }
    let slot_kode = simpan.slot_boot();
    let slot = nama_kode(slot_kode);
    let mut pasca = if ada_ota { cek_pasca_boot(&mut simpan, slot_kode) } else { Pasca::Normal };
    info!("[MQTT] fw {} (kode {}) | device {} | mode {} | boot_id {:08x} | slot {}", FW_VERSION, kode_fw, id.device_id, id.mode, boot_id, slot);

    let ip = loop {
        cek_batas_uji(&mut simpan, &mut pasca);
        if stack.is_link_up() {
            if let Some(c) = stack.config_v4() {
                break c.address;
            }
        }
        Timer::after(Duration::from_millis(500)).await;
    };
    info!("[MQTT] Wi-Fi tersambung, IP: {}", ip);

    let host = config::MQTT_HOST.to_str().unwrap_or("");
    let addrs = loop {
        cek_batas_uji(&mut simpan, &mut pasca);
        match stack.dns_query(host, DnsQueryType::A).await {
            Ok(addrs) if !addrs.is_empty() => break addrs,
            _ => {
                warn!("[MQTT] DNS belum berhasil, coba lagi...");
                Timer::after(Duration::from_millis(1000)).await;
            }
        }
    };
    let endpoint = IpEndpoint::new(addrs[0], config::MQTT_PORT);

    let mut seq = Penghitung::new();
    let mut stat = Statistik { reconnect: 0, publish_gagal: 0, inferensi: 0 };
    let mut replay = Replay::new();
    let mut sesi_pertama = true;

    loop {
        cek_batas_uji(&mut simpan, &mut pasca);
        info!("[MQTT] --- sambung (heap bebas {}) ---", esp_alloc::HEAP.free());
        let mut socket = TcpSocket::new(stack, &mut tcp_rx[..], &mut tcp_tx[..]);
        if let Err(e) = socket.connect(endpoint).await {
            warn!("[MQTT] Gagal TCP connect: {:?}", e);
            Timer::after(Duration::from_secs(5)).await;
            continue;
        }

        // TLS 1.2. AuthMode::None -> sertifikat broker ga dicek (kekurangan, udah ditulis di laporan)
        let mut tls_cfg = ClientSessionConfig::new();
        tls_cfg.server_name = Some(config::MQTT_HOST);
        tls_cfg.auth_mode = AuthMode::None;
        tls_cfg.min_version = TlsVersion::Tls1_2;
        tls_cfg.max_version = Some(TlsVersion::Tls1_2);
        let session_cfg = SessionConfig::Client(tls_cfg);
        let mut session = match Session::new(tls.reference(), &mut socket, &session_cfg) {
            Ok(s) => s,
            Err(e) => {
                warn!("[MQTT] Gagal membuat sesi TLS: {:?}", e);
                Timer::after(Duration::from_secs(5)).await;
                continue;
            }
        };

        // pesan wasiat (will), dititip ke broker pas connect
        let mut wasiat: FixedBuf<512> = FixedBuf::new();
        let _ = muatan::state(&mut wasiat, &id, seq.berikut(), Instant::now().as_millis(), "offline", "will", slot);

        let mqtt_config = {
            let mut c = ClientConfig::new(MqttVersion::MQTTv5, CountingRng(20000));
            c.add_client_id(config::MQTT_CLIENT_ID);
            c.add_username(config::MQTT_USER);
            c.add_password(config::MQTT_PASS);
            c.add_will(t.online.as_str(), wasiat.as_bytes(), true);
            c.max_packet_size = MQTT_BUF as u32;
            c
        };
        let mut raw: Raw<'_, _> = RawMqttClient::new(
            Io06(&mut session), &mut mqtt_tx[..], MQTT_BUF, &mut mqtt_rx[..], MQTT_BUF, mqtt_config,
        );
        let mut tunggu = Tertunda([None; 8]);

        if !sambung(&mut raw).await {
            Timer::after(Duration::from_secs(5)).await;
            continue;
        }
        info!("[MQTT] TLS + MQTT tersambung.");

        // kabarin online (retained, QoS 1)
        let mut m: FixedBuf<512> = FixedBuf::new();
        let alasan = if sesi_pertama { "boot" } else { "reconnect" };
        let _ = muatan::state(&mut m, &id, seq.berikut(), Instant::now().as_millis(), "online", alasan, slot);
        if !kirim(&mut raw, &mut tunggu, t.online.as_str(), m.as_bytes(), QualityOfService::QoS1, true).await {
            stat.publish_gagal += 1;
            Timer::after(Duration::from_secs(5)).await;
            continue;
        }
        sesi_pertama = false;

        if ada_ota && !langganan(&mut raw, t.offer.as_str(), t.chunk.as_str()).await {
            Timer::after(Duration::from_secs(5)).await;
            continue;
        }

        // habis OTA: lapor hasil uji mandiri / rollback
        match core::mem::replace(&mut pasca, Pasca::Normal) {
            Pasca::Normal => {}
            Pasca::UjiMandiri { c, batas_ms } => {
                // uji 3 lulus: mqtt nyambung + bisa publish
                let n = c.jumlah_potongan as u32;
                let ok = lapor_status(&mut raw, &mut tunggu, &id, &mut seq, &t, c.campaign_id.as_str(), OtaState::SelfTest,
                    Some(OtaState::Rebooting), None, n, n, c.fw_baru.as_str()).await;
                if !ok {
                    pasca = Pasca::UjiMandiri { c, batas_ms };
                    continue;
                }
                simpan.tandai(true);
                let _ = simpan.hapus_catatan();
                info!("[OTA] Uji mandiri lulus. Firmware {} dikonfirmasi.", FW_VERSION);
                let _ = lapor_status(&mut raw, &mut tunggu, &id, &mut seq, &t, c.campaign_id.as_str(), OtaState::Confirmed,
                    Some(OtaState::SelfTest), None, n, n, c.fw_baru.as_str()).await;
            }
            Pasca::LaporBatal { c } => {
                warn!("[OTA] Lapor ROLLED_BACK ({}), firmware {} tetap dipakai.", c.alasan.as_str(), FW_VERSION);
                let n = c.jumlah_potongan as u32;
                let ok = lapor_status(&mut raw, &mut tunggu, &id, &mut seq, &t, c.campaign_id.as_str(), OtaState::RolledBack,
                    Some(OtaState::SelfTest), Some(c.alasan.as_str()), n, n, c.fw_baru.as_str()).await;
                if ok {
                    let _ = simpan.hapus_catatan();
                } else {
                    pasca = Pasca::LaporBatal { c };
                    continue;
                }
            }
        }

        let sekarang = Instant::now().as_millis();
        let mut next_ping = sekarang + PING_PERIOD_MS;
        let mut next_data = sekarang;
        let mut next_health = sekarang + 2_000;

        'conn: loop {
            let now = Instant::now().as_millis();
            if tunggu.kedaluwarsa(now) {
                warn!("[MQTT] PUBACK ga dateng, sambung ulang...");
                break 'conn;
            }

            if ota.sibuk() {
                // selama download telemetri distop. kalau kelamaan -> FAILED
                if let Some(alasan) = ota.tick(now) {
                    warn!("[OTA] Gagal: {}", alasan);
                    if !lapor_gagal(&mut raw, &mut tunggu, &id, &mut seq, &t, ota, OtaState::Downloading, alasan).await {
                        break 'conn;
                    }
                }
            } else {
                if now >= next_data {
                    next_data = now + if MODE == Mode::Replay { PERIODE_INFERENSI_MS } else { PERIODE_RAW_MS };
                    if !publish_data(&mut raw, &mut tunggu, &id, &mut seq, &mut stat, &mut replay, &mut live, &t).await {
                        break 'conn;
                    }
                }
                if now >= next_health {
                    next_health = now + PERIODE_HEALTH_MS;
                    let h = Kesehatan {
                        heap_bebas_byte: esp_alloc::HEAP.free() as u32,
                        rssi_dbm: None,
                        reconnect_count: stat.reconnect,
                        publish_gagal_count: stat.publish_gagal,
                        inferensi_count: stat.inferensi,
                        reset_reason: reset_reason.as_str(),
                        slot_aktif: slot,
                    };
                    let mut b: FixedBuf<512> = FixedBuf::new();
                    if muatan::health(&mut b, &id, seq.berikut(), Instant::now().as_millis(), &h).is_ok()
                        && !kirim(&mut raw, &mut tunggu, t.health.as_str(), b.as_bytes(), QualityOfService::QoS1, false).await
                    {
                        stat.publish_gagal += 1;
                        break 'conn;
                    }
                }
            }
            // ping tetap jalan, termasuk pas OTA
            if now >= next_ping {
                next_ping = now + PING_PERIOD_MS;
                if let Err(e) = raw.send_ping().await {
                    warn!("[MQTT] Ping gagal: {:?}", e);
                    break 'conn;
                }
            }

            let wait = if ota.sibuk() {
                Duration::from_millis(5_000)
            } else {
                let now = Instant::now().as_millis();
                let tenggat = next_data.min(next_health).min(next_ping);
                Duration::from_millis(tenggat.saturating_sub(now).max(1))
            };

            let (topik, n) = match tunggu_paket(&mut raw, &mut tunggu, wait, masuk).await {
                Ok(Some(x)) => x,
                Ok(None) => continue 'conn,
                Err(()) => break 'conn,
            };
            let isi = &masuk[..n];

            if topik.as_str() == t.offer.as_str() {
                if !tangani_offer(&mut raw, &mut tunggu, &id, &mut seq, &t, ota, &mut simpan, isi, kode_fw).await {
                    break 'conn;
                }
            } else if topik.as_str() == t.chunk.as_str() {
                match tangani_chunk(&mut raw, &mut tunggu, &id, &mut seq, &t, ota, &mut simpan, isi).await {
                    Langkah::Lanjut => {}
                    Langkah::Putus => break 'conn,
                    Langkah::Reboot => {
                        // mau restart, kabarin offline dulu + tunggu PUBACK-nya
                        let mut b: FixedBuf<512> = FixedBuf::new();
                        let _ = muatan::state(&mut b, &id, seq.berikut(), Instant::now().as_millis(), "offline", "shutdown", slot);
                        let _ = kirim(&mut raw, &mut tunggu, t.online.as_str(), b.as_bytes(), QualityOfService::QoS1, true).await;
                        let batas = Instant::now().as_millis() + 3_000;
                        while !tunggu.kosong() && Instant::now().as_millis() < batas {
                            if tunggu_paket(&mut raw, &mut tunggu, Duration::from_millis(500), masuk).await.is_err() {
                                break;
                            }
                        }
                        let _ = raw.disconnect().await;
                        info!("[OTA] Reboot ke firmware baru...");
                        Timer::after(Duration::from_millis(500)).await;
                        esp_hal::system::software_reset();
                    }
                }
            }
        }

        stat.reconnect += 1;
        Timer::after(Duration::from_secs(5)).await;
    }
}

// CONNECT + tunggu CONNACK
async fn sambung<T: Read06 + Write06>(raw: &mut Raw<'_, T>) -> bool {
    if let Err(e) = raw.connect_to_broker().await {
        warn!("[MQTT] Gagal kirim CONNECT: {:?}", e);
        return false;
    }
    match with_timeout(Duration::from_secs(20), raw.poll::<1>()).await {
        Ok(Ok(Event::Connack)) => true,
        Ok(Ok(_)) => {
            warn!("[MQTT] Balasan CONNECT aneh.");
            false
        }
        Ok(Err(e)) => {
            warn!("[MQTT] CONNECT ditolak: {:?}", e);
            false
        }
        Err(_) => {
            warn!("[MQTT] Connect timeout (20 detik).");
            false
        }
    }
}

async fn langganan<T: Read06 + Write06>(raw: &mut Raw<'_, T>, offer: &str, chunk: &str) -> bool {
    let mut daftar: heapless::Vec<&str, 2> = heapless::Vec::new();
    let _ = daftar.push(offer);
    let _ = daftar.push(chunk);
    if let Err(e) = raw.subscribe_to_topics(&daftar).await {
        warn!("[MQTT] Gagal subscribe OTA: {:?}", e);
        return false;
    }
    match with_timeout(Duration::from_secs(10), raw.poll::<2>()).await {
        Ok(Ok(Event::Suback(_))) => true,
        other => {
            warn!("[MQTT] SUBACK ga dateng / ditolak: {:?}", other.map(|r| r.map(|_| ())));
            false
        }
    }
}

// publish tanpa nunggu PUBACK. PUBACK-nya diurus tunggu_paket
async fn kirim<T: Read06 + Write06>(
    raw: &mut Raw<'_, T>,
    tunggu: &mut Tertunda,
    topik: &str,
    isi: &[u8],
    qos: QualityOfService,
    retain: bool,
) -> bool {
    match raw.send_message(topik, isi, qos, retain).await {
        Ok(id) => {
            if qos == QualityOfService::QoS1 {
                tunggu.catat(id, Instant::now().as_millis());
            }
            true
        }
        Err(e) => {
            warn!("[MQTT] Publikasi ke {} gagal: {:?}", topik, e);
            false
        }
    }
}

// tunggu 1 paket. Ok(Some) = pesan masuk (topik + panjang isi di `masuk`), Ok(None) = timeout /
// paket kontrol (PUBACK, PINGRESP), Err = koneksi bermasalah
async fn tunggu_paket<T: Read06 + Write06>(
    raw: &mut Raw<'_, T>,
    tunggu: &mut Tertunda,
    durasi: Duration,
    masuk: &mut [u8; MQTT_BUF],
) -> Result<Option<(FixedBuf<96>, usize)>, ()> {
    match with_timeout(durasi, raw.poll::<2>()).await {
        Err(_) => Ok(None),
        Ok(Ok(Event::Message(topik, isi))) => {
            if isi.len() > masuk.len() {
                warn!("[MQTT] Pesan kebesaran ({} byte), dibuang.", isi.len());
                return Ok(None);
            }
            masuk[..isi.len()].copy_from_slice(isi);
            Ok(Some((FixedBuf::dari(topik), isi.len())))
        }
        Ok(Ok(Event::Puback(id))) => {
            tunggu.lepas(id);
            Ok(None)
        }
        // HiveMQ balas 0x10 kalau belum ada yang subscribe. pesannya tetap diterima broker
        Ok(Err(ReasonCode::NoMatchingSubscribers)) => {
            tunggu.lepas_tertua();
            Ok(None)
        }
        Ok(Ok(Event::Disconnect(r))) => {
            warn!("[MQTT] Diputus broker: {:?}", r);
            Err(())
        }
        Ok(Ok(_)) => Ok(None),
        Ok(Err(e)) => {
            warn!("[MQTT] Gagal menerima: {:?}, sambung ulang...", e);
            Err(())
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn lapor_status<T: Read06 + Write06>(
    raw: &mut Raw<'_, T>,
    tunggu: &mut Tertunda,
    id: &Identitas<'_>,
    seq: &mut Penghitung,
    t: &Topik,
    campaign_id: &str,
    state: OtaState,
    sebelum: Option<OtaState>,
    alasan: Option<&str>,
    diterima: u32,
    total: u32,
    fw_sasaran: &str,
) -> bool {
    info!("[OTA] {} -> {}{}{}", sebelum.map_or("-", |s| s.as_str()), state.as_str(),
        if alasan.is_some() { " : " } else { "" }, alasan.unwrap_or(""));
    let mut b: FixedBuf<768> = FixedBuf::new();
    muatan::ota_status(&mut b, id, seq.berikut(), Instant::now().as_millis(), campaign_id, state.as_str(),
        sebelum.map(|s| s.as_str()), alasan, diterima, total, fw_sasaran).is_ok()
        && kirim(raw, tunggu, t.status.as_str(), b.as_bytes(), QualityOfService::QoS1, false).await
}

#[allow(clippy::too_many_arguments)]
async fn lapor_gagal<T: Read06 + Write06>(
    raw: &mut Raw<'_, T>,
    tunggu: &mut Tertunda,
    id: &Identitas<'_>,
    seq: &mut Penghitung,
    t: &Topik,
    ota: &KlienOta,
    sebelum: OtaState,
    alasan: &str,
) -> bool {
    let (c, fw) = ota.manifes.as_ref().map_or(("tidak_diketahui", ""), |m| (m.campaign_id.as_str(), m.fw_version.as_str()));
    lapor_status(raw, tunggu, id, seq, t, c, OtaState::Failed, Some(sebelum), Some(alasan), ota.diterima, ota.total(), fw).await
}

#[allow(clippy::too_many_arguments)]
async fn tangani_offer<T: Read06 + Write06>(
    raw: &mut Raw<'_, T>,
    tunggu: &mut Tertunda,
    id: &Identitas<'_>,
    seq: &mut Penghitung,
    t: &Topik,
    ota: &mut KlienOta,
    simpan: &mut Penyimpanan,
    isi: &[u8],
    kode_fw: u32,
) -> bool {
    match ota.on_offer(isi, id.device_id, kode_fw, simpan, Instant::now().as_millis()) {
        Tawaran::Abaikan => true,
        Tawaran::Ditolak { campaign_id, fw_sasaran, alasan } => {
            lapor_status(raw, tunggu, id, seq, t, campaign_id.as_str(), OtaState::Offered, Some(OtaState::Idle), None, 0, 0, fw_sasaran.as_str()).await
                && lapor_status(raw, tunggu, id, seq, t, campaign_id.as_str(), OtaState::Failed, Some(OtaState::Offered), Some(alasan), 0, 0, fw_sasaran.as_str()).await
        }
        Tawaran::Diterima => {
            let Some(m) = ota.manifes.clone() else { return true };
            info!("[OTA] Tawaran {} -> v{} ({} byte, {} potongan, slot {}).", m.campaign_id.as_str(), m.fw_version.as_str(),
                m.ukuran, m.jumlah_potongan, nama_kode(simpan.slot_berikut()));
            lapor_status(raw, tunggu, id, seq, t, m.campaign_id.as_str(), OtaState::Offered, Some(OtaState::Idle), None, 0, m.jumlah_potongan, m.fw_version.as_str()).await
                && lapor_status(raw, tunggu, id, seq, t, m.campaign_id.as_str(), OtaState::Downloading, Some(OtaState::Offered), None, 0, m.jumlah_potongan, m.fw_version.as_str()).await
        }
    }
}

enum Langkah {
    Lanjut,
    Putus,
    Reboot,
}

#[allow(clippy::too_many_arguments)]
async fn tangani_chunk<T: Read06 + Write06>(
    raw: &mut Raw<'_, T>,
    tunggu: &mut Tertunda,
    id: &Identitas<'_>,
    seq: &mut Penghitung,
    t: &Topik,
    ota: &mut KlienOta,
    simpan: &mut Penyimpanan,
    isi: &[u8],
) -> Langkah {
    let HasilPotongan::Ack { seq: no, diterima, hash_cocok, gagal, lengkap, lapor } = ota.on_chunk(isi, simpan, Instant::now().as_millis()) else {
        return Langkah::Lanjut;
    };
    let Some(m) = ota.manifes.clone() else { return Langkah::Lanjut };
    let (c, fw, total) = (m.campaign_id.as_str(), m.fw_version.as_str(), m.jumlah_potongan);

    let mut b: FixedBuf<256> = FixedBuf::new();
    if muatan::ota_ack(&mut b, id, c, no, diterima, hash_cocok).is_err()
        || !kirim(raw, tunggu, t.ack.as_str(), b.as_bytes(), QualityOfService::QoS1, false).await
    {
        return Langkah::Putus;
    }
    if let Some(alasan) = gagal {
        warn!("[OTA] Potongan {} gagal: {}", no, alasan);
        return if lapor_gagal(raw, tunggu, id, seq, t, ota, OtaState::Downloading, alasan).await { Langkah::Lanjut } else { Langkah::Putus };
    }
    if lapor && !lengkap
        && !lapor_status(raw, tunggu, id, seq, t, c, OtaState::Downloading, Some(OtaState::Downloading), None, ota.diterima, total, fw).await
    {
        return Langkah::Putus;
    }
    if !lengkap {
        return Langkah::Lanjut;
    }

    // semua potongan masuk -> cek sha256 total dari isi flash
    if !lapor_status(raw, tunggu, id, seq, t, c, OtaState::Verifying, Some(OtaState::Downloading), None, total, total, fw).await {
        return Langkah::Putus;
    }
    if let Err(alasan) = ota.verifikasi(simpan) {
        warn!("[OTA] Verifikasi gagal: {}. Firmware lama tetap dipakai.", alasan);
        return if lapor_gagal(raw, tunggu, id, seq, t, ota, OtaState::Verifying, alasan).await { Langkah::Lanjut } else { Langkah::Putus };
    }
    if !lapor_status(raw, tunggu, id, seq, t, c, OtaState::ReadyToBoot, Some(OtaState::Verifying), None, total, total, fw).await {
        return Langkah::Putus;
    }

    // simpan catatan dulu, baru pindah slot. kalau salah satu gagal, tetap di firmware ini
    let (Some(lama), Some(baru)) = (simpan.slot_boot(), simpan.slot_berikut()) else {
        let _ = lapor_gagal(raw, tunggu, id, seq, t, ota, OtaState::ReadyToBoot, "slot_tidak_diketahui").await;
        return Langkah::Lanjut;
    };
    let catatan = Catatan {
        tahap: Tahap::UjiMandiri,
        slot_lama: lama,
        slot_baru: baru,
        percobaan: 0,
        timeout_uji_s: m.timeout_uji_s.min(u16::MAX as u32) as u16,
        jumlah_potongan: total.min(u16::MAX as u32) as u16,
        campaign_id: m.campaign_id.clone(),
        fw_lama: FixedBuf::dari(FW_VERSION),
        fw_baru: m.fw_version.clone(),
        alasan: FixedBuf::new(),
    };
    if !simpan.tulis_catatan(&catatan) || !simpan.aktifkan_berikut() {
        let _ = simpan.hapus_catatan();
        let _ = simpan.pilih_slot(lama);
        let _ = lapor_gagal(raw, tunggu, id, seq, t, ota, OtaState::ReadyToBoot, "aktivasi_gagal").await;
        return Langkah::Lanjut;
    }
    ota.state = OtaState::Rebooting;
    let _ = lapor_status(raw, tunggu, id, seq, t, c, OtaState::Rebooting, Some(OtaState::ReadyToBoot), None, total, total, fw).await;
    Langkah::Reboot
}

// kirim 1 data (inference / raw). balikin false kalau koneksi bermasalah
#[allow(clippy::too_many_arguments)]
async fn publish_data<T: Read06 + Write06>(
    raw: &mut Raw<'_, T>,
    tunggu: &mut Tertunda,
    id: &Identitas<'_>,
    seq: &mut Penghitung,
    stat: &mut Statistik,
    replay: &mut Replay,
    live: &mut Option<Live>,
    t: &Topik,
) -> bool {
    let mut b: FixedBuf<1024> = FixedBuf::new();
    match MODE {
        Mode::Replay => {
            let c = replay.berikut();
            let t0 = Instant::now();
            let k = inferensi(c.x);
            let lat_us = (Instant::now() - t0).as_micros() as u32;
            stat.inferensi += 1;
            if muatan::inference(&mut b, id, seq.berikut(), Instant::now().as_millis(), &k, lat_us,
                                 Some(c.sumber), Some(c.label_acuan), Some(c.uji)).is_err() {
                warn!("[Data] Buffer JSON terlalu kecil, dilewati.");
                return true;
            }
            if !kirim(raw, tunggu, t.inf.as_str(), b.as_bytes(), QualityOfService::QoS1, false).await {
                stat.publish_gagal += 1;
                return false;
            }
            info!("[Data] {} -> {} ({} us)", c.sumber, crate::model::LABEL[k.label_idx as usize], lat_us);
        }
        Mode::Live => {
            let Some(l) = live.as_mut() else { return true };
            match l.baca() {
                Ok((n, v)) => {
                    if muatan::raw(&mut b, id, seq.berikut(), Instant::now().as_millis(), "a0", n, v).is_ok()
                        && !kirim(raw, tunggu, t.raw.as_str(), b.as_bytes(), QualityOfService::QoS0, false).await
                    {
                        stat.publish_gagal += 1;
                        return false;
                    }
                }
                Err(alasan) => warn!("[Data] ADS1115 gagal: {}", alasan),
            }
        }
    }
    true
}

// adapter embedded-io-async 0.7 (TLS) -> 0.6 (rust-mqtt 0.3), copas dari ETS

#[derive(Debug)]
struct IoError;

impl Error06 for IoError {
    fn kind(&self) -> ErrorKind06 {
        ErrorKind06::Other
    }
}

struct Io06<'a, T>(&'a mut T);

impl<T> ErrorType06 for Io06<'_, T> {
    type Error = IoError;
}

impl<T: embedded_io_async::Read> Read06 for Io06<'_, T> {
    async fn read(&mut self, buf: &mut [u8]) -> Result<usize, IoError> {
        embedded_io_async::Read::read(&mut *self.0, buf).await.map_err(|_| IoError)
    }
}

impl<T: embedded_io_async::Write> Write06 for Io06<'_, T> {
    async fn write(&mut self, buf: &[u8]) -> Result<usize, IoError> {
        embedded_io_async::Write::write(&mut *self.0, buf).await.map_err(|_| IoError)
    }

    async fn flush(&mut self) -> Result<(), IoError> {
        embedded_io_async::Write::flush(&mut *self.0).await.map_err(|_| IoError)
    }
}
