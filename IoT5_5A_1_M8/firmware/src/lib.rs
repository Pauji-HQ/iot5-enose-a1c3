#![no_std]
// firmware 5A kel 1 (P1, dataset D1)
// modul: akuisisi, inferensi, telemetri (wifi + mqtt), ota

pub mod ads1115;
pub mod akuisisi;
pub mod config;
pub mod inferensi;
pub mod logic;
pub mod model;
pub mod muatan;
pub mod ota;
pub mod pengaturan;
pub mod replay_d1;
pub mod telemetri;
pub mod vektor_acuan;
