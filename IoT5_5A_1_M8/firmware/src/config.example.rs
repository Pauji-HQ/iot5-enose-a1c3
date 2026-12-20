// contoh config. copy jadi src/config.rs terus isi sendiri.
// config.rs udah di .gitignore, JANGAN di-commit / di-screenshot.
// file contoh ini sengaja dikosongin.

use core::ffi::CStr;

// wifi harus 2.4 GHz, ESP32-S3 ga bisa 5 GHz
pub const WIFI_SSID: &str = "";
pub const WIFI_PASS: &str = "";

// host HiveMQ. pakai c-string soalnya dipakai juga buat nama server TLS
pub const MQTT_HOST: &CStr = c"";
pub const MQTT_PORT: u16 = 8883;
// client id mqtt, ga boleh sama dengan yang lain
pub const MQTT_CLIENT_ID: &str = "iot5-g01-b01";
// akun mqtt buat papan (hardware_side)
pub const MQTT_USER: &str = "";
pub const MQTT_PASS: &str = "";
