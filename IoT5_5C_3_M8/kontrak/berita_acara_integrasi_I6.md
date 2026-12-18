# Berita Acara Integrasi I6 — Uji Ketahanan dan Pemulihan

| Butir | Isi |
|---|---|
| Tanggal | Jumat, 18 Desember 2026, 07.37–07.57 WIB (jam laptop 5A) |
| Peserta 5A (Kelompok 1) | Revi Azizu Rohman (2042241029), Ahmadin Fatkhurahman (2042241015) |
| Peserta 5C (Kelompok 3) | Ilham Zain Muttaqin (2042241003), Ahmad Fauzi Abdul Razzaq (2042241017) |
| Versi kontrak | `kontrak_mqtt_v1.0.md` v1.0 |
| Tenant / perangkat | `a1-c3` / `g01-b01` (ESP32-S3), mode replay |
| Firmware | 1.0.3 (kode 3), slot factory, di-flash lewat USB sebelum uji. Bedanya dengan 1.0.1 hanya SSID Wi-Fi (pindah ke hotspot HP) dan nomor versi. biner `fw_1.0.3.bin` 1.256.672 byte, SHA-256 `8b83b4ce12850ebb1538d36f64979aca82660ce90783134786499dde748d3d85` (dibuat dengan `espflash save-image` dari build yang di-flash; berkasnya tidak disertakan karena memuat kredensial) |
| Jaringan papan | hotspot HP 2,4 GHz, broker HiveMQ Cloud (TLS 8883) |
| Platform | GUI E-Nose · Platform 5C |

Jam di tabel memakai jam laptop 5A. Jam laptop 5C lebih cepat sekitar 2,5–3 menit (sama seperti di I2),
jadi menit di berkas 5C digeser −3 menit saat dicocokkan.

## 1. Urutan gangguan

| Jam | Kejadian |
|---|---|
| 07.37 | Papan boot, uji acuan lulus, Wi-Fi + MQTT tersambung, inference mulai terkirim |
| 07.42 | Hotspot HP dimatikan (gangguan 1) |
| 07.43 | Hotspot dinyalakan lagi |
| 07.46 | Aplikasi platform 5C ditutup (gangguan 2) |
| 07.47 | Aplikasi platform 5C dibuka lagi |
| 07.50 | Kabel USB papan dicabut (gangguan 3) |
| 07.52 | Kabel USB dicolok lagi |
| ±07.54 | Papan tersambung lagi dan kirim data |

## 2. Hasil per gangguan

### Gangguan 1 — jaringan diputus

| Butir | Isi |
|---|---|
| Yang terjadi | Papan mendeteksi `Wi-Fi terputus`, mencoba lagi 11 kali (`NoAccessPointFound`). Begitu hotspot hidup, `Wi-Fi tersambung` → satu publish gagal `NetworkError` → sesi MQTT lama dibuang → sambung ulang → `TLS + MQTT tersambung`. Tidak ada restart. |
| Lama tanpa data di 5C | sekitar 80 detik (menit 07.42 dan 07.43 hanya 19 + 23 pesan, normal 62 per menit) |
| Lama pulih setelah hotspot hidup | kurang dari 1 menit, tanpa campur tangan |
| Data hilang | Sangat sedikit. Selama koneksi putus, papan tidak membuat inference baru (replay berhenti dan lanjut dari sampel berikutnya). Yang hilang hanya pesan yang sudah ditulis ke soket sebelum papan sadar jaringan putus: 2 tercatat di log setelah baris `Wi-Fi terputus`, ditambah 1 yang gagal `NetworkError`. |

### Gangguan 2 — platform/broker dihentikan

Broker dipegang HiveMQ Cloud, jadi tidak bisa dimatikan oleh kedua kelompok. Sebagai gantinya sisi
penerima yang dihentikan: aplikasi platform 5C ditutup lalu dibuka lagi.

