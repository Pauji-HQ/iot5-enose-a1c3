# Berita Acara Integrasi I5 — Laporan PDF atas Data Nyata

| Butir | Isi |
|---|---|
| Tanggal | Jumat, 18 Desember 2026 |
| Peserta 5A (Kelompok 1) | Revi Azizu Rohman (2042241029), Ahmadin Fatkhurahman (2042241015) |
| Peserta 5C (Kelompok 3) | Ilham Zain Muttaqin (2042241003), Ahmad Fauzi Abdul Razzaq (2042241017) |
| Versi kontrak | `kontrak_mqtt_v1.0.md` v1.0, `kontrak_ota_v1.0.md` v1.0 |
| Perangkat | `g01-b01` (ESP32-S3), mode replay |
| Rantai laporan | `laporan_otomatis/jalankan.sh` milik 5C: `agregasi.py` → `statistik.py` → `bangkit_nilai.py` → gnuplot → LaTeX |
| Periode data | 17–18 Desember 2026 (UTC), mencakup sesi I2, I3, dan I4 |
| PDF | `laporan_20261217.pdf` dibangkitkan 2026-12-17T23:45:10Z (06.45 WIB), salinan di `bukti_integrasi/I3_I4_laporan_otomatis_5C.pdf` |

## 1. Angka di PDF

| Besaran | Nilai di PDF |
|---|---|
| Jumlah perangkat | 1 |
| Pesan diterima | 3.361 |
| Ditolak (surat mati) | 0 |
| Duplikat dibuang | 2 |
| Laju penolakan | 0,00 % |
| Baris inferensi masuk perhitungan | 3.190 |
| Baris dikecualikan (sintetis / di luar rentang) | 0 |
| Waktu inferensi median / p95 / maks | 0,772 / 0,885 / 2,042 ms |
| Kampanye OTA | 1 terkonfirmasi, 1 rollback |
| SHA-256 `stat.json` (awal) | `6ec84f02…` pada PDF sesi I2, `16ad1ed6…` pada PDF ini |

## 2. Cocok dengan data lain

| Pemeriksaan | Hasil |
|---|---|
| Kampanye OTA di PDF vs berita acara I3/I4 | cocok: 1 CONFIRMED (`ota-20261217-230939`), 1 ROLLED_BACK (`ota-20261217-232753`) |
| Ditolak 0 di PDF vs dasbor 5C | cocok |
| Duplikat 2 di PDF vs dasbor 5C | cocok (1 saat I2, 1 saat papan sambung ulang setelah reboot I3) |
| Bagian I2 dari periode ini vs `hasil/penghitung_penerimaan_5c_I2.csv` | cocok: PDF sesi I2 (`laporan_20261217.pdf` 22:46Z) mencatat 2.157 diterima, 2.082 baris inferensi, sama dengan CSV dan log serial papan |
| Data sintetis tersaring | papan mengirim `synthetic: false` di semua pesan; PDF mencatat 0 baris sintetis dikecualikan |

## 3. Hitungan manual atas berkas .dat

5C mengirim empat berkas `.dat` hasil `jalankan.sh` (18 Des 2026). Salinannya disimpan di
`kontrak/bukti_integrasi/I5_dat_5C/`. Perintah di bawah dijalankan pada salinan itu (path diganti ke
folder salinan), lalu hasilnya dibandingkan dengan angka PDF:

```
python -c "r=[l.split() for l in open('laporan_otomatis/dat/penerimaan.dat') if l.strip()];print('diterima',sum(int(x[2]) for x in r),'ditolak',sum(int(x[3]) for x in r),'duplikat',sum(int(x[4]) for x in r))"
python -c "v=sorted(float(l.split()[0]) for l in open('laporan_otomatis/dat/latensi_cdf.dat') if l.strip());n=len(v);print('baris',n,'median',v[(n-1)//2],'p95',v[int(0.95*(n-1))],'maks',v[-1])"
python -c "print('jumlah kelas',sum(int(l.split()[2]) for l in open('laporan_otomatis/dat/inferensi_kelas.dat') if l.strip()))"
```

| Besaran | Hitungan manual `.dat` | PDF | Cocok? |
|---|---|---|---|
| Diterima | 3.361 | 3.361 | ya |
| Ditolak | 0 | 0 | ya |
| Duplikat | 2 | 2 | ya |
| Baris latensi | 3.190 | 3.190 | ya |
| Median / p95 / maks latensi (ms) | 0,772 / 0,885 / 2,042 | 0,772 / 0,885 / 2,042 | ya |
| Jumlah inferensi per kelas | 3.190 | 3.190 | ya |

Berkas `penerimaan.dat` berisi 86 baris per menit. Berkas `ota_timeline.dat` berisi 45 baris yang
membentuk dua rangkaian unduh terpisah (sekitar detik 0–1.095 dan 1.095–1.916), sesuai dengan dua
kampanye OTA di I3 dan I4. Jumlah per kelas di `inferensi_kelas.dat` untuk tiap kelas lebih besar
atau sama dengan jumlah kelas yang sama di I2, sesuai karena periodenya mencakup I2.

## 4. Catatan

- Latensi di PDF (median 0,772 ms) lebih besar dari angka papan di laporan 5A (median 0,640 ms). Angka
  papan diukur 1.000 kali berturut-turut sebelum Wi-Fi nyala, sedangkan angka PDF berasal dari
  `latensi_inferensi_us` tiap pesan saat Wi-Fi dan MQTT aktif. Selisih ini wajar dan dua-duanya di bawah
  batas 10 ms.
- Jumlah total 3.190 baris inferensi mencakup I2 (2.082 baris), sesi setelah papan di-flash ulang, dan
  sesi I3/I4. Di luar I2, log serial papan tidak mencakup seluruh periode, jadi pencocokan terbit vs
  tersimpan untuk sisa periode tidak dilakukan.

## Kesimpulan

Rantai laporan 5C berjalan atas data nyata periode I2–I4 dan angkanya konsisten dengan dasbor, CSV, log
serial papan, dan berita acara I2/I3/I4. Hitungan manual atas keempat berkas `.dat` (bagian 3) cocok
dengan semua angka di PDF. I5 dinyatakan **LULUS**.

## Tanda tangan

| 5A Kelompok 1 | Tanda tangan | 5C Kelompok 3 | Tanda tangan |
|---|---|---|---|
| Revi Azizu Rohman (2042241029) | <img src="bukti_integrasi/ttd/ttd_revi_azizu_rohman.png" width="110" alt="ttd Revi"> | Ilham Zain Muttaqin (2042241003) | <img src="bukti_integrasi/ttd/ttd_ilham_zain_muttaqin.png" width="110" alt="ttd Ilham"> |
| Ahmadin Fatkhurahman (2042241015) | <img src="bukti_integrasi/ttd/ttd_ahmadin_fatkhurahman.png" width="110" alt="ttd Ahmadin"> | Ahmad Fauzi Abdul Razzaq (2042241017) | <img src="bukti_integrasi/ttd/ttd_ahmad_fauzi_abdul_razzaq.png" width="110" alt="ttd Ahmad Fauzi"> |
