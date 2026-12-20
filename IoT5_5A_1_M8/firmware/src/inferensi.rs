// inferensi model di ESP32.
// sengaja ga manggil wifi / akuisisi, jadi bisa dites di laptop juga (tools/uji_host).
// cuma pakai core + libm, aman buat no_std.
//
// urutan hitungnya HARUS sama kayak inferensi_referensi() di tools/ekspor_bobot.py:
//   z[j]     = (x[j] - RERATA[j]) * SKALA_INV[j]
//   acc[k]   = jumlah (BOBOT_Q[k][j] as f32) * z[j], urut dari j = 0
//   logit[k] = acc[k] * BOBOT_SKALA + BIAS[k]
//   skor     = softmax(logit)

use crate::model::{BIAS, BOBOT_Q, BOBOT_SKALA, FITUR_RERATA, FITUR_SKALA_INV, JUMLAH_FITUR, JUMLAH_KELAS};

#[derive(Clone, Copy, Debug)]
pub struct Keluaran {
    // peluang tiap kelas, urutannya ikut model::LABEL
    pub skor: [f32; JUMLAH_KELAS],
    // nomor kelas yang skornya paling besar
    pub label_idx: u8,
}

// memori kerja: z (432x4 byte) + logit (12x4) + skor (12x4), semua di stack
pub fn inferensi(x: &[f32; JUMLAH_FITUR]) -> Keluaran {
    let mut z = [0.0f32; JUMLAH_FITUR];
    for j in 0..JUMLAH_FITUR {
        z[j] = (x[j] - FITUR_RERATA[j]) * FITUR_SKALA_INV[j];
    }

    let mut logit = [0.0f32; JUMLAH_KELAS];
    for k in 0..JUMLAH_KELAS {
        let baris = &BOBOT_Q[k];
        let mut acc = 0.0f32;
        for j in 0..JUMLAH_FITUR {
            acc += (baris[j] as f32) * z[j];
        }
        logit[k] = acc * BOBOT_SKALA + BIAS[k];
    }

    // dikurangi nilai max dulu biar exp ga overflow
    let mut maks = logit[0];
    for k in 1..JUMLAH_KELAS {
        if logit[k] > maks {
            maks = logit[k];
        }
    }
    let mut skor = [0.0f32; JUMLAH_KELAS];
    let mut jumlah = 0.0f32;
    for k in 0..JUMLAH_KELAS {
        skor[k] = libm::expf(logit[k] - maks);
        jumlah += skor[k];
    }
    let mut label_idx = 0u8;
    for k in 0..JUMLAH_KELAS {
        skor[k] /= jumlah;
        if skor[k] > skor[label_idx as usize] {
            label_idx = k as u8;
        }
    }
    Keluaran { skor, label_idx }
}

// hasil uji vektor acuan (dipakai di firmware & uji_host)
pub struct RingkasanUji {
    pub selisih_maks: f32,
    pub selisih_rerata: f32,
    pub beda_label: u32,
    pub jumlah: u32,
}

// jalankan semua vektor acuan. tiap vektor manggil `cetak` dengan
// (nomor, label_python, label_papan, selisih_maks) buat dicetak jadi baris CSV
pub fn jalankan_uji_acuan<C: FnMut(usize, u8, u8, f32)>(mut cetak: C) -> RingkasanUji {
    use crate::vektor_acuan::{JUMLAH_VEKTOR, KELUARAN_ACUAN, LABEL_ACUAN_IDX, VEKTOR_UJI};
    let mut selisih_maks = 0.0f32;
    let mut total = 0.0f32;
    let mut beda_label = 0u32;
    for i in 0..JUMLAH_VEKTOR {
        let k = inferensi(&VEKTOR_UJI[i]);
        let mut s_i = 0.0f32;
        for c in 0..JUMLAH_KELAS {
            let d = libm::fabsf(k.skor[c] - KELUARAN_ACUAN[i][c]);
            if d > s_i {
                s_i = d;
            }
        }
        if s_i > selisih_maks {
            selisih_maks = s_i;
        }
        total += s_i;
        if k.label_idx != LABEL_ACUAN_IDX[i] {
            beda_label += 1;
        }
        cetak(i, LABEL_ACUAN_IDX[i], k.label_idx, s_i);
    }
    RingkasanUji {
        selisih_maks,
        selisih_rerata: total / JUMLAH_VEKTOR as f32,
        beda_label,
        jumlah: JUMLAH_VEKTOR as u32,
    }
}
