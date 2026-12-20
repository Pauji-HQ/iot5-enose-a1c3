# Matriks Pengujian — 5A Kelompok 1 (D1, tugas P1)

Format mengikuti Lampiran C panduan. Kolom Bukti berisi nama file, Status LULUS / GAGAL / BELUM.
Baris T-DAT-01, T-VAL-01 s/d T-VAL-04, dan T-SEC-04 dicek ulang otomatis oleh
`python tools/periksa_m8.py --arsip <zip UCI>` (hasil di `hasil/periksa_m8.txt`, dijalankan 18 Des 2026
di commit `649c7b6`).

## C.1 Pengujian Kelas 5A

| Kode | Yang diuji | Bukti | Status | Catatan |
|---|---|---|---|---|
| T-DAT-01 | Hash file unduhan cocok di dua kali pemeriksaan | `data/checksums.sha256`, `hasil/periksa_m8.txt` | LULUS | zip UCI, `features.csv`, `rawdata.csv.gz` dihitung 2x, semua sama dengan yang tercatat |
| T-DAT-02 | Jumlah seri hitungan sendiri vs metadata laman | `data/kartu_data_D1.md` (K8) | LULUS | 58 seri, 432 fitur, 5 batch; ga ada selisih dengan laman UCI |
| T-DAT-03 | Distribusi kelas, termasuk kelas paling jarang | `data/kartu_data_D1.md` | LULUS | paling jarang: ace-0.1-eth-1, ace-1, ace-1-eth-0.1 (3 seri) |
| T-VAL-01 | Satu batch ga ada di dua sisi | `hasil/manifes_uji.json`, `hasil/periksa_m8.txt` | LULUS | uji = day-4-afternoon (8 seri), latih = 4 batch lain (50 seri), ga ada irisan |
| T-VAL-02 | Manifes uji di-commit sebelum penyetelan | riwayat commit (`93bcd66` → `832887f`), `hasil/periksa_m8.txt` | LULUS | manifes di commit ke-2, metrik pertama di commit ke-3 |
| T-VAL-03 | Penskalaan cuma dari lipatan latih | `src/praproses.py` (scaler di dalam Pipeline), `hasil/periksa_m8.txt` | LULUS | rerata scaler = rerata data latih, ≠ rerata semua data |
| T-VAL-04 | Hasil bisa diulang dengan seed sama | `hasil/metrik_P1.json`, `hasil/periksa_m8.txt` | LULUS | `latih.py` dijalankan 2x di folder bersih, 4 file hasil sama persis byte per byte |
| T-MOD-01 | Garis dasar dilatih dan dibandingkan | `hasil/skor_per_lipatan.csv`, `hasil/metrik_P1.json` | LULUS | Macro-F1 LDA 0,804 ± 0,141 vs regresi logistik 0,705 ± 0,154 |
| T-MOD-02 | Metrik per lipatan tersimpan | `hasil/skor_per_lipatan.csv` | LULUS | 5 lipatan × 2 model |
| T-MOD-03 | Bobot dan penyangga di bawah anggaran | `hasil/dampak_kuantisasi.json` (keluaran `tools/ekspor_bobot.py`) | LULUS | bobot int8 8.692 B ≤ 16.384 B; penyangga 1.824 B ≤ 4.096 B |
| T-INF-01 | 100 vektor acuan, selisih papan vs Python di bawah ambang | `hasil/log_serial_papan.txt`, `hasil/ringkasan_log_serial_papan.json` | LULUS | selisih maks 1,86e-9 (ambang 1e-3), beda label 0 |
| T-INF-02 | Kasus batas: nilai ekstrem dan kelas paling jarang | `hasil/vektor_acuan.csv` (kolom `asal`) | LULUS | min, maks, nol, ±3σ, rerata, 36 interpolasi kelas jarang. Vektor dari latih + sintetis masih perlu dikonfirmasi ke dosen |
| T-INF-03 | Waktu inferensi ≥ 1000 ulangan | `hasil/waktu_inferensi.csv`, `hasil/ringkasan_waktu_inferensi.json` | LULUS | median 640 µs, p95 743 µs, maks 831 µs @240 MHz (batas 10 ms) |
| T-MQTT-01 | Pesan lolos validasi skema platform | `kontrak/berita_acara_integrasi_I2.md`, `hasil/penerimaan_5c_I2.json` | LULUS | platform 5C: 2.157 pesan diterima, 0 ditolak (18 Des 2026) |
| T-MQTT-02 | Pembatasan laju di perangkat | `firmware/src/pengaturan.rs`, `hasil/penghitung_penerimaan_integrasi.csv` | LULUS | inference maks 1x/detik + health tiap 30 s; tertinggi 62 pesan/menit |
| T-MQTT-03 | Pesan wasiat terbit saat putus paksa | `dok/gbr/layar/dasbor_putus.png` | LULUS | kabel dicabut ±22.16 WIB, dasbor platform uji sementara langsung "Putus". Rekaman mentah broker ga disimpan, buktinya cuma dari dasbor |
| T-MQTT-05 | `ts_sync` false kalau jam belum sinkron | `firmware/src/muatan.rs`, `tools/uji_host` | LULUS | firmware belum pakai SNTP, jadi selalu `ts: null`, `ts_sync: false`; uji_host ngecek ini. Rekaman telemetri saat boot dari papan belum disimpan |
| T-MQTT-06 | Sesi telemetri ≥ 30 menit | `hasil/penghitung_penerimaan_integrasi.csv`, `dok/dat/penghitung_penerimaan.dat` | LULUS | 41 menit (22.10–22.50 WIB). Satu-satunya putus = uji cabut kabel yang disengaja. Laju sempat turun di 22.29 dan 22.32–22.33, penyebabnya belum diketahui |
| T-OTA-01 | Pembaruan normal IDLE → CONFIRMED | `kontrak/berita_acara_integrasi_I3_I4.md`, `hasil/log_serial_ota.txt` | LULUS | di papan 18 Des: 1.0.0 → 1.0.1 lewat server OTA 5C, 1.228 potongan, CONFIRMED setelah uji mandiri. Juga lulus tes laptop `ota_lengkap_berhasil` |
| T-OTA-02 | Hash salah → FAILED, slot aktif utuh | tes `hash_total_salah_ketahuan_saat_verifikasi`, `hash_potongan_salah_gagal` | BELUM | di laptop: FAILED `hash_tidak_cocok` sebelum slot diaktifkan. Belum dites di papan |
| T-OTA-03 | Unduhan terputus → FAILED karena tenggat | tes `flash_rusak_dan_timeout` | BELUM | di laptop: FAILED `unduh_tidak_lengkap` kalau 30 s ga ada potongan atau lewat `timeout_unduh_s`. Belum dites di papan |
| T-OTA-04 | Uji mandiri gagal → ROLLED_BACK | `kontrak/berita_acara_integrasi_I3_I4.md`, `hasil/log_serial_ota.txt` | LULUS | di papan 18 Des: firmware 1.0.2 dibangun dengan `PAKSA_GAGAL_UJI_MANDIRI = true`, gagal uji mandiri, papan balik ke 1.0.1 slot A dan lapor ROLLED_BACK |
| T-OTA-05 | Gagal boot → slot lama dipulihkan | `telemetri.rs` (`MAKS_PERCOBAAN_BOOT`) | BELUM | rollback dari firmware sendiri: setelah 3x boot ga lulus. Kalau crash sebelum itu perlu reset manual (auto-rollback bootloader ga aktif). Belum dites di papan |
| T-MQTT-07 | Semua muatan firmware lolos skema JSON 5C | `hasil/contoh_muatan/`, `hasil/cek_skema_5c.txt` (`tools/cek_skema_5c.py`) | LULUS | 17 contoh (inference, health, raw, 3 state, 10 ota/status, ota/ack) lolos `muatan_v1.0.json` punya 5C |
| T-SEC-04 | Arsip dan riwayat commit bebas kredensial | `hasil/periksa_m8.txt` | LULUS | 18 commit dicek, 0 password/token/kunci privat; `config.rs` dan `rahasia.toml` ga pernah ke-commit |

