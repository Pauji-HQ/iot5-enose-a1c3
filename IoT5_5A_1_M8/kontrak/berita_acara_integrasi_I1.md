# Berita Acara Integrasi I1 — Pemeriksaan Silang Kontrak

| Butir | Isi |
|---|---|
| Tanggal | Jumat, 18 Desember 2026 |
| Jam | ±04.45–05.00 WIB (cek kontrak), pesan pertama diterima ±04.59 WIB |
| Peserta 5A (Kelompok 1) | Revi Azizu Rohman (2042241029), Ahmadin Fatkhurahman (2042241015) |
| Peserta 5C (Kelompok 3) | Ilham Zain Muttaqin (2042241003), Ahmad Fauzi Abdul Razzaq (2042241017) |
| Versi kontrak | `kontrak_mqtt_v1.0.md` v1.0 dan `kontrak_ota_v1.0.md` v1.0 (dibekukan 18 Des 2026) |
| Tenant / perangkat | `a1-c3` / `g01-b01` (ESP32-S3) |
| Broker | HiveMQ Cloud, MQTT 5 over TLS port 8883. Papan pakai akun `hardware_side`, platform pakai `software_side` |
| Platform | GUI E-Nose · Platform 5C (egui, SQLite) milik 5C Kelompok 3 |

## 1. Kontrak identik

SHA-256 kedua berkas kontrak dihitung di laptop 5A dan laptop 5C dengan `certutil -hashfile ... SHA256`:

| Berkas | 5A | 5C |
|---|---|---|
| `kontrak_mqtt_v1.0.md` | `a9e381dfdc8dbc3965c697f361a8d8d9f0216cba07bec05fd41b2eec8c037359` | sama |
| `kontrak_ota_v1.0.md` | `91fc5e8ed188fa356046b049e684d058426d99ab2f2e57c7d9430e3417be7344` | sama |

Bukti: `bukti_integrasi/I1_hash_kontrak_5A.png`, `bukti_integrasi/I1_hash_kontrak_5C.jpg`.

## 2. Pesan contoh diurai platform

Papan dinyalakan dan tersambung ke broker (`bukti_integrasi/I1_serial_tersambung.png`). Pesan
`state/online`, `telemetry/inference`, dan `telemetry/health` dari `g01-b01` langsung diterima dan
ditampilkan dasbor 5C (perangkat, versi firmware, slot, mode, tabel inferensi). Tidak ada pesan masuk
surat mati.

## 3. Perbedaan tafsir

| No | Temuan | Penyelesaian |
|---|---|---|
| 1 | Testing.md 5C menyebut selisih pesan bisa karena QoS 0, padahal `telemetry/inference` di kontrak QoS 1 | Disepakati: inference QoS 1, jadi selisih (kalau ada) dijelaskan dari putus koneksi / dedup, bukan QoS 0 |
| 2 | Testing.md 5C menyebut papan memakai kredensial yang sama dengan `rahasia.toml` 5C | Disepakati sesuai kontrak: papan `hardware_side`, platform `software_side` |

## Kesimpulan

I1 **LULUS**: kontrak identik di kedua repo, pesan dari papan diurai platform 5C tanpa penolakan.

## Tanda tangan

| 5A Kelompok 1 | Tanda tangan | 5C Kelompok 3 | Tanda tangan |
|---|---|---|---|
| Revi Azizu Rohman (2042241029) | <img src="bukti_integrasi/ttd/ttd_revi_azizu_rohman.png" width="110" alt="ttd Revi"> | Ilham Zain Muttaqin (2042241003) | <img src="bukti_integrasi/ttd/ttd_ilham_zain_muttaqin.png" width="110" alt="ttd Ilham"> |
| Ahmadin Fatkhurahman (2042241015) | <img src="bukti_integrasi/ttd/ttd_ahmadin_fatkhurahman.png" width="110" alt="ttd Ahmadin"> | Ahmad Fauzi Abdul Razzaq (2042241017) | <img src="bukti_integrasi/ttd/ttd_ahmad_fauzi_abdul_razzaq.png" width="110" alt="ttd Ahmad Fauzi"> |
