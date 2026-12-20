// akses flash buat OTA: nulis ke slot berikutnya, pindah slot, tanda valid/invalid,
// sama catatan OTA (disimpan mentah di partisi nvs, partisi itu ga dipakai buat hal lain).
// logikanya (manifes, potongan, sha256) ada di logic.rs

use embedded_storage::{ReadStorage, Storage};
use esp_bootloader_esp_idf::ota::OtaImageState;
use esp_bootloader_esp_idf::ota_updater::OtaUpdater;
use esp_bootloader_esp_idf::partitions::{
    self, AppPartitionSubType, DataPartitionSubType, Error as PartError, PartitionType, PARTITION_TABLE_MAX_LEN,
};
use esp_storage::FlashStorage;

use crate::logic::{Catatan, FirmwareSink, UKURAN_CATATAN};

// kode slot yang disimpan di catatan: 0 = factory, 1 = ota_0 (A), 2 = ota_1 (B)
fn ke_kode(s: AppPartitionSubType) -> Option<u8> {
    match s {
        AppPartitionSubType::Factory => Some(0),
        AppPartitionSubType::Ota0 => Some(1),
        AppPartitionSubType::Ota1 => Some(2),
        _ => None,
    }
}

fn dari_kode(k: u8) -> Option<AppPartitionSubType> {
    match k {
        0 => Some(AppPartitionSubType::Factory),
        1 => Some(AppPartitionSubType::Ota0),
        2 => Some(AppPartitionSubType::Ota1),
        _ => None,
    }
}

// nama slot buat field slot_aktif
pub fn nama_kode(k: Option<u8>) -> &'static str {
    match k {
        Some(0) => "factory",
        Some(1) => "A",
        Some(2) => "B",
        _ => "tidak_diketahui",
    }
}

pub struct Penyimpanan {
    flash: FlashStorage<'static>,
    pt: [u8; PARTITION_TABLE_MAX_LEN],
}

impl Penyimpanan {
    pub fn new(flash: esp_hal::peripherals::FLASH<'static>) -> Self {
        Self { flash: FlashStorage::new(flash), pt: [0; PARTITION_TABLE_MAX_LEN] }
    }

    // OtaUpdater dibikin tiap kali dipakai (baca tabel partisi lagi, cepet),
    // biar flash-nya bisa dipakai juga buat catatan
    fn updater(&mut self) -> Result<OtaUpdater<'_, FlashStorage<'static>>, PartError> {
        OtaUpdater::new(&mut self.flash, &mut self.pt)
    }

    // false = tabel partisi ga punya otadata + 2 slot ota (belum di-flash pakai partisi.csv)
    pub fn ada_ota(&mut self) -> bool {
        self.updater().is_ok()
    }

    // slot yang lagi jalan (dibaca dari MMU, bukan dari otadata)
    pub fn slot_boot(&mut self) -> Option<u8> {
        let pt = partitions::read_partition_table(&mut self.flash, &mut self.pt).ok()?;
        match pt.booted_partition().ok()??.partition_type() {
            PartitionType::App(s) => ke_kode(s),
            _ => None,
        }
    }

    // slot yang bakal ditulis OTA
    pub fn slot_berikut(&mut self) -> Option<u8> {
        let mut u = self.updater().ok()?;
        let (_, s) = u.next_partition().ok()?;
        ke_kode(s)
    }

    // pindah ke slot yang baru ditulis, state New (= belum dikonfirmasi)
    pub fn aktifkan_berikut(&mut self) -> bool {
        let Ok(mut u) = self.updater() else { return false };
        u.activate_next_partition().is_ok() && u.set_current_ota_state(OtaImageState::New).is_ok()
    }

    // balik ke slot tertentu (dipakai pas rollback). factory = otadata dihapus
    pub fn pilih_slot(&mut self, kode: u8) -> bool {
        let Some(s) = dari_kode(kode) else { return false };
        let Ok(mut u) = self.updater() else { return false };
        let Ok(mut d) = u.ota_data() else { return false };
        d.set_current_app_partition(s).is_ok()
    }

    pub fn tandai(&mut self, valid: bool) {
        if let Ok(mut u) = self.updater() {
            let st = if valid { OtaImageState::Valid } else { OtaImageState::Invalid };
            let _ = u.set_current_ota_state(st);
        }
    }

    fn baca_nvs(&mut self, buf: &mut [u8; UKURAN_CATATAN]) -> bool {
        let Ok(pt) = partitions::read_partition_table(&mut self.flash, &mut self.pt) else { return false };
        let Ok(Some(p)) = pt.find_partition(PartitionType::Data(DataPartitionSubType::Nvs)) else { return false };
        p.as_embedded_storage(&mut self.flash).read(0, buf).is_ok()
    }

    fn tulis_nvs(&mut self, buf: &[u8; UKURAN_CATATAN]) -> bool {
        let Ok(pt) = partitions::read_partition_table(&mut self.flash, &mut self.pt) else { return false };
        let Ok(Some(p)) = pt.find_partition(PartitionType::Data(DataPartitionSubType::Nvs)) else { return false };
        p.as_embedded_storage(&mut self.flash).write(0, buf).is_ok()
    }

    pub fn baca_catatan(&mut self) -> Option<Catatan> {
        let mut b = [0u8; UKURAN_CATATAN];
        if !self.baca_nvs(&mut b) {
            return None;
        }
        Catatan::baca(&b)
    }

    pub fn tulis_catatan(&mut self, c: &Catatan) -> bool {
        self.tulis_nvs(&c.simpan())
    }

    pub fn hapus_catatan(&mut self) -> bool {
        self.tulis_nvs(&[0xFF; UKURAN_CATATAN])
    }
}

// FirmwareSink = slot OTA berikutnya
impl FirmwareSink for Penyimpanan {
    fn capacity(&mut self) -> u32 {
        let Ok(mut u) = self.updater() else { return 0 };
        u.next_partition().map(|(r, _)| r.partition_size() as u32).unwrap_or(0)
    }

    fn write_at(&mut self, offset: u32, data: &[u8]) -> bool {
        let Ok(mut u) = self.updater() else { return false };
        let Ok((mut r, _)) = u.next_partition() else { return false };
        r.write(offset, data).is_ok()
    }

    fn read_at(&mut self, offset: u32, buf: &mut [u8]) -> bool {
        let Ok(mut u) = self.updater() else { return false };
        let Ok((mut r, _)) = u.next_partition() else { return false };
        r.read(offset, buf).is_ok()
    }
}
