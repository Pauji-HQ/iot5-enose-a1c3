# Sistem IoT Terintegrasi untuk Inferensi Sensor Gas
**Mata Kuliah:** Teknologi IoT (Semester Ganjil 2026/2027)  
**Departemen:** Teknik Instrumentasi, Fakultas Vokasi, Institut Teknologi Sepuluh Nopember (ITS)  
**Tenant / ID Perangkat:** `a1-c3` / `g01-b01` (ESP32-S3)  
**Dataset:** UCI Gas Sensor Array Under Flow Modulation (D1, 12 Kelas Gas)

---

## 1. Kolaborasi Antarkelas

Repositori ini adalah hasil integrasi penugasan kolaboratif ujung ke ujung antara dua kelas:

* **Kelas 5A — Kelompok 1 (Sisi Tepi / Embedded TinyML):**
  * **Anggota:** Revi Azizu Rohman (NRP 2042241029) dan Ahmadin Fatkhurahman (NRP 2042241015)
  * **Tanggung Jawab:** Penyiapan data D1, pelatihan model LDA-shrinkage di Python, kuantisasi int8, firmware bare-metal Rust `no_std` di ESP32-S3, akuisisi sensor/mode replay, penerbitan telemetri MQTT TLS, dan klien OTA 10 state machine dengan verifikasi hash SHA-256 serta rollback.
  * **Direktori:** [`IoT5_5A_1_M8/`](./IoT5_5A_1_M8/)

* **Kelas 5C — Kelompok 3 (Sisi Platform, OTA, dan Pelaporan):**
  * **Anggota:** Ilham Zain Muttaqin (NRP 2042241003) dan Ahmad Fauzi Abdul Razzaq (NRP 2042241017)
  * **Tanggung Jawab:** Ingestion data MQTT HiveMQ Cloud TLS, validasi skema JSON deklaratif, penanganan surat mati, deduplikasi basis data SQLite (mode WAL), antarmuka dasbor operasional `egui` (memenuhi kriteria D1–D6), server OTA (pemotongan biner base64 1024 B dan pemantauan status), serta rantai generator laporan otomatis LaTeX dan gnuplot.
  * **Direktori:** [`IoT5_5C_3_M8/`](./IoT5_5C_3_M8/)

---

## 2. Struktur Repositori

```text
.
├── IoT5_5A_1_M8/            # Penyerahan lengkap Kelas 5A (Edge, Firmware Rust, Model)
│   ├── data/                # Kartu data D1 dan checksum SHA-256
│   ├── dok/                 # Laporan akhir 5A (laporan.tex, laporan.pdf, skrip gnuplot)
│   ├── firmware/            # Kode sumber firmware Rust no_std ESP32-S3
│   ├── hasil/               # Berkas metrik pelatihan, log serial pengujian, dan biner bobot
│   ├── kontrak/             # Kontrak teknis v1.0 dan berita acara integrasi I1–I6
│   ├── src/                 # Skrip Python pemuatan data, pra-pemrosesan, dan pelatihan
│   ├── tools/               # Alat ekspor bobot model ke Rust dan pengujian host
│   └── README.md            # Dokumentasi teknis penyerahan Kelas 5A
│
├── IoT5_5C_3_M8/            # Penyerahan lengkap Kelas 5C (Platform, Dasbor, Pelaporan)
│   ├── dok/                 # Laporan akhir 5C (laporan.tex, laporan.pdf, bukti antarmuka)
│   ├── hasil/               # Berkas bukti matriks pengujian C.2 (surat mati, dedup, stat.json)
│   ├── kontrak/             # Kontrak teknis v1.0 dan berita acara integrasi I1–I6
│   ├── laporan_otomatis/    # Rantai pelaporan otomatis (jalankan.sh, kueri SQL, gnuplot, LaTeX)
│   ├── platform/            # Aplikasi desktop Rust egui, basis data SQLite, skema JSON
│   ├── uji_5c.sh            # Skrip verifikasi mandiri pengujian platform 5C
│   └── README.md            # Dokumentasi teknis penyerahan Kelas 5C
│
└── README.md                # Ringkasan proyek dan navigasi repositori gabungan
```

---

## 3. Titik Temu dan Kontrak Antarmuka

Kedua kelompok terhubung melalui dua kontrak teknis baku yang disepakati dan dibekukan pada Milestone M2:
1. **Kontrak Topik dan Muatan MQTT v1.0:** [`kontrak_mqtt_v1.0.md`](./IoT5_5C_3_M8/kontrak/kontrak_mqtt_v1.0.md) (pola topik `iot5/a1-c3/g01-b01/...` dengan validasi skema JSON).
2. **Kontrak Manifes dan Protokol OTA v1.0:** [`kontrak_ota_v1.0.md`](./IoT5_5C_3_M8/kontrak/kontrak_ota_v1.0.md) (spesifikasi manifes, potongan biner base64 1024 B, 10 state machine klien, dan mekanisme rollback).

---

## 4. Ringkasan Hasil Integrasi Bersama (I1 sampai I6)

Seluruh tahapan integrasi ujung ke ujung telah dijalankan bersama pada 18 Desember 2026 dan didokumentasikan pada Lampiran Berita Acara kedua laporan:

* **I1 (Pemeriksaan Silang Kontrak):** Hash SHA-256 berkas kontrak terverifikasi identik di kedua sisi; muatan contoh langsung diurai platform 5C tanpa penolakan skema.
* **I2 (Telemetri Kontinu 35 Menit):** 2.082 pesan `telemetry/inference` terbit dari ESP32-S3 dan tepat 2.082 pesan tersimpan di basis data SQLite 5C (selisih 0, 0 ditolak skema). Distribusi frekuensi 12 kelas gas cocok 100%.
* **I3 (Kampanye OTA Berhasil):** Biner `fw_1.0.1.bin` (1.256.704 B, 1.228 potongan) sukses terkirim lewat MQTT, lolos verifikasi SHA-256 di papan, lulus uji mandiri, dan mencapai status `CONFIRMED`.
* **I4 (Kampanye OTA Gagal & Rollback):** Biner uji gagal `fw_1.0.2_gagal.bin` sengaja digagalkan pada uji mandiri; perangkat berhasil mendeteksi kegagalan, kembali menyala di slot firmware lama (1.0.1 slot A), dan melaporkan status `ROLLED_BACK`.
* **I5 (Laporan PDF atas Data Nyata):** Skrip `jalankan.sh` berhasil membangkitkan PDF otomatis dengan angka yang konsisten terhadap hitungan manual atas berkas `.dat` (3.190 baris inferensi bersih, latensi median 0,772 ms, p95 0,890 ms, maks 2,042 ms).
* **I6 (Uji Ketahanan dan Pemulihan):** Perangkat pulih otomatis dari pemutusan jaringan (< 1 menit); pemutusan kabel memicu status Hilang Kontak via pesan wasiat (MQTT will); penghentian aplikasi 5C mencatat 116 pesan hilang karena sesi non-persisten (tercatat terbuka sebagai keterbatasan sistem).

---

## 5. Pernyataan Bebas Kredensial

Repositori ini bebas dari kata sandi, token API, dan kunci privat. Seluruh kredensial broker MQTT dan jaringan lokal dibaca dari berkas lokal yang dikecualikan melalui `.gitignore` (`rahasia.toml` pada sisi 5C dan `firmware/src/config.rs` pada sisi 5A) dengan templat konfigurasi kosong yang disertakan (`rahasia.example.toml`).
