# Kontrak Manifes dan Protokol OTA v1.0

Dokumen ini adalah kontrak resmi pembaruan firmware over-the-air (OTA) antara Kelas 5A (klien ESP32-S3) dan Kelas 5C (server platform).

## 1. Ruang Nama Topik OTA

Pola topik: `iot5/{tenant}/{device_id}/ota/{subtopik}`
- `ota/offer` (diterbitkan 5C, QoS 1): Manifes firmware baru.
- `ota/chunk` (diterbitkan 5C, QoS 1): Potongan biner firmware ukuran 1024 byte, tersandi `base64`, laju dibatasi.
- `ota/ack` (diterbitkan 5A, QoS 1): Konfirmasi penerimaan potongan.
- `ota/status` (diterbitkan 5A, QoS 1): Laporan transisi mesin keadaan klien OTA.

## 2. Format Manifes Firmware (`ota/offer`)

```json
{
  "schema_version": "1.0",
  "campaign_id": "ota-20261218-01",
  "device_id": "g01-b01",
  "ts": "2026-12-18T00:00:00Z",
  "fw_version": "1.0.2",
  "fw_version_code": 2,
  "fw_sha256": "<string_64_karakter_sha256_total_biner>",
  "fw_size_byte": 1048576,
  "chunk_size_byte": 1024,
  "chunk_count": 1024,
  "chunk_encoding": "base64",
  "min_fw_version_code": 1,
  "allow_downgrade": false,
  "timeout_unduh_s": 300,
  "timeout_self_test_s": 30
}
```

Pemeriksaan wajib di perangkat:
- `fw_version_code` > versi berjalan kecuali `allow_downgrade = true` (gagal: `FAILED`, `versi_turun`).
- `fw_size_byte` muat di slot pasif (gagal: `FAILED`, `ukuran_melebihi_slot`).
- `chunk_count` diterima lengkap sebelum `timeout_unduh_s` (gagal: `FAILED`, `unduh_tidak_lengkap`).
- `fw_sha256` cocok sebelum slot ditandai bootable (gagal: `FAILED`, `hash_tidak_cocok`).

## 3. Format Potongan (`ota/chunk`)

```json
{
  "schema_version": "1.0",
  "campaign_id": "ota-20261218-01",
  "device_id": "g01-b01",
  "seq": 0,
  "total": 1024,
  "data": "<potongan_biner_base64>",
  "chunk_sha256": "<sha256_potongan_ini>"
}
```

Penulisan potongan bersifat idempoten pada offset `seq * chunk_size_byte`.

## 4. Format Status (`ota/status`) dan Konfirmasi (`ota/ack`)

Sepuluh keadaan mesin OTA wajib: `IDLE`, `OFFERED`, `DOWNLOADING`, `VERIFYING`, `READY_TO_BOOT`, `REBOOTING`, `SELF_TEST`, `CONFIRMED`, `FAILED`, `ROLLED_BACK`.

Muatan `ota/ack`: `{"campaign_id": "...", "seq": 0, "diterima": true, "chunk_hash_cocok": true}`.

## 5. Uji Mandiri & Tata Letak Slot A/B

Setelah boot pertama dari slot pasif baru (`SELF_TEST`), firmware menguji pembacaan ADC/sensor, inferensi vektor acuan, dan koneksi MQTT sebelum menerbitkan `CONFIRMED`. Kegagalan atau habisnya `timeout_self_test_s` memicu pemulihan slot lama dan menerbitkan `ROLLED_BACK`.

## Riwayat Versi

| Versi | Tanggal | Disetujui oleh | Perubahan |
|---|---|---|---|
| 1.0 | 2026-12-18 | 5A Kel.1 / 5C Kel.3 | Dibekukan sesuai Lampiran B |