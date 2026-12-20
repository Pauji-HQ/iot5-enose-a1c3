# Kartu Data D1 — Gas Sensor Array Under Flow Modulation

Dibangkitkan oleh `src/muat.py` pada 2026-12-09T15:05:41Z.
Angka pada K2–K6 adalah hasil hitungan sendiri dari berkas, bukan kutipan laman.

## K1. Identitas
| Butir | Isi |
|---|---|
| Nama resmi | Gas Sensor Array Under Flow Modulation |
| Tautan | https://archive.ics.uci.edu/dataset/308/gas+sensor+array+under+flow+modulation |
| DOI | 10.24432/C5BG7G |
| Lisensi | CC BY 4.0 |
| Donatur | A. Ziyatdinov, J. Fonollosa |
| Tanggal unduh | 2026-12-09 |
| Artikel asal | Ziyatdinov dkk., Sensors and Actuators B 206 (2015) 538–547 |

## K2. Berkas dan hash SHA-256
| Berkas | Ukuran (byte) | SHA-256 |
|---|---|---|
| `8f886bc0-gas_sensor_array_under_flow_modulation.zip` | 4,790,478 | `7b062960dbef1a9e8aefc62bc7dbac09bdadb8cbb40793cf2b8e122da1862f90` |
| `data/mentah/features.csv` | 206,294 | `2bb992aded17f698e84dc34c86dfdb17e7bdbae64ae7ef60d8c3eb47e494f7a7` |
| `data/mentah/rawdata.csv.gz` | 4,759,977 | `ed2aae124aa733fd475af0ede16431252103e15644fb43d519bb322800c3925d` |

Berkas fitur yang dipakai: `data/mentah/features.csv`.

## K3. Jumlah terbaca
- Baris (seri waktu): **58**
- Kolom total: 439 — kolom fitur: **432**, kolom non-fitur: 7
- Batch: 5

## K4. Kolom
- Non-fitur: `exp`, `batch`, `ace_conc`, `eth_conc`, `gas`, `lab`, `col`
- Masukan model: 432 kolom berpola `^S\d+_` (contoh: `S1_max`, `S2_max`, `S3_max`, `S4_max`, …)
- Target: `lab`
- Pengenal kelompok (satuan pembagian): `batch`
- Pengenal sampel: `exp`
- Satuan fitur: [ISI dari dokumentasi di dalam arsip — fitur diturunkan dari respons ternormalisasi (R(t)−R0)/R0 setelah penapisan; periksa README arsip]

## K5. Distribusi kelas
| label | jumlah_hitung | jumlah_laman |
|---|---|---|
| ace-0.1 | 6 | 6 |
| ace-0.1-eth-0.1 | 4 | 4 |
| ace-0.1-eth-0.3 | 5 | 5 |
| ace-0.1-eth-1 | 3 | 3 |
| ace-0.3 | 6 | 6 |
| ace-0.3-eth-0.1 | 5 | 5 |
| ace-1 | 3 | 3 |
| ace-1-eth-0.1 | 3 | 3 |
| air | 8 | 8 |
| eth-0.1 | 6 | 6 |
| eth-0.3 | 4 | 4 |
| eth-1 | 5 | 5 |

Kelas paling jarang: **ace-0.1-eth-1, ace-1, ace-1-eth-0.1** (3 sampel).

Sebaran kelas per batch (penting untuk membaca kelas yang absen pada lipatan uji):

| batch | ace-0.1 | ace-0.1-eth-0.1 | ace-0.1-eth-0.3 | ace-0.1-eth-1 | ace-0.3 | ace-0.3-eth-0.1 | ace-1 | ace-1-eth-0.1 | air | eth-0.1 | eth-0.3 | eth-1 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| day-1-morning | 2 | 1 | 1 | 0 | 3 | 2 | 1 | 0 | 3 | 2 | 2 | 2 |
| day-2-afternoon | 1 | 1 | 1 | 1 | 1 | 1 | 0 | 0 | 2 | 1 | 0 | 1 |
| day-2-morning | 1 | 1 | 1 | 0 | 0 | 1 | 1 | 0 | 2 | 1 | 1 | 1 |
| day-3-morning | 1 | 1 | 1 | 0 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| day-4-afternoon | 1 | 0 | 1 | 2 | 1 | 0 | 0 | 2 | 0 | 1 | 0 | 0 |

## K6. Nilai hilang dan baris dibuang
- Nilai hilang pada kolom fitur: 0
- Nilai tak hingga pada kolom fitur: 0
- Baris yang memuat nilai hilang: 0 (tidak dibuang otomatis; bila > 0, putuskan dan catat alasannya di sini)

## K7. Variabel pengelompokan
`batch`. Lima batch diambil pada empat hari berbeda; kondisi lingkungan hari pengambilan ikut tercetak
pada respons sensor. Membagi per baris akan menaruh sampel dari batch yang sama di sisi latih dan uji
(kebocoran kelompok). Karena itu satuan pembagian adalah batch utuh (Leave-One-Batch-Out / GroupKFold).

## K8. Selisih terhadap metadata laman UCI
- Tidak ada selisih pada jumlah seri, jumlah atribut fitur, jumlah batch, dan jumlah per kelas.
