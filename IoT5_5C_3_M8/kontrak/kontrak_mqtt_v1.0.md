# Kontrak Topik dan Muatan MQTT — v1.0

| Butir | Isi |
|---|---|
| Mata kuliah | Teknologi IoT — penugasan kolaboratif 5A & 5C |
| Pihak 5A | Kelompok 1 — himpunan data D1 (Gas Sensor Array Under Flow Modulation), tugas P1 klasifikasi 12 kelas |
| Pihak 5C | Kelompok 3 |
| Acuan | Panduan Penugasan IoT 5A–5C, Bagian 9 dan Lampiran A |
| Status | v1.0 |
| Tanggal | 2026-12-09 |

## 1. Infrastruktur broker

| Butir | Nilai |
|---|---|
| Implementasi broker | HiveMQ Cloud, paket Serverless (Free) |
| Alamat | `84aec46d41534b009368ec20fc74362c.s1.eu.hivemq.cloud` |
| Port | 8883 (MQTT over TLS). WebSocket TLS: 8884, jalur `/mqtt` |
| TLS | Ya |
| Versi protokol MQTT | 5.0 |
| Kredensial | `hardware_side` (perangkat 5A), `software_side` (platform 5C), disuntikkan dari berkas lokal yang di-`.gitignore` |
| Hak akses | Publish and Subscribe |

## 2. Pola topik

`iot5/{tenant}/{device_id}/{kategori}/{subtopik}`

| Komponen | Nilai | Keterangan |
|---|---|---|
| `iot5` | tetap | Awalan seluruh mata kuliah |
| `{tenant}` | `a1-c3` | 5A Kelompok 1 – 5C Kelompok 3 |
| `{device_id}` | `g01-b01` | Unik per papan, tidak pernah dipakai ulang |
| `{kategori}` | `telemetry`, `event`, `ota`, `state` | Kategori resmi |

Pola langganan platform: `iot5/a1-c3/+/telemetry/#`, `iot5/a1-c3/+/event/#`, `iot5/a1-c3/+/state/#`, `iot5/a1-c3/+/ota/status`, `iot5/a1-c3/+/ota/ack`.

## 3. Daftar topik

| Subtopik | Terbit | QoS | Retained | Laju maksimum |
|---|---|---|---|---|
| `telemetry/inference` | 5A | 1 | tidak | 1 pesan/detik |
| `telemetry/health` | 5A | 1 | tidak | 1 pesan/30 detik |
| `state/online` | 5A | 1 | ya | saat sambung dan putus |
| `event/alarm` | 5A | 1 | tidak | dipicu kejadian, jeda minimum 10 detik per `jenis` |
| `telemetry/raw` | 5A | 0 | tidak | 10 pesan/detik (hanya mode `live`) |
| `ota/status` | 5A | 1 | tidak | dipicu transisi keadaan |
| `ota/ack` | 5A | 1 | tidak | satu per potongan |
| `ota/offer` | 5C | 1 | tidak | dipicu kampanye |
| `ota/chunk` | 5C | 1 | tidak | 20 pesan/detik (rate limit 50 ms) |

## 4. Medan wajib pada setiap muatan

Ukuran maksimum 4096 byte JSON UTF-8: `schema_version` (`"1.0"`), `device_id`, `msg_id` (`{device_id}-{boot_id_8hex}-{seq_9dec}`), `ts` (ISO 8601 UTC atau `null` bila `ts_sync=false`), `ts_sync`, `uptime_ms`, `fw_version`, `mode` (`"replay"` | `"live"`), `synthetic` (`boolean`).

## 5. Daftar label P1 (D1)

0: `eth-0.1`, 1: `eth-0.3`, 2: `eth-1`, 3: `ace-0.1`, 4: `ace-0.3`, 5: `ace-1`, 6: `ace-0.1-eth-0.1`, 7: `ace-0.1-eth-0.3`, 8: `ace-0.3-eth-0.1`, 9: `ace-0.1-eth-1`, 10: `ace-1-eth-0.1`, 11: `air`.

## 6. Aturan validasi platform (5C)

- V1: Bukan JSON sah -> `surat_mati` (`json_tidak_sah`).
- V2: `schema_version` tidak dikenal -> `surat_mati` (`versi_tidak_dikenal`).
- V3: Medan wajib hilang -> `surat_mati` (`medan_hilang:<nama>`).
- V4: Tipe salah -> `surat_mati` (`tipe_salah:<nama>`).
- V5: `device_id` muatan != topik -> `surat_mati` (`id_tidak_cocok`).
- V6: Ukuran > 4096 byte -> `surat_mati` (`terlalu_besar`).
- V7: Duplikat `(device_id, msg_id)` -> diabaikan, naikkan penghitung `duplikat`.
- V8: Nilai di luar rentang -> simpan, tandai `penanda` (`di_luar_rentang` / `label_idx_tidak_sesuai`).

## Riwayat versi

| Versi | Tanggal | Disetujui oleh | Perubahan |
|---|---|---|---|
| 1.0 | 2026-12-18 | 5A Kel.1 / 5C Kel.3 | Dibekukan sesuai Lampiran A |