# Berita Acara Integrasi I3 dan I4 — Kampanye OTA

| Butir | Isi |
|---|---|
| Tanggal | Jumat, 18 Desember 2026 |
| Jam (jam laptop 5C) | I3: kampanye `ota-20261217-230939` mulai 06.09 WIB; I4: kampanye `ota-20261217-232753` mulai 06.27 WIB |
| Peserta 5A (Kelompok 1) | Revi Azizu Rohman (2042241029), Ahmadin Fatkhurahman (2042241015) |
| Peserta 5C (Kelompok 3) | Ilham Zain Muttaqin (2042241003), Ahmad Fauzi Abdul Razzaq (2042241017) |
| Versi kontrak | `kontrak_ota_v1.0.md` v1.0 (Lampiran B) |
| Tenant / perangkat | `a1-c3` / `g01-b01` (ESP32-S3) |
| Server OTA | menu Firmware OTA di GUI E-Nose · Platform 5C |
| Setelan kampanye | potongan 1024 B base64, tunggu `ota/ack` tiap potongan, timeout unduh 1800 s, timeout uji mandiri 120 s |
| Firmware awal | 1.0.0 (kode 0), slot factory, di-flash lewat USB sebelum uji |

## 1. I3 — pembaruan sukses (1.0.0 → 1.0.1)

| Butir | Isi |
|---|---|
| Berkas | `fw_1.0.1.bin`, 1.256.704 byte, 1.228 potongan, SHA-256 `e1091c6595a8e454728c98be280f8e4cde06331bdd7c5775b0c27ee0f1251656` |
| Manifes | `fw_version` 1.0.1, `fw_version_code` 1, `min_fw_version_code` 0, `allow_downgrade` false |
| Urutan keadaan (log papan) | IDLE → OFFERED → DOWNLOADING (19 laporan kemajuan tiap 64 potongan) → VERIFYING → READY_TO_BOOT → REBOOTING → *(restart)* → SELF_TEST → CONFIRMED |
| Uji mandiri | 100 vektor acuan lulus (selisih maks 1,86e-9, beda label 0), MQTT tersambung |
| Hasil di platform 5C | CONFIRMED, 1228/1228 potongan, perangkat tampil FW 1.0.1 slot A |
| Ack terakhir | `seq=1227 diterima=true hash_ok=true` |

**I3 LULUS.**

## 2. I4 — pembaruan gagal uji mandiri (1.0.1 → 1.0.2, kembali ke 1.0.1)

| Butir | Isi |
|---|---|
| Berkas | `fw_1.0.2_gagal.bin`, 1.256.752 byte, 1.228 potongan, SHA-256 `d8312a73c7439a0d1408899530b9df71c6c0ef3144c1c3c60ed1914113bec66d` |
| Cara dibuat gagal | dibangun dengan `PAKSA_GAGAL_UJI_MANDIRI = true` (`firmware/src/pengaturan.rs`), firmware normal memakai `false` |
| Manifes | `fw_version` 1.0.2, `fw_version_code` 2, `min_fw_version_code` 1, `allow_downgrade` false |
| Urutan keadaan (log papan) | IDLE → OFFERED → DOWNLOADING → VERIFYING → READY_TO_BOOT → REBOOTING → *(restart ke 1.0.2 slot B)* → uji mandiri gagal `uji_mandiri_dipaksa_gagal`, slot B ditandai invalid, slot A dipilih lagi → *(restart ke 1.0.1 slot A)* → lapor ROLLED_BACK |
| Hasil di platform 5C | ROLLED_BACK, alasan `uji_mandiri_dipaksa_gagal`, perangkat tetap FW 1.0.1 slot A, telemetri jalan lagi |

**I4 LULUS.**

## 3. Ringkasan platform 5C

Laporan otomatis 5C setelah kedua kampanye (`bukti_integrasi/I3_I4_laporan_otomatis_5C.pdf`):
1 perangkat terkonfirmasi, 1 rollback, 3.361 pesan diterima, 0 ditolak, 2 duplikat. Duplikat ke-2
muncul saat papan tersambung ulang setelah reboot I3, dengan penyebab yang sama seperti di I2
(pesan `state/online` retained diterima dua kali karena platform berlangganan dua kali).

## 4. Catatan dan kendala

| No | Catatan | Ditangani |
|---|---|---|
| 1 | Kecepatan unduh ±0,6–0,8 detik per potongan karena tiap potongan menunggu ack bolak-balik lewat HiveMQ; 1.228 potongan ±13–17 menit | dicatat; timeout unduh dinaikkan ke 1800 s |
| 2 | Setelan awal di server 5C (`min_fw_version_code` 1, timeout unduh 300 s, tanpa tunggu ack) akan membuat kampanye gagal; diubah sebelum mulai | 5A + 5C |
| 3 | Firmware 1.0.2 (sengaja gagal) tidak sempat lapor SELF_TEST karena gagal sebelum Wi-Fi nyala; status ROLLED_BACK dilaporkan firmware 1.0.1 setelah kembali | sesuai rancangan |
| 4 | Skenario hash salah (T-OTA-02), unduhan terputus (T-OTA-03), dan gagal boot (T-OTA-05) belum diuji di papan | butir terbuka |

## Bukti

- `hasil/log_serial_ota.txt` (SHA-256 `50a9ac0a29f03942cd1727b75931b25dc3e28e2de54fa78af8b58132f3a06d98`)
- `kontrak/bukti_integrasi/I3_serial_confirmed.png`, `I3_ota_5C_confirmed.png`, `I3_dasbor_5C_v101.png`
- `kontrak/bukti_integrasi/I4_serial_rolled_back.png`, `I4_ota_5C_rolled_back.jpg`, `I4_dasbor_5C_setelah_rollback.jpg`
- `kontrak/bukti_integrasi/I3_I4_laporan_otomatis_5C.pdf`

## Tanda tangan

| 5A Kelompok 1 | Tanda tangan | 5C Kelompok 3 | Tanda tangan |
|---|---|---|---|
| Revi Azizu Rohman (2042241029) | <img src="bukti_integrasi/ttd/ttd_revi_azizu_rohman.png" width="110" alt="ttd Revi"> | Ilham Zain Muttaqin (2042241003) | <img src="bukti_integrasi/ttd/ttd_ilham_zain_muttaqin.png" width="110" alt="ttd Ilham"> |
| Ahmadin Fatkhurahman (2042241015) | <img src="bukti_integrasi/ttd/ttd_ahmadin_fatkhurahman.png" width="110" alt="ttd Ahmadin"> | Ahmad Fauzi Abdul Razzaq (2042241017) | <img src="bukti_integrasi/ttd/ttd_ahmad_fauzi_abdul_razzaq.png" width="110" alt="ttd Ahmad Fauzi"> |
