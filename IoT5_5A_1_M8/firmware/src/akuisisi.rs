// sumber data: replay (data D1 dari flash) atau live (baca ADS1115).
// I2C cuma dipakai di sini.

use esp_hal::Blocking;
use esp_hal::delay::Delay;
use esp_hal::i2c::master::I2c;

use crate::ads1115::{Ads1115, Error as AdsError};
use crate::model::JUMLAH_FITUR;
use crate::pengaturan::{ADS_ADDRESS, ADS_CHANNEL, REPLAY_HANYA_UJI};
use crate::replay_d1::{JUMLAH_REPLAY, REPLAY_LABEL_IDX, REPLAY_SUMBER, REPLAY_UJI, REPLAY_X};

// volt per bit ADS1115 di GAIN_ONE (+-4,096 V)
pub const VOLT_PER_LSB: f32 = 0.000_125;

// 1 data replay
pub struct Cuplikan {
    pub x: &'static [f32; JUMLAH_FITUR],
    pub label_acuan: u8,
    pub sumber: &'static str,
    pub uji: bool,
}

// muter data D1 di flash gantian terus
pub struct Replay {
    idx: usize,
}

impl Replay {
    pub const fn new() -> Self {
        Self { idx: 0 }
    }

    // ambil data berikutnya. kalau REPLAY_HANYA_UJI, data latih di-skip
    pub fn berikut(&mut self) -> Cuplikan {
        loop {
            let i = self.idx;
            self.idx = (self.idx + 1) % JUMLAH_REPLAY;
            if REPLAY_HANYA_UJI && !REPLAY_UJI[i] {
                continue;
            }
            return Cuplikan { x: &REPLAY_X[i], label_acuan: REPLAY_LABEL_IDX[i], sumber: REPLAY_SUMBER[i], uji: REPLAY_UJI[i] };
        }
    }
}

impl Default for Replay {
    fn default() -> Self {
        Self::new()
    }
}

// baca 1 kanal ADS1115 (mode live)
pub struct Live {
    ads: Ads1115<I2c<'static, Blocking>>,
    delay: Delay,
}

impl Live {
    pub fn new(i2c: I2c<'static, Blocking>) -> Self {
        Self { ads: Ads1115::new(i2c, ADS_ADDRESS), delay: Delay::new() }
    }

    // hasilnya (nilai mentah, volt) atau pesan error
    pub fn baca(&mut self) -> Result<(i16, f32), &'static str> {
        let delay = self.delay;
        let n = self
            .ads
            .read_single_ended(ADS_CHANNEL, |us| delay.delay_micros(us))
            .map_err(|e| match e {
                AdsError::I2c(_) => "ads1115_i2c",
                AdsError::Timeout => "ads1115_timeout",
                AdsError::BadChannel => "ads1115_bad_channel",
            })?;
        Ok((n, n as f32 * VOLT_PER_LSB))
    }
}
