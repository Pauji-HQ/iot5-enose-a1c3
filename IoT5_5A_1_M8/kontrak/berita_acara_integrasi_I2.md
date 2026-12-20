# Berita Acara Integrasi I2 — Telemetri Kontinu ≥ 30 Menit

| Butir | Isi |
|---|---|
| Tanggal | Jumat, 18 Desember 2026 |
| Jam (jam laptop 5A) | 04.58 WIB (papan nyala) sampai 05.33 WIB (kabel dicabut), ±35 menit |
| Peserta 5A (Kelompok 1) | Revi Azizu Rohman (2042241029), Ahmadin Fatkhurahman (2042241015) |
| Peserta 5C (Kelompok 3) | Ilham Zain Muttaqin (2042241003), Ahmad Fauzi Abdul Razzaq (2042241017) |
| Versi kontrak | `kontrak_mqtt_v1.0.md` v1.0 |
| Tenant / perangkat | `a1-c3` / `g01-b01`, firmware 1.0.1, slot A, mode replay |
| Platform | GUI E-Nose · Platform 5C (egui, SQLite) milik 5C Kelompok 3 |

## 1. Jumlah pesan

| Besaran | Sisi 5A (log serial) | Sisi 5C (dasbor) |
|---|---|---|
| `telemetry/inference` | **2.082** terbit (baris `[Data]` di log, tiap baris ditulis setelah PUBACK) | **2.082** tersimpan (jumlah Distribusi Kelas D1) |
| Semua jenis pesan | tidak dicatat per jenis di log | 2.157 diterima (dasbor = jumlah `hasil/penghitung_penerimaan_5c_I2.csv`) |
| Ditolak skema (surat mati) | — | 0 |
| Duplikat dibuang | — | 1 |
| Putus / reconnect | 0 (sekali sambung, tanpa publish gagal) | — |

Jumlah per kelas juga sama persis di kedua sisi:

| Kelas | 5A | 5C | | Kelas | 5A | 5C |
|---|---|---|---|---|---|---|
| eth-0.1 | 215 | 215 | | ace-0.1-eth-0.1 | 179 | 179 |
| eth-0.3 | 180 | 180 | | ace-0.1-eth-0.3 | 144 | 144 |
| eth-1 | 251 | 251 | | ace-0.3-eth-0.1 | 216 | 216 |
| ace-0.1 | 216 | 216 | | ace-0.1-eth-1 | 36 | 36 |
| ace-0.3 | 179 | 179 | | ace-1-eth-0.1 | 71 | 71 |
| ace-1 | 107 | 107 | | air | 288 | 288 |

## 2. Penjelasan selisih

- **Inference: selisih 0** (2.082 terbit = 2.082 tersimpan).
- **2.157 − 2.082 = 75 pesan lain**, cocok dengan data per menit 5C:
  - 1 pesan di menit 05.00 WIB (jam 5C), sebelum papan nyala = `state/online` retained dari sesi sebelumnya
  - 1 `state/online` online saat papan tersambung
  - ±72 `telemetry/health` (tiap 30 detik selama ±35 menit)
  - 1 pesan di menit 05.38 WIB (jam 5C), setelah inference terakhir = pesan wasiat offline
- **1 duplikat** tercatat di menit 05.00 WIB bareng 1 pesan diterima, sebelum papan nyala. Jadi itu pesan
  retained yang sama dikirim broker dua kali, karena platform 5C berlangganan dua kali (sebelum loop dan
  lagi saat CONNACK, `platform/src/mqtt.rs`). Yang kedua dibuang aturan V7 (dedup `device_id, msg_id`).

## 3. Catatan

- Jam laptop 5C sekitar 3 menit lebih cepat dari jam laptop 5A (inferensi terakhir: 05.33 di jam 5A,
  05.36.40 di dasbor 5C). Jumlah pesan tidak terpengaruh.
- Papan baru ditandai "Hilang Kontak" di dasbor 5C sekitar 90 detik setelah kabel dicabut
  (terakhir 05.38.10 jam 5C). Itu waktu broker menunggu keep-alive habis (1,5 × 60 s) sebelum menerbitkan
  pesan wasiat, sesuai perilaku MQTT.
- Alarm "Hilang Kontak" yang muncul di D6 berasal dari pencabutan kabel di akhir sesi, bukan gangguan.

## 4. Kendala

| No | Kendala | Ditangani |
|---|---|---|
| 1 | Platform 5C belum punya tombol ekspor CSV | 5C (diekspor pakai skrip dari `penghitung_menit` di `platform.db`) |
| 3 | Platform 5C berlangganan dua kali tiap sambung, jadi pesan retained terhitung duplikat | 5C (saran: subscribe cukup saat CONNACK) |
| 2 | Log serial 5A tidak mencatat pesan health, jadi jumlah semua jenis pesan cuma ada di sisi 5C | 5A (dicatat sebagai keterbatasan) |

## Bukti

- `hasil/log_serial_integrasi.txt` (SHA-256 `fe4eaa40eeef5bb131a1dc8b7bd29f14c974d555db507dc5290c51d1aa162d59`)
- `kontrak/bukti_integrasi/I2_serial_akhir.png`, `kontrak/bukti_integrasi/I2_dasbor_5C_akhir.jpg`
- `hasil/penghitung_penerimaan_5c_I2.csv` (ekspor `penghitung_menit` platform 5C, jam laptop 5C dalam UTC; 22.00 UTC = 05.00 WIB)
- `kontrak/bukti_integrasi/I2_laporan_otomatis_5C_20261217.pdf` (laporan otomatis 5C: 2.157 diterima, 0 ditolak, 1 duplikat, 2.082 baris inferensi)

## Kesimpulan

I2 **LULUS**: telemetri kontinu ±35 menit tanpa putus, tidak ada pesan ditolak, jumlah inference yang
terbit dan tersimpan sama persis.

## Tanda tangan

| 5A Kelompok 1 | Tanda tangan | 5C Kelompok 3 | Tanda tangan |
|---|---|---|---|
| Revi Azizu Rohman (2042241029) | <img src="bukti_integrasi/ttd/ttd_revi_azizu_rohman.png" width="110" alt="ttd Revi"> | Ilham Zain Muttaqin (2042241003) | <img src="bukti_integrasi/ttd/ttd_ilham_zain_muttaqin.png" width="110" alt="ttd Ilham"> |
| Ahmadin Fatkhurahman (2042241015) | <img src="bukti_integrasi/ttd/ttd_ahmadin_fatkhurahman.png" width="110" alt="ttd Ahmadin"> | Ahmad Fauzi Abdul Razzaq (2042241017) | <img src="bukti_integrasi/ttd/ttd_ahmad_fauzi_abdul_razzaq.png" width="110" alt="ttd Ahmad Fauzi"> |
