# IoT5 5A Kelompok 1 — D1 Flow Modulation, tugas P1

Klasifikasi gas 12 kelas (aseton, etanol, campuran, air) dari dataset UCI *Gas Sensor Array Under
Flow Modulation*, model LDA-shrinkage int8 di ESP32-S3 (Rust no_std), kirim hasil lewat MQTT ke
platform 5C Kelompok 3. Selama platform 5C masih dibuat, papan dites pakai platform uji sementara
buatan sendiri (`platform5c`, terpisah dari arsip ini).

Rantai: zip UCI → kartu data → manifes uji beku → validasi silang bersarang → model terpasang →
kuantisasi int8 → `firmware/src/model.rs` → uji kesetaraan Python vs papan → telemetri MQTT → OTA.

## 1. Kelompok dan pembagian kerja

Kelas 5A, Kelompok 1, pasangan 5C Kelompok 3 (tenant `a1-c3`, perangkat `g01-b01`).

| Anggota | NRP | Kerjaan |
|---|---|---|
| Revi Azizu Rohman | 2042241029 | firmware Rust ESP32-S3, flash + tes di papan (vektor acuan, waktu inferensi), MQTT ke HiveMQ, platform uji sementara + uji putus mendadak dan OTA, kontrak MQTT/OTA |
| Ahmadin Fatkhurahman | 2042241015 | penyiapan data + kartu data D1, training dan validasi model di Python, penyusunan dan pemeriksaan laporan |

Kode dan draf laporan dibantu asisten AI (Claude, Anthropic), sesuai Bagian 2.3 panduan.

## 2. Perintah

Laporan (satu perintah, dari folder utama):

```bash
python tools/buat_laporan.py      # buat_nilai.py -> gnuplot dok/gnuplot/*.gp -> latexmk dok/laporan.tex
```

Hasilnya `dok/laporan.pdf`. Semua angka di laporan diambil dari `dok/nilai.tex` dan `dok/tabel_*.tex`
yang dibikin otomatis dari file di `hasil/`, ga ada yang diketik tangan.

Cek bukti matriks pengujian:

```bash
python tools/periksa_m8.py --arsip <zip UCI asli>    # -> hasil/periksa_m8.txt + .json
```

### Persiapan Python

```bash
python -m venv .venv && source .venv/bin/activate     # Windows: .venv\Scripts\activate
pip install -r requirements.txt
```

Zip D1 diunduh langsung dari laman UCI:
https://archive.ics.uci.edu/dataset/308/gas+sensor+array+under+flow+modulation
(diunduh 9 Des 2026, tercatat di `src/konfigurasi.yaml`). Isi zip diekstrak ke `data/mentah/`
(`features.csv`, `rawdata.csv.gz`); folder ini ga ikut di arsip karena besar, hash-nya ada di
`data/checksums.sha256`.

### Urutan pipeline

| No | Perintah | Keluaran utama |
|---|---|---|
| 1 | `python src/muat.py --arsip <arsip.zip>` | `data/checksums.sha256`, `data/kartu_data_D1.md` |
| 2 | `python src/buat_manifes.py` | `hasil/manifes_uji.json` + `.sha256` |
| 3 | `git commit` manifes dulu (**wajib sebelum langkah 4**) | commit `93bcd66` |
| 4 | `python src/latih.py` | `hasil/metrik_P1.json`, `hasil/skor_per_lipatan.csv`, matriks kerancuan, `hasil/model_P1.joblib` |
| 5 | `python tools/ekspor_bobot.py` | `firmware/src/model.rs`, `firmware/src/vektor_acuan.rs`, `firmware/src/replay_d1.rs`, `hasil/bobot_P1.bin`, `hasil/vektor_acuan.csv`, `hasil/dampak_kuantisasi.json` |
| 6 | `cargo run --release --manifest-path tools/uji_host/Cargo.toml > hasil/uji_acuan_host.csv` | uji Rust vs Python di laptop |
| 7 | `python tools/bandingkan_acuan.py hasil/uji_acuan_host.csv` | `hasil/ringkasan_uji_acuan_host.json` |

### Firmware (dari `firmware/`, Windows)

```
copy src\config.example.rs src\config.rs     # isi Wi-Fi + akun hardware_side, JANGAN di-commit
cargo run --release                           # build + flash + serial monitor (espflash)
```

Waktu nyala (`UJI_SAAT_BOOT = true`) papan nge-print uji 100 vektor acuan dan 1000 kali ukur waktu
inferensi sebelum Wi-Fi nyala. Log-nya disimpan lalu:

```
python tools\bandingkan_acuan.py hasil\log_serial_papan.txt   # -> hasil\ringkasan_log_serial_papan.json
python tools\ambil_waktu.py hasil\log_serial_papan.txt        # -> hasil\waktu_inferensi.csv + ringkasan
```

Habis itu papan kirim `telemetry/inference` tiap 1 detik, `telemetry/health` tiap 30 detik, dan
`state/online` (retained + will) ke `iot5/a1-c3/g01-b01/...`.

Update tanpa kabel (OTA) ikut `kontrak/kontrak_ota_v1.0.md` (protokol Lampiran B, file dari 5C).
Firmware yang ngerti protokol ini harus di-flash pakai kabel dulu sekali. Habis itu:

1. naikin `version` di `firmware/Cargo.toml` (mis. 1.0.1), terus `cargo build --release`
   -> `firmware/firmware.bin`
2. kirim lewat server OTA platform 5C (`fw_version_code` = (X-1)*10000 + Y*100 + Z, jadi 1.0.1 -> 1),
   atau kalau 5C lagi ga nyala, pakai pengirim sendiri yang protokolnya sama:

```
set MQTT_USER=software_side
set MQTT_PASS=...
py tools\kirim_ota.py firmware\firmware.bin --versi 1.0.1
```

Papan: OFFERED -> DOWNLOADING (ack tiap potongan) -> VERIFYING (sha256 dihitung ulang dari isi flash)
-> READY_TO_BOOT -> REBOOTING -> SELF_TEST (inferensi 100 vektor acuan + MQTT nyambung) -> CONFIRMED.
Kalau uji mandiri gagal / lewat `timeout_self_test_s` / boot 3x ga lulus, papan balik ke slot lama dan
lapor ROLLED_BACK. Buat uji I4 (T-OTA-04): build versi lebih tinggi dengan
`PAKSA_GAGAL_UJI_MANDIRI = true` di `pengaturan.rs`, kirim lewat OTA, papan harus balik ke slot lama.

Cek tanpa papan:

```
rustc --edition 2024 --test firmware/src/logic.rs -o logic_tests && ./logic_tests      # 16 tes logika OTA
py tools\kirim_ota.py firmware\firmware.bin --versi 1.0.1 --simpan-pesan pesan_ota
cargo run --release --manifest-path tools/uji_host/Cargo.toml -- ota pesan_ota firmware\firmware.bin
set CONTOH_MUATAN=hasil\contoh_muatan
cargo run --release --manifest-path tools/uji_host/Cargo.toml > NUL
py tools\cek_skema_5c.py <IoT 5C>\platform\skema\muatan_v1.0.json hasil\contoh_muatan
```

| File firmware | Asal | Isi |
|---|---|---|
| `src/model.rs`, `src/vektor_acuan.rs`, `src/replay_d1.rs` | dibikin `tools/ekspor_bobot.py` | bobot, vektor acuan, cuplikan replay |
| `src/inferensi.rs` | baru | inferensi linier + softmax, uji vektor acuan |
| `src/muatan.rs` | baru | topik + JSON sesuai kontrak, dites di `tools/uji_host` |
| `src/akuisisi.rs` | baru | sumber replay (flash) dan baca ADS1115 (live) |
| `src/telemetri.rs` | dari `hivemq.rs` ETS, ditulis ulang | Wi-Fi/TLS/MQTT (RawMqttClient, PUBACK ga ditunggu sambil ngeblok), jadwal kirim, state/online + will, OTA + uji mandiri + rollback |
| `src/logic.rs` | baru (dulu ETS) | SHA-256, base64, manifes/potongan OTA, mesin state OTA, catatan OTA; dites `rustc --test` |
| `src/ota.rs` | baru (dulu ETS) | tulis/baca slot OTA, pindah slot, tanda valid/invalid, catatan OTA di partisi nvs |
| `src/ads1115.rs` | ETS | driver ADS1115 |
| `src/pengaturan.rs` | baru | tenant, device_id, mode, laju (bukan rahasia) |
| `src/config.rs` | **lokal, .gitignore** | Wi-Fi + kredensial `hardware_side` |
| `partisi.csv` | ETS | factory + ota_0 + ota_1 |

## 3. Versi alat

| Alat | Versi |
|---|---|
| Python | 3.13 (rinciannya di `hasil/lingkungan.txt`) |
| numpy / pandas / scikit-learn / scipy / joblib / PyYAML | 2.5.3 / 3.0.5 / 1.9.1 / 1.18.1 / 1.6.0 / 6.0.3 |
| Rust (laptop, `tools/uji_host`) | rustc 1.97.0 |
| Rust (firmware) | toolchain `esp` (lihat `firmware/rust-toolchain.toml`), target `xtensa-esp32s3-none-elf` |
| Crate utama firmware | esp-hal 1.1.2, esp-bootloader-esp-idf 0.5.0, esp-radio 0.18.0, esp-rtos 0.3.0, embassy-net 0.9.1, embassy-executor 0.10.0, rust-mqtt 0.3.0, mbedtls-rs 0.3.0. Semua versi terkunci di `firmware/Cargo.lock` |
| ESP-IDF | ga dipakai (firmware no_std di atas esp-hal; bootloader dari esp-bootloader-esp-idf) |
| Broker | HiveMQ Cloud Serverless, MQTT 5.0 over TLS (port 8883) |
| Basis data | SQLite di platform uji sementara (`platform5c`); basis data platform 5C bagian mereka |
| gnuplot | 6.0 patchlevel 0 |
| TeX | TeX Live 2023 (pdfTeX 1.40.25), latexmk 4.83 |

## 4. Sumber tiap tabel dan gambar di laporan

| Di laporan | Sumber data | Skrip |
|---|---|---|
| Tabel metrik validasi silang | `hasil/metrik_P1.json` | `src/latih.py` → `tools/buat_nilai.py` |
| Gambar Macro-F1 per lipatan | `dok/dat/skor_lipatan_batch.dat` ← `hasil/skor_per_lipatan.csv` | `dok/gnuplot/skor_per_lipatan.gp` |
| Gambar matriks kerancuan | `dok/dat/matriks_kerancuan.dat` ← `hasil/matriks_kerancuan_utama.csv` | `dok/gnuplot/matriks_kerancuan.gp` |
| Tabel presisi/recall/F1 per kelas | `dok/tabel_per_kelas.tex` ← `hasil/matriks_kerancuan_utama.csv` | `tools/buat_nilai.py` |
| Tabel dampak kuantisasi | `hasil/dampak_kuantisasi.json`, `hasil/ringkasan_waktu_inferensi.json`, `hasil/ringkasan_log_serial_papan.json` | `tools/ekspor_bobot.py`, `tools/ambil_waktu.py`, `tools/bandingkan_acuan.py` |
| Tabel prediksi batch uji beku | `dok/tabel_uji_beku.tex` ← `hasil/prediksi_uji_beku.csv` | `tools/buat_nilai.py` |
| Angka kesetaraan Python vs papan | `hasil/ringkasan_log_serial_papan.json`, `hasil/ringkasan_uji_acuan_host.json` | `tools/bandingkan_acuan.py` |
| Gambar distribusi waktu inferensi | `dok/dat/waktu_inferensi.dat` ← `hasil/waktu_inferensi.csv` | `dok/gnuplot/waktu_inferensi.gp` |
| Gambar pesan per menit di platform 5C (I2) | `dok/dat/penerimaan_5c_i2.dat` ← `hasil/penghitung_penerimaan_5c_I2.csv` | `dok/gnuplot/penerimaan_5c_i2.gp` |
| Angka OTA (ukuran, CRC32, lama kirim) | `hasil/ota_kirim_v1.0.1.log` | `tools/buat_nilai.py` |
| Tabel jumlah pesan uji I2 | `hasil/log_serial_integrasi.txt` (sisi 5A), `hasil/penghitung_penerimaan_5c_I2.csv` (ekspor 5C), `hasil/penerimaan_5c_I2.json` (per kelas, disalin dari dasbor 5C) | `tools/buat_nilai.py` |
| Tangkapan layar dasbor 5C setelah I3/I4 | `dok/gbr/layar/dasbor_5c_setelah_ota.jpg` | bukti tampilan, bukan grafik data |

Matriks pengujian: `dok/matriks_pengujian_5A.md`. Catatan uji dengan platform sementara: `kontrak/catatan_uji_platform_sementara_2026-12-12.md` (bukan berita acara).

## 5. Butir belum selesai (status: terbuka)

- OTA protokol Lampiran B (kontrak OTA 5C) udah dites di papan bareng server OTA 5C (18 Des 2026):
  I3 1.0.0 → 1.0.1 CONFIRMED, I4 1.0.1 → 1.0.2 (sengaja gagal) → ROLLED_BACK ke 1.0.1. T-OTA-01 dan
  T-OTA-04 LULUS. Hash salah (T-OTA-02), unduhan terputus (T-OTA-03), dan gagal boot (T-OTA-05) baru
  dites di laptop, belum di papan.