| Butir | Isi |
|---|---|
| Yang terjadi | Papan tidak terpengaruh dan terus kirim tiap detik (log papan tanpa peringatan). Di 5C, menit 07.46 hanya 23 pesan, menit 07.47 kosong, menit 07.48 33 pesan + 2 duplikat. |
| Lama tanpa data di 5C | sekitar 2 menit, lebih lama dari jeda tutup–buka yang dicatat (±1 menit) karena aplikasi butuh waktu untuk jalan dan berlangganan lagi |
| Lama pulih setelah aplikasi dibuka | langsung menerima lagi begitu berlangganan |
| Data hilang | Sebagian besar dari total 116 inference yang hilang (bagian 3). Pesan yang terbit saat aplikasi tertutup tidak disimpan broker untuk 5C, karena langganan 5C tidak memakai sesi persisten. |
| Duplikat | 2 duplikat di menit 07.48 berasal dari pesan `state` retained yang diterima dua kali saat aplikasi berlangganan ulang (perilaku yang sama tercatat di I2). |

### Gangguan 3 — papan dimatikan paksa

| Butir | Isi |
|---|---|
| Yang terjadi | Setelah kabel dicabut, dasbor 5C menampilkan **Hilang Kontak** sekitar 90–100 detik kemudian (pesan will dari broker, keep-alive 60 s). Menit 07.51 berisi 1 pesan, yaitu will itu. |
| Setelah dicolok lagi | Papan **reset 15 kali berturut-turut karena `BROWNOUT_RST`**. Reset selalu terjadi saat radio Wi-Fi mulai menyala, yaitu saat arus naik. Setelah reset `POWERON` papan boot normal, tersambung, dan kirim data lagi. |
| Lama tanpa data di 5C | sekitar 4 menit (menit 07.52 dan 07.53 kosong), padahal papan dicabut sekitar 2 menit. Selisihnya karena brownout berulang. |
| Data hilang | Tidak ada pesan yang hilang di jalan. Selama papan mati, inference memang tidak dibuat. Pada mode live, pembacaan sensor selama papan mati tidak akan ada. |

## 3. Jumlah pesan

| Besaran | Angka | Sumber |
|---|---|---|
| Inference terkirim papan sebelum dicabut | 695 (293 sebelum hotspot mati + 402 setelah pulih) | `hasil/log_serial_I6.txt` |
| Inference terkirim papan setelah dicolok (sampai log dihentikan) | 160 | `hasil/log_serial_I6.txt` |
| Inference tersimpan 5C sebelum sesi I6 | 3.190 | `kontrak/bukti_integrasi/I5_dat_5C/inferensi_kelas.dat` |
| Inference tersimpan 5C saat papan dicabut (SS 07.52) | 3.769 → bertambah **579** | `kontrak/bukti_integrasi/I6_dasbor_5C_papan_dicabut.jpg` |
| **Inference tidak tersimpan sebelum dicabut** | **695 − 579 = 116** | |
| Inference tersimpan 5C setelah sesi | 3.949 → bertambah 180 setelah SS | `kontrak/bukti_integrasi/I6_dat_5C/inferensi_kelas.dat` |
| Pesan diterima 5C selama sesi (semua topik) | 4.159 − 3.361 = 798, ditolak 0, duplikat +3 | `I6_dat_5C/penerimaan.dat` |

Tambahan 180 setelah SS lebih besar dari 160 baris di log papan karena papan masih jalan beberapa saat
setelah perekaman log dihentikan.

Rincian 116 inference yang hilang: hampir semuanya terjadi saat aplikasi 5C ditutup (gangguan 2, papan
tetap kirim sekitar 2 menit). Pada gangguan 1 yang hilang hanya beberapa pesan. Tanpa nomor urut per
pesan di sisi 5C, pembagian persisnya antara gangguan 1 dan 2 tidak bisa dihitung, hanya totalnya.

