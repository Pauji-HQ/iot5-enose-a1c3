# Catatan Uji Papan dengan Platform Uji Sementara — 12 Desember 2026

**Ini bukan berita acara integrasi.** Platform 5C Kelompok 3 masih dibuat, jadi papan 5A dites pakai
platform uji sementara (`platform5c`: Rust, SQLite, dasbor web) yang dibikin sendiri oleh 5A dengan
mengikuti `kontrak_mqtt_v1.0.md`. Uji integrasi I1–I6 bareng 5C tetap harus dilakukan, dan berita acara
resminya dibuat setelah itu.

| Butir | Isi |
|---|---|
| Tanggal | Sabtu, 12 Desember 2026, ±22.10–22.50 WIB (telemetri); OTA ±23.13–23.20 WIB |
| Pelaksana | 5A Kelompok 1: Revi Azizu Rohman (2042241029) |
| Versi kontrak | `kontrak_mqtt_v1.0.md` versi 1.0-draf2 (belum dibekukan) |
| Tenant / perangkat | `a1-c3` / `g01-b01` (ESP32-S3) |
| Broker | HiveMQ Cloud Serverless, MQTT 5 over TLS port 8883 |
| Platform | platform uji sementara buatan 5A (`platform5c`), bukan platform 5C |
| Firmware awal | v1.0.0, slot `factory`, di-flash lewat USB |
| Firmware setelah OTA | v1.0.1, 1.237.296 byte, CRC32 `0x5c4b010b` |
| Mode papan | replay (cuplikan D1 dari flash), `telemetry/inference` 1x/detik, `telemetry/health` tiap 30 s |

## 1. Telemetri ≥ 30 menit (latihan buat I2)

| Besaran | Nilai | Sumber |
|---|---|---|
| Lama sesi | 41 menit (22.10–22.50 WIB) | `hasil/penghitung_penerimaan_integrasi.csv` |
| Pesan diterima platform | 2.175 | idem (ekspor dari platform uji) |
| Ditolak skema | 0 | idem |
| Ganda (dibuang dedup) | 0 | idem |
| Pesan terbit menurut papan 5A | tidak tercatat | log serial papan sesi ini ga disimpan |

Hitungan terbit dari sisi papan ga disimpan. Menit dengan pesan sedikit di platform uji:
- 22.16–22.17 WIB: kabel papan sengaja dicabut (uji putus).
- 22.10 dan 22.50 WIB: perekaman mulai dan berhenti di tengah menit.
- 22.15, 22.29, 22.32–22.33 WIB: laju turun, penyebab belum diketahui (dugaan gangguan Wi-Fi).

## 2. OTA berhasil (latihan buat I3)

| Butir | Hasil |
|---|---|
| Cara kirim | `tools/kirim_ota.py` dari laptop lewat HiveMQ (protokol lama `esp32/ota/*` + CRC32; sejak 18 Des firmware diganti ke protokol `kontrak_ota_v1.0.md`) |
| Lama kirim | 410 s (rata-rata 2,9 KB/s) |
| Verifikasi | CRC32 cocok, slot baru aktif, papan restart |
| Tampil di dasbor platform uji | versi 1.0.1, slot A (`dok/gbr/layar/dasbor_ota_v101.png`) |
| Telemetri setelah OTA | lanjut lagi setelah restart |
| Percobaan pertama | gagal (laporan progress ga datang). Diperbaiki: pengirim nunggu PUBACK + jeda 0,05 s (commit `38acb7f`) |

## 3. Ketahanan (latihan buat I6, sebagian)

| Gangguan | Yang terjadi | Lama pulih | Data hilang |
|---|---|---|---|
| Papan dimatikan paksa (kabel USB dicabut ±22.16 WIB) | broker kirim pesan wasiat, dasbor tampil "Putus" + alarm "Alat putus" (22.17–22.18) | papan online lagi setelah dicolok, lama pastinya ga dicatat | pesan selama papan mati (±1 menit) |
| Jaringan diputus di tengah sesi | belum dites | — | — |
| Broker dimatikan lalu dinyalakan | belum dites | — | — |

## 4. Temuan

| No | Temuan | Ditangani |
|---|---|---|
| 1 | OTA pertama gagal karena potongan dikirim terlalu cepat ke papan yang langganan QoS 0 | 5A (sudah, commit `38acb7f`) |
| 2 | Progress OTA ga muncul di dasbor karena topik OTA belum sesuai kontrak | 5A (butir terbuka) |
| 3 | Laju pesan turun di beberapa menit tanpa sebab jelas | 5A (butir terbuka, simpan log serial di sesi berikutnya) |

## 5. Yang masih harus dilakukan bareng 5C

- Uji integrasi I1–I6 dengan platform 5C Kelompok 3 setelah platform mereka jadi, lalu berita acara
  resmi yang ditandatangani kedua pihak.
- OTA protokol Lampiran B (I3, I4) udah ada di firmware tapi belum dites di papan.
- Ketahanan: jaringan putus dan broker mati belum dites.
- Hitungan pesan terbit dari sisi papan harus disimpan (log serial) supaya selisih terbit vs tersimpan
  bisa dijelaskan dengan angka.
- Kontrak MQTT belum dibekukan.