- Rollback dikerjain firmware sendiri (bootloader espflash ga nyalain auto-rollback). Kalau firmware
  baru langsung crash/hang sebelum uji mandiri, papan perlu di-reset; setelah 3x boot ga lulus baru
  balik otomatis.
- Penyimpangan dari kontrak: pesan wasiat QoS 0 (rust-mqtt 0.3 ga bisa atur QoS will); papan
  subscribe `ota/offer` + `ota/chunk` pakai QoS 0; uji mandiri bagian ADC cuma jalan di mode live.
- Mode live (sensor fisik + ADS1115) belum dijalankan; `hasil/live_rekaman.csv` dan
  `dok/catatan_kalibrasi.md` belum ada.
- `hasil/replay_hasil.csv` belum ada. Log serial uji I2 (`hasil/log_serial_integrasi.txt`) cuma nyatet
  pesan inference, jumlah semua jenis pesan cuma ada dari sisi 5C.
- Uji integrasi bareng platform 5C: I1 sampai I5 LULUS (18 Des 2026, berita acara di `kontrak/`,
  sudah ditandatangani 4 orang; I5 dicek ulang dari `.dat` 5C). I6 udah dijalanin (LULUS dengan catatan: broker diganti nutup
  platform 5C, 116 inference ilang pas platform ketutup, papan brownout 15x abis dicolok; tanda tangan
  I6 nyusul).
- SNTP belum ada (`ts` selalu null), RSSI belum dibaca.
- Sertifikat TLS broker belum diverifikasi (`AuthMode::None`); firmware OTA dicek SHA-256 tapi belum
  ditandatangani (yang punya akun broker bisa ngirim firmware).
- `dok/skema_pengkondisian.pdf` belum ada (mode live belum dipakai).

## 6. Pernyataan [PERLU VERIFIKASI] di laporan

| Pernyataan | Kenapa belum bisa diverifikasi |
|---|---|
| Anggaran memori dan waktu sesuai kemampuan ESP32-S3 | lembar data ESP32-S3 belum diunduh dan revisinya belum dicatat |
| Ukuran penyangga kerja 1.824 byte | dihitung dari kode, peta memori linker belum dibikin |
| Vektor acuan dari data latih + sintetis boleh dipakai | sisi uji cuma 8 seri; masih nunggu konfirmasi dosen |

Kontrak MQTT dan OTA di `kontrak/` disalin persis dari repo 5C (dibekukan 18 Des 2026, sha256 file
sama di kedua repo).

## 7. Kredensial

Arsip ini ga berisi kredensial, token, maupun kunci privat. Password Wi-Fi dan akun HiveMQ cuma ada di
`firmware/src/config.rs` (lokal, `.gitignore`); `firmware/src/config.example.rs` sengaja kosong.
Riwayat commit sudah discan (`hasil/periksa_m8.txt`, T-SEC-04): ga ada password/token/kunci privat dan
`config.rs` ga pernah ke-commit.

## Catatan metode

- **Masukan**: `features.csv` (432 fitur dari donatur), bukan ekstraksi ulang dari `rawdata.csv.gz`.
  Jadi mode replay di papan menerima vektor fitur, bukan sinyal mentah.
- **Pembagian**: lingkar luar leave-one-batch-out (5 lipatan); lingkar dalam leave-one-batch-out atas
  batch latih buat milih shrinkage. Z-score di dalam Pipeline, jadi dihitung dari data latih tiap lipatan.
- **Garis dasar**: regresi logistik (C = 1, ga di-tuning).
- **Model utama**: LDA + shrinkage kovarians (Ledoit & Wolf 2004), cocok buat sampel sedikit (58) vs
  fitur banyak (432). Dua-duanya model linier (W·x + b lalu softmax), jadi firmware-nya sama.
- **Metrik**: Macro-F1 dan balanced accuracy per lipatan.
- **Kuantisasi**: bobot int8 simetris satu skala; penskalaan, akumulasi, softmax tetap f32.
  Kelas yang ga ada di data latih diberi bias −10⁴.
- **Vektor acuan**: 100 = 8 uji beku + 50 latih + 42 sintetis (kolom `asal` di `hasil/vektor_acuan.csv`).
  Yang sintetis cuma buat ngecek hitungan sama, bukan buat nilai akurasi.