Angka di bagian ini dihitung ulang oleh `tools/analisis_i6.py` (keluaran `hasil/ringkasan_i6.json` dan
`hasil/penerimaan_5c_i6.csv`, per menit dengan jam 5C dan jam yang sudah digeser).

## 4. Laporan PDF 5C setelah sesi

`kontrak/bukti_integrasi/I6_laporan_otomatis_5C.pdf` (dibangkitkan 01.04.42 UTC): 3.949 baris masuk
perhitungan, 0 dikecualikan, 4.159 diterima, 0 ditolak, 5 duplikat, latensi median 0,772 ms / p95 0,890 ms
/ maks 2,042 ms, OTA 1 terkonfirmasi 1 rollback. Hitungan manual atas `.dat` di `I6_dat_5C/` cocok semua
(diterima 4.159, ditolak 0, duplikat 5, 3.949 baris latensi, median/p95/maks 0,772/0,890/2,042,
jumlah per kelas 3.949).

## 5. Temuan dan penanganan

| No | Temuan | Pihak | Usulan penanganan |
|---|---|---|---|
| 1 | Papan brownout berulang setelah dicolok lagi | 5A | kabel USB data yang pendek dan tebal atau port laptop lain, kapasitor 100–470 µF di jalur 3V3/5V papan; bisa juga menyalakan Wi-Fi dengan daya pancar lebih rendah saat boot |
| 2 | Pesan yang terbit saat platform 5C tertutup hilang | 5C | berlangganan dengan sesi persisten (`clean_session=false`, client id tetap, QoS 1) supaya broker menyimpan pesan selama aplikasi tertutup |
| 3 | Papan tidak menyimpan pesan saat koneksi putus, pesan QoS 1 yang belum di-ack tidak dikirim ulang setelah sambung lagi | 5A | antrian kecil di RAM untuk pesan yang belum di-ack, dikirim ulang dengan flag DUP setelah sambung lagi (penting untuk mode live) |
| 4 | Retained `state` terhitung duplikat saat berlangganan ulang | 5C | sama dengan temuan I2: abaikan pesan retained yang sudah tersimpan, jangan dihitung duplikat |

## 6. Butir yang belum selesai

- Broker tidak bisa dimatikan sungguhan (HiveMQ Cloud), diganti menghentikan platform 5C.
- Jam pasti tiap gangguan dicatat manual per menit; log serial papan tidak punya cap waktu per baris.

## Bukti

- `hasil/log_serial_I6.txt` (SHA-256 `bc463e0b882d4b9513f5fb93cee7d3857458f598a44b7b285a4e18081c492b44`), ringkasannya `hasil/log_serial_I6.csv`
- `kontrak/bukti_integrasi/I6_dasbor_5C_papan_dicabut.jpg`
- `kontrak/bukti_integrasi/I6_laporan_otomatis_5C.pdf`
- `kontrak/bukti_integrasi/I6_dat_5C/` (penerimaan, latensi_cdf, inferensi_kelas, ota_timeline)
- `hasil/ringkasan_i6.json`, `hasil/penerimaan_5c_i6.csv`

## Kesimpulan

Ketiga gangguan sudah dijalankan dan dicatat. Papan pulih sendiri dari jaringan putus (< 1 menit) dan
dari mati paksa (sekitar 4 menit karena brownout). Platform 5C pulih begitu aplikasi dibuka lagi.
Data yang hilang: 116 inference, hampir semuanya saat platform 5C tertutup. **I6 dinyatakan LULUS
dengan catatan** (broker diganti platform, temuan 1–4).

## Tanda tangan

| 5A Kelompok 1 | Tanda tangan | 5C Kelompok 3 | Tanda tangan |
|---|---|---|---|
| Revi Azizu Rohman (2042241029) | | Ilham Zain Muttaqin (2042241003) | |
| Ahmadin Fatkhurahman (2042241015) | | Ahmad Fauzi Abdul Razzaq (2042241017) | |