## C.3 Pengujian integrasi bersama (bareng 5C Kelompok 3)

I1 sampai I4 dikerjain bareng 5C tanggal 18 Des 2026. Uji lebih awal pakai platform uji sementara buatan 5A
(`platform5c`) dicatat terpisah di `kontrak/catatan_uji_platform_sementara_2026-12-12.md` (bukan berita acara).

| Kode | Yang diuji | Bukti | Status | Catatan |
|---|---|---|---|---|
| I1 | Kontrak dicek bareng, 1 pesan contoh diurai | `kontrak/berita_acara_integrasi_I1.md`, `kontrak/bukti_integrasi/I1_*` | LULUS | sha256 kontrak sama di laptop 5A dan 5C; pesan papan langsung diurai dasbor 5C, surat mati 0. Tanda tangan menyusul |
| I2 | Telemetri ≥ 30 menit, selisih terbit vs tersimpan dijelaskan | `kontrak/berita_acara_integrasi_I2.md`, `hasil/log_serial_integrasi.txt` | LULUS | ±35 menit tanpa putus; inference 2.082 terbit = 2.082 tersimpan (per kelas sama persis), 0 ditolak, 1 duplikat (dijelaskan). Tanda tangan menyusul |
| I3 | Kampanye OTA berhasil, dasbor tampil versi baru | `kontrak/berita_acara_integrasi_I3_I4.md` | LULUS | CONFIRMED 1228/1228, dasbor 5C tampil FW 1.0.1 slot A. Tanda tangan menyusul |
| I4 | OTA gagal → ROLLED_BACK | `kontrak/berita_acara_integrasi_I3_I4.md` | LULUS | ROLLED_BACK `uji_mandiri_dipaksa_gagal`, dasbor 5C tetap FW 1.0.1. Tanda tangan menyusul |
| I5 | Laporan PDF atas periode I2–I4 | `kontrak/berita_acara_integrasi_I5.md`, `kontrak/bukti_integrasi/I3_I4_laporan_otomatis_5C.pdf`, `kontrak/bukti_integrasi/I5_dat_5C/` | LULUS | PDF 5C: 3.361 diterima, 0 ditolak, 3.190 baris inferensi, 1 terkonfirmasi, 1 rollback; cocok dengan dasbor, CSV, log papan. Hitungan manual atas 4 berkas `.dat` 5C cocok dengan PDF |
| I6 | Ketahanan: jaringan putus, broker mati, papan mati paksa | `kontrak/berita_acara_integrasi_I6.md`, `hasil/log_serial_I6.txt`, `hasil/ringkasan_i6.json`, `kontrak/bukti_integrasi/I6_*` | LULUS dengan catatan | jaringan putus: pulih < 1 menit; platform 5C ditutup (pengganti broker, HiveMQ Cloud tidak bisa dimatikan): 116 inference hilang; papan dicabut: brownout 15x, pulih ±4 menit. 0 ditolak |
