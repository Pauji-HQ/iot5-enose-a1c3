// main firmware ESP32-S3 5A kel 1 (dari main.rs ETS)
// di sini cuma nyalain hardware, logikanya di src/*.rs
//
// pas nyala:
//   1. kalau UJI_SAAT_BOOT = true: tes vektor acuan + ukur waktu dulu (wifi belum nyala)
//   2. wifi + TLS + MQTT, terus kirim data (telemetri.rs)

#![no_std]
#![no_main]
#![allow(linker_messages)]

extern crate alloc;

use alloc::string::ToString;

use embassy_executor::Spawner;
use embassy_net::{Config as NetConfig, Runner, StackResources};
use embassy_time::{Duration, Timer};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::i2c::master::{Config as I2cConfig, I2c};
use esp_hal::rng::{Rng, Trng, TrngSource};
use esp_hal::timer::timg::TimerGroup;
use esp_println::println;
use esp_radio::wifi::sta::StationConfig;
use esp_radio::wifi::{Config as WifiConfig, Interface, WifiController};
use log::info;
use mbedtls_rs::Tls;
use static_cell::StaticCell;

use iot5a_p1_firmware::akuisisi::Live;
use iot5a_p1_firmware::pengaturan::{MODE, Mode, PENGULANGAN_WAKTU, UJI_SAAT_BOOT};
use iot5a_p1_firmware::telemetri::{self, FW_VERSION};
use iot5a_p1_firmware::{config, inferensi, model, vektor_acuan};

esp_bootloader_esp_idf::esp_app_desc!();

static STACK_RESOURCES: StaticCell<StackResources<4>> = StaticCell::new();
static TRNG_CELL: StaticCell<Trng> = StaticCell::new();

#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    esp_println::logger::init_logger_from_env();

    let cfg = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(cfg);

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 73744);
    esp_alloc::heap_allocator!(size: 96 * 1024);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    let sw_interrupt =
        esp_hal::interrupt::software::SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
    esp_rtos::start(timg0.timer0, sw_interrupt.software_interrupt0);

    info!("=== IoT5 5A Kel.1 P1 | fw {} | model {} | mode {:?} ===", FW_VERSION, model::MODEL_ID, MODE);

    if UJI_SAAT_BOOT {
        uji_acuan_dan_waktu();
    }

    // TRNG buat TLS + boot_id
    let _trng_source = TrngSource::new(peripherals.RNG, peripherals.ADC1);
    let trng: &'static mut Trng = TRNG_CELL.init(Trng::try_new().expect("TRNG tidak siap"));
    let tls = Tls::new(trng).expect("Gagal membuat instance Tls");

    let rng = Rng::new();
    let boot_id = rng.random();

    // wifi
    let (wifi_controller, interfaces) = esp_radio::wifi::new(peripherals.WIFI, Default::default())
        .expect("Gagal inisialisasi Wi-Fi");
    let net_seed = (rng.random() as u64) << 32 | rng.random() as u64;
    let (stack, runner) = embassy_net::new(
        interfaces.station,
        NetConfig::dhcpv4(Default::default()),
        STACK_RESOURCES.init(StackResources::new()),
        net_seed,
    );

    // I2C ke ADS1115 (cuma kepake di mode live)
    // SDA GPIO8, SCL GPIO9 (sama kayak ETS), ganti kalau wiring beda
    let live = if MODE == Mode::Live {
        let i2c = I2c::new(peripherals.I2C0, I2cConfig::default())
            .expect("Gagal membuat I2C")
            .with_sda(peripherals.GPIO8)
            .with_scl(peripherals.GPIO9);
        Some(Live::new(i2c))
    } else {
        None
    };

    spawner.spawn(net_task(runner).expect("Gagal spawn net_task"));
    spawner.spawn(wifi_connection_task(wifi_controller).expect("Gagal spawn wifi_connection_task"));

    telemetri::run(stack, &tls, live, peripherals.FLASH, boot_id).await
}

// tes kesamaan + ukur waktu, jalan sebelum wifi. hasilnya baris CSV di serial:
//   id,label_python_idx,label_rust_idx,selisih_skor_maks   -> diolah tools/bandingkan_acuan.py
//   waktu_us,<ulangan>,<us>                                  -> diolah tools/ambil_waktu.py
fn uji_acuan_dan_waktu() {
    println!("# UJI_ACUAN mulai | model {} | sha256_bobot {}", model::MODEL_ID, model::MODEL_SHA256);
    println!("id,label_python_idx,label_rust_idx,selisih_skor_maks");
    let r = inferensi::jalankan_uji_acuan(|i, lp, lr, s| println!("{},{},{},{:.9e}", i, lp, lr, s));
    let lulus = r.selisih_maks <= vektor_acuan::AMBANG_SELISIH_SKOR && r.beda_label <= vektor_acuan::AMBANG_BEDA_LABEL;
    println!(
        "# UJI_ACUAN selesai | {} vektor | selisih maks {:e} | rerata {:e} | beda label {} | {}",
        r.jumlah, r.selisih_maks, r.selisih_rerata, r.beda_label, if lulus { "LULUS" } else { "GAGAL" }
    );

    // ulangan ke-0 dianggap cache dingin, sisanya cache panas
    // CPU pakai CpuClock::max() = 240 MHz di ESP32-S3
    println!("# WAKTU mulai | {} ulangan | cpu {:?}", PENGULANGAN_WAKTU, CpuClock::max());
    for u in 0..PENGULANGAN_WAKTU {
        let x = &vektor_acuan::VEKTOR_UJI[u % vektor_acuan::JUMLAH_VEKTOR];
        let t0 = esp_hal::time::Instant::now();
        let k = inferensi::inferensi(core::hint::black_box(x));
        let us = t0.elapsed().as_micros();
        core::hint::black_box(k);
        println!("waktu_us,{},{}", u, us);
    }
    println!("# WAKTU selesai");
}

#[embassy_executor::task]
async fn net_task(mut runner: Runner<'static, Interface<'static>>) -> ! {
    runner.run().await
}

#[embassy_executor::task]
async fn wifi_connection_task(mut controller: WifiController<'static>) {
    info!("Menyambung Wi-Fi ke SSID: {}", config::WIFI_SSID);
    let station_config = StationConfig::default()
        .with_ssid(config::WIFI_SSID)
        .with_password(config::WIFI_PASS.to_string());
    controller
        .set_config(&WifiConfig::Station(station_config))
        .expect("Gagal set konfigurasi Wi-Fi");

    loop {
        if controller.is_connected() {
            let _ = controller.wait_for_disconnect_async().await;
            info!("Wi-Fi terputus, menyambung ulang...");
            Timer::after(Duration::from_millis(2000)).await;
        }
        match controller.connect_async().await {
            Ok(_) => info!("Wi-Fi tersambung"),
            Err(e) => {
                info!("Wi-Fi gagal: {:?}", e);
                Timer::after(Duration::from_millis(5000)).await;
            }
        }
    }
}
