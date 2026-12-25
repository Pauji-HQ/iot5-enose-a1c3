# Platform IoT Terintegrasi — Kelas 5C (Kelompok 3)

## 1. Identitas Kelompok dan Pembagian Kerja

- **Mata Kuliah:** Teknologi IoT (Semester 5, 2026/2027)
- **Kelas / Kelompok:** 5C — Kelompok 3 (Prodi D4 Teknologi Rekayasa Instrumentasi, Departemen Teknik Instrumentasi, Fakultas Vokasi ITS)
- **Pasangan Lintas Kelas:** Kelas 5A — Kelompok 1 (Revi Azizu Rohman / 2042241029, Ahmadin Fatkhurahman / 2042241015)
- **Pembagian Kerja Sebenarnya:**
  - **Ilham Zain Muttaqin (NRP 2042241003):** skema basis data SQLite, modul penerimaan dan validasi `jsonschema`, deduplikasi, implementasi klien/worker MQTT TLS, serta logika server OTA.
  - **Ahmad Fauzi Abdul Razzaq (NRP 2042241017):** antarmuka dasbor `egui` (butir D1–D6 dan tab Firmware OTA), skrip laporan otomatis (`agregasi.py`, `statistik.py`, `bangkit_nilai.py`, `gnuplot`, LaTeX), penyusunan skrip pengujian mandiri `uji_5c`, serta dokumentasi berita acara dan laporan akhir.

## 2. Perintah Tunggal Eksekusi

- **Kompilasi Laporan Akhir (dari direktori `dok/`):**
  ```bash
  pdflatex -interaction=nonstopmode -no-shell-escape laporan.tex && bibtex laporan && pdflatex -interaction=nonstopmode -no-shell-escape laporan.tex && pdflatex -interaction=nonstopmode -no-shell-escape laporan.tex
  ```
- **Menjalankan Rantai Laporan Otomatis (dari direktori `laporan_otomatis/` melalui Git Bash):**
  ```bash
  ./jalankan.sh 2026-12-17 2026-12-18
  ```
- **Menjalankan Aplikasi Platform & Dasbor (dari root proyek; salin `rahasia.example.toml` menjadi `rahasia.toml` dan isi kredensial terlebih dahulu):**
  ```powershell
  cargo run --manifest-path platform/Cargo.toml
  ```

## 3. Daftar Versi Alat dan Pustaka

- **Compiler Rust (`rustc`):** `rustc 1.98.1 (48a229cea 2026-09-01)`
- **Python:** `Python 3.11.0` (skrip `laporan_otomatis/tools/` hanya memakai pustaka standar Python: `argparse`, `datetime`, `hashlib`, `json`, `math`, `os`, `sqlite3`; tanpa pustaka pihak ketiga)
- **Basis Data (`SQLite`):** SQLite bundled (`rusqlite` 0.44.0, `libsqlite3-sys` 0.41.0) (tersemat melalui `rusqlite` fitur `bundled`)
- **Broker MQTT:** HiveMQ Cloud Serverless (MQTT 5.0 over TLS port 8883)
- **gnuplot:** `gnuplot 6.0 patchlevel 4`
- **Distribusi TeX (`pdflatex`):** `pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)`
- **Crate Aktual (`platform/Cargo.toml` dan `platform/Cargo.lock`):**
  - `eframe` `0.38.1`
  - `egui_plot` `0.39.0`
  - `rumqttc` `0.25.1`
  - `rusqlite` `0.44.0`
  - `jsonschema` `0.66.1`
  - `sha2` `0.11.3`
  - `base64` `0.23.1`
  - `toml` `1.2.3+spec-1.1.0`
  - `chrono` `0.4.46`
  - `rfd` `0.17.2`
  - `image` `0.25.10`
  - `serde` `1.0.230`
  - `serde_json` `1.0.157`
  - `anyhow` `1.0.105`
  - `regex` `1.13.2`

## 4. Peta Berkas Keluaran ke Angka di Laporan (`dok/laporan.tex`)

