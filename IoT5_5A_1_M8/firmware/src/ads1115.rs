// driver ADS1115 simpel: single-shot 1 channel, GAIN_ONE (+-4.096 V), 860 SPS
// setting-nya disamain sama sketch arduino: setGain(GAIN_ONE),
// setDataRate(RATE_ADS1115_860SPS), readADC_SingleEnded(0)

use embedded_hal::i2c::I2c;

// alamat default (pin ADDR ke GND)
pub const DEFAULT_ADDRESS: u8 = 0x48;

const REG_CONVERSION: u8 = 0x00;
const REG_CONFIG: u8 = 0x01;

// bit OS: ditulis 1 = mulai, dibaca 1 = udah selesai
const OS: u16 = 1 << 15;

#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    // error di I2C
    I2c(E),
    // kelamaan, konversi ga selesai-selesai
    Timeout,
    // channel cuma 0-3
    BadChannel,
}

pub struct Ads1115<I2C> {
    i2c: I2C,
    address: u8,
}

impl<I2C: I2c> Ads1115<I2C> {
    pub fn new(i2c: I2C, address: u8) -> Self {
        Self { i2c, address }
    }

    // balikin bus I2C-nya
    pub fn release(self) -> I2C {
        self.i2c
    }

    // nilai register config buat single-shot di channel tsb
    pub const fn config_word(channel: u8) -> u16 {
        // MUX 100+ch (AINx vs GND), PGA 001 (+-4.096V), MODE 1 (single-shot),
        // DR 111 (860 SPS), komparator mati (QUE 11)
        OS | ((0b100 | channel as u16) << 12) | (0b001 << 9) | (1 << 8) | (0b111 << 5) | 0b11
    }

    // mulai konversi, tunggu selesai, balikin nilai mentah. delay_us dipanggil tiap polling
    pub fn read_single_ended(
        &mut self,
        channel: u8,
        mut delay_us: impl FnMut(u32),
    ) -> Result<i16, Error<I2C::Error>> {
        if channel > 3 {
            return Err(Error::BadChannel);
        }
        let cfg = Self::config_word(channel).to_be_bytes();
        self.i2c
            .write(self.address, &[REG_CONFIG, cfg[0], cfg[1]])
            .map_err(Error::I2c)?;

        // 860 SPS = sekitar 1,2 ms sekali konversi, nunggu max ~20 ms
        let mut done = false;
        for _ in 0..40 {
            delay_us(500);
            let mut buf = [0u8; 2];
            self.i2c
                .write_read(self.address, &[REG_CONFIG], &mut buf)
                .map_err(Error::I2c)?;
            if u16::from_be_bytes(buf) & OS != 0 {
                done = true;
                break;
            }
        }
        if !done {
            return Err(Error::Timeout);
        }

        let mut buf = [0u8; 2];
        self.i2c
            .write_read(self.address, &[REG_CONVERSION], &mut buf)
            .map_err(Error::I2c)?;
        Ok(i16::from_be_bytes(buf))
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use embedded_hal::i2c::{ErrorKind, ErrorType, Operation};
    use std::vec::Vec;

    // I2C palsu buat tes
    struct FakeI2c {
        writes: Vec<Vec<u8>>,
        config_reads: usize,
        ready_after: usize,
        conversion: i16,
    }

    impl ErrorType for FakeI2c {
        type Error = ErrorKind;
    }

    impl I2c for FakeI2c {
        fn transaction(
            &mut self,
            _address: u8,
            operations: &mut [Operation<'_>],
        ) -> Result<(), Self::Error> {
            let mut last_reg = 0xFF;
            for op in operations.iter_mut() {
                match op {
                    Operation::Write(w) => {
                        self.writes.push(w.to_vec());
                        last_reg = w[0];
                    }
                    Operation::Read(r) => {
                        let val = if last_reg == REG_CONFIG {
                            self.config_reads += 1;
                            if self.config_reads > self.ready_after { OS } else { 0 }
                        } else {
                            self.conversion as u16
                        };
                        r.copy_from_slice(&val.to_be_bytes());
                    }
                }
            }
            Ok(())
        }
    }

    #[test]
    fn config_word_matches_arduino_gain1_860sps_ch0() {
        // dicocokin sama library adafruit, hasilnya harus 0xC3E3
        assert_eq!(Ads1115::<FakeI2c>::config_word(0), 0xC3E3);
        assert_eq!(Ads1115::<FakeI2c>::config_word(1), 0xD3E3);
    }

    #[test]
    fn reads_conversion_after_ready() {
        let fake = FakeI2c { writes: Vec::new(), config_reads: 0, ready_after: 2, conversion: 13_200 };
        let mut ads = Ads1115::new(fake, DEFAULT_ADDRESS);
        let mut waited = 0u32;
        let v = ads.read_single_ended(0, |us| waited += us).unwrap();
        assert_eq!(v, 13_200);
        assert!(waited >= 1000);
        let i2c = ads.release();
        assert_eq!(i2c.writes[0], std::vec![REG_CONFIG, 0xC3, 0xE3]);
    }

    #[test]
    fn negative_counts_are_signed() {
        let fake = FakeI2c { writes: Vec::new(), config_reads: 0, ready_after: 0, conversion: -42 };
        let mut ads = Ads1115::new(fake, DEFAULT_ADDRESS);
        assert_eq!(ads.read_single_ended(0, |_| {}).unwrap(), -42);
    }

    #[test]
    fn timeout_and_bad_channel() {
        let fake = FakeI2c { writes: Vec::new(), config_reads: 0, ready_after: usize::MAX, conversion: 0 };
        let mut ads = Ads1115::new(fake, DEFAULT_ADDRESS);
        assert_eq!(ads.read_single_ended(0, |_| {}), Err(Error::Timeout));
        assert_eq!(ads.read_single_ended(4, |_| {}), Err(Error::BadChannel));
    }
}