### Tabel
- **Tabel 1 (`tbl:ringkasan_stat`):** `hasil/stat.json`, `hasil/penghitung_penerimaan.csv`, `dok/dat/latensi_cdf.dat`, `hasil/registri_firmware.csv`.
- **Tabel 2 (`tbl:ota_hasil`):** `hasil/registri_firmware.csv`, `kontrak/berita_acara_integrasi_I3_I4.md`.
- **Tabel 3 (Pengesahan Berita Acara I1–I6):** `kontrak/berita_acara_integrasi_I1.md` s.d. `kontrak/berita_acara_integrasi_I6.md`, `dok/ttd/*.png`.
- **Tabel 4 (`tbl:matriks_5c`, Lampiran B):** `hasil/surat_mati_contoh.csv`, `hasil/bukti_dedup.log`, `hasil/bukti_keamanan.log`, `hasil/bukti_reprod.log`, `hasil/registri_firmware.csv`, `hasil/stat.json`, `hasil/laporan_20261217.pdf`, `hasil/laporan_20261218.pdf`, `platform/basisdata/skema.sql`, `laporan_otomatis/jalankan.sh`, `dok/gbr_bukti/*`.
- **Tabel 5 (`tbl:matriks_integrasi`, Lampiran B):** `kontrak/berita_acara_integrasi_I1.md` s.d. `I6.md`, `hasil/penghitung_penerimaan.csv`, `hasil/laporan_20261217.pdf`, `hasil/laporan_20261218.pdf`, `dok/gbr_bukti/*`.

### Gambar
- **Gambar 1 (`gbr:penerimaan`):** `dok/gbr/penerimaan.pdf` (sumber: `dok/dat/penerimaan.dat`, skrip: `dok/gnuplot/penerimaan.gp`).
- **Gambar 2 (`gbr:latensi`):** `dok/gbr/latensi_cdf.pdf` (sumber: `dok/dat/latensi_cdf.dat`, skrip: `dok/gnuplot/latensi_cdf.gp`).
- **Gambar 3 (`gbr:ota_timeline`):** `dok/gbr/ota_timeline.pdf` (sumber: `dok/dat/ota_timeline.dat`, skrip: `dok/gnuplot/ota_timeline.gp`).
- **Gambar 4:** `dok/gbr_bukti/I1_hash_kontrak_5C.jpg` (sesi I1).
- **Gambar 5:** `dok/gbr_bukti/I2_dasbor_5C_akhir.jpg` (sesi I2).
- **Gambar 6:** `dok/gbr_bukti/I3_ota_5C_confirmed.png` (sesi I3).
- **Gambar 7:** `dok/gbr_bukti/I3_dasbor_5C_v101.png` (sesi I3).
- **Gambar 8:** `dok/gbr_bukti/I4_ota_5C_rolled_back.jpg` (sesi I4).
- **Gambar 9:** `dok/gbr_bukti/I4_dasbor_5C_setelah_rollback.jpg` (sesi I4).
- **Gambar 10:** `dok/gbr_bukti/I6_dasbor_5C_papan_dicabut.jpg` (sesi I6).
- **Gambar 11 (`gbr:tambahan_otomasi`):** `dok/gbr_bukti/Tambahan_Otomasi_laporan.png` (penambahan fitur otomatisasi laporan pada GUI).

## 5. Daftar Butir yang Belum Selesai

1. **Sesi MQTT non-persisten:** klien platform memakai `client_id` dinamis dengan stempel waktu (`platform/src/mqtt.rs`), menyebabkan hilangnya 116 pesan inferensi saat aplikasi 5C dihentikan pada Gangguan 2 uji I6.
2. **Penghitungan duplikat pesan retained:** pemanggilan `subscribe_all` dua kali (sebelum loop koneksi dan saat `CONNACK`) menyebabkan pesan retained `state/online` terhitung sebagai 1 duplikat di awal sesi I2, I3, dan I6.
3. **Uji perbandingan antarperangkat (`T-STA-03`):** berstatus `BELUM` karena hanya tersedia 1 papan fisik (`g01-b01`).
4. **Penghentian broker pada I6:** diganti penghentian aplikasi platform 5C karena HiveMQ Cloud Serverless merupakan layanan terkelola.
5. **Skenario OTA tambahan di papan 5A:** `T-OTA-02`, `T-OTA-03`, dan `T-OTA-05` belum dijalankan di perangkat keras 5A pada sesi I3–I4.

## 6. Daftar Pernyataan `[PERLU VERIFIKASI]`

1. **`T-STA-03` (uji perbandingan antarperangkat):** belum dapat diverifikasi karena keterbatasan perangkat keras (hanya tersedia 1 unit ESP32-S3 `g01-b01`, sementara uji memerlukan minimal 2 unit fisik dengan firmware identik).
2. **Penghentian broker pada I6:** belum dapat diverifikasi langsung pada sisi broker karena HiveMQ Cloud Serverless tidak menyediakan kontrol mematikan broker oleh pengguna; verifikasi diganti dengan penghentian aplikasi penerima platform 5C.

## 7. Pernyataan Kebersihan Kredensial

Arsip penyerahan beserta riwayat *commit* Git tidak memuat kredensial, kata sandi, token API, sertifikat klien, maupun kunci privat. Berkas `rahasia.toml` dikecualikan melalui `.gitignore` dan dihapus sebelum pengemasan arsip; pemindaian otomatis tercatat bersih (`0 temuan`) pada `hasil/bukti_keamanan.log`.