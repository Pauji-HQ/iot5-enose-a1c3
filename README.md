# Integrated IoT System for Gas Sensor Inference (E-Nose)

<p align="center">
  <img src="https://img.shields.io/badge/Built%20With-Rust-orange?style=for-the-badge&logo=rust&logoColor=white" alt="Rust"/>
  <img src="https://img.shields.io/badge/Powered%20By-ESP32--S3%20no--std-77b800?style=for-the-badge&logo=espressif&logoColor=white" alt="ESP32-S3"/>
  <img src="https://img.shields.io/badge/Protocol-MQTT%205.0%20TLS-800080?style=for-the-badge&logo=mqtt&logoColor=white" alt="MQTT"/>
  <img src="https://img.shields.io/badge/Storage-SQLite%20WAL-003B57?style=for-the-badge&logo=sqlite&logoColor=white" alt="SQLite"/>
  <img src="https://img.shields.io/badge/Reporting-LaTeX%20%2B%20gnuplot-008080?style=for-the-badge" alt="LaTeX"/>
</p>

<p align="center">
  <b>Collaborative Project: Class 5A (Group 1) & Class 5C (Group 3)</b>
</p>

**Course:** IoT Technology (Fall Semester 2026/2027)  
**Department:** Instrumentation Engineering, Vocational Faculty, Institut Teknologi Sepuluh Nopember (ITS), Surabaya, Indonesia  
**Target Hardware:** ESP32-S3 (Device ID: `g01-b01`, Tenant: `a1-c3`)  
**Dataset:** UCI Gas Sensor Array Under Flow Modulation (Dataset D1, 12 Gas Classes)  
**Communication:** MQTT 5.0 over TLS via HiveMQ Cloud (Port 8883)  

---

## 1. Cross-Class Collaborative Architecture

This repository hosts the complete end-to-end source code and technical documentation for a collaborative IoT project executed by two specialized teams:

* **Class 5A — Group 1 (Edge, TinyML, and Embedded Rust):**
  * **Team Members:** Revi Azizu Rohman (ID: 2042241029) and Ahmadin Fatkhurahman (ID: 2042241015)
  * **Responsibilities:** Dataset D1 exploration, Python-based training using Linear Discriminant Analysis with covariance shrinkage (LDA-shrinkage), int8 quantization, bare-metal `no_std` firmware on ESP32-S3, replay and live sensor acquisition, MQTT telemetry publishing over TLS, and OTA update client supporting 10 finite-state machine states with dual-slot (A/B) rollback safety.
  * **Directory:** [`IoT5_5A_1_M8/`](./IoT5_5A_1_M8/)

* **Class 5C — Group 3 (Platform, Storage, OTA Server, and Automated Reporting):**
  * **Team Members:** Ilham Zain Muttaqin (ID: 2042241003) and Ahmad Fauzi Abdul Razzaq (ID: 2042241017)
  * **Responsibilities:** MQTT ingestion over TLS, declarative JSON schema validation (`jsonschema`), dead-letter queue persistence, database-level deduplication via SQLite WAL mode, native desktop operational dashboard (`egui`), OTA update server (1024-byte base64 chunking, SHA-256 verification, and campaign orchestration), and reproducible PDF report generator using `gnuplot` and LaTeX (`jalankan.sh`).
  * **Directory:** [`IoT5_5C_3_M8/`](./IoT5_5C_3_M8/)

---

## 2. Technical Contracts

Both sides were decoupled and coordinated through two formal technical contracts frozen at Milestone M2:
* **MQTT Topic and Payload Contract v1.0:** [`kontrak_mqtt_v1.0.md`](./IoT5_5C_3_M8/kontrak/kontrak_mqtt_v1.0.md) (Topic namespace: `iot5/a1-c3/g01-b01/...`)
* **OTA Manifest and Chunking Protocol v1.0:** [`kontrak_ota_v1.0.md`](./IoT5_5C_3_M8/kontrak/kontrak_ota_v1.0.md) (1024 B chunks, rate control, ACK synchronization, 10-state lifecycle)

---

## 3. End-to-End Integration Milestones (I1 through I6)

All six integration stages were executed on December 18, 2026, and validated across both teams.

### Stage I1: Contract Verification and Payload Ingestion
SHA-256 hashes of contract specifications were computed independently and verified identical. Initial telemetry packets were received and validated with zero schema violations.

<p align="center">
  <img src="./IoT5_5C_3_M8/dok/gbr_bukti/I1_hash_kontrak_5C.jpg" width="48%" alt="I1 Contract Hash Check 5C"/>
  <img src="./IoT5_5A_1_M8/kontrak/bukti_integrasi/I1_serial_tersambung.png" width="48%" alt="I1 Serial Connection 5A"/>
</p>

---

### Stage I2: 35-Minute Continuous Telemetry Session
The ESP32-S3 published 2,082 `telemetry/inference` messages continuously over approximately 35 minutes. Exactly 2,082 inference rows were persisted into SQLite on the platform side (zero message loss, zero schema rejections). Label distributions for all 12 classes matched 100%.

<p align="center">
  <img src="./IoT5_5C_3_M8/dok/gbr_bukti/I2_dasbor_5C_akhir.jpg" width="95%" alt="I2 Continuous Telemetry Dashboard"/>
</p>

---

### Stage I3: Successful Over-The-Air (OTA) Firmware Update
Binary `fw_1.0.1.bin` (1,256,704 bytes, 1,228 base64 chunks) was transmitted via MQTT. The device reconstructed the binary in passive slot A, verified the full SHA-256 hash, executed self-tests successfully, and reported `CONFIRMED`.

<p align="center">
  <img src="./IoT5_5C_3_M8/dok/gbr_bukti/I3_ota_5C_confirmed.png" width="95%" alt="I3 OTA Campaign Confirmed"/>
</p>

---

### Stage I4: Verification of Automated Rollback Mechanism
To evaluate fault recovery, test binary `fw_1.0.2_gagal.bin` was flashed with an enforced self-test failure flag. The board detected the failure upon reboot, invalidated slot B, reverted back to slot A (v1.0.1), and reported `ROLLED_BACK`.

<p align="center">
  <img src="./IoT5_5C_3_M8/dok/gbr_bukti/I4_ota_5C_rolled_back.jpg" width="95%" alt="I4 OTA Self-Test Failure and Rollback"/>
</p>

---

### Stage I6: Resilience, Fault Tolerance, and Lost Contact Alarm
During network disruption, the board automatically reconnected in less than 1 minute. When USB power was disconnected, broker Last Will and Testament (LWT) triggered the `Hilang Kontak` alarm in the dashboard after 90 seconds.

<p align="center">
  <img src="./IoT5_5C_3_M8/dok/gbr_bukti/I6_dasbor_5C_papan_dicabut.jpg" width="95%" alt="I6 Lost Contact Alarm in Dashboard"/>
</p>

---

## 4. Repository Structure

```text
.
├── IoT5_5A_1_M8/            # Class 5A Deliverables (Edge, Rust Firmware, TinyML)
│   ├── data/                # Dataset D1 cards and SHA-256 checksums
│   ├── dok/                 # Class 5A final academic report (LaTeX, PDF, gnuplot)
│   ├── firmware/            # Rust no_std firmware for ESP32-S3
│   ├── hasil/               # Training metrics, serial logs, and weight binaries
│   ├── kontrak/             # Technical contracts and integration minutes I1-I6
│   ├── src/                 # Python scripts for data loading and model training
│   ├── tools/               # Weight export tools and host test harness
│   └── README.md            # Class 5A technical documentation
│
├── IoT5_5C_3_M8/            # Class 5C Deliverables (Platform, Dashboard, Reporting)
│   ├── dok/                 # Class 5C final academic report (LaTeX, PDF, UI evidence)
│   ├── hasil/               # Test matrix evidence (dead letter sample, dedup log, stats)
│   ├── kontrak/             # Technical contracts and integration minutes I1-I6
│   ├── laporan_otomatis/    # Automated reporting pipeline (jalankan.sh, SQL, gnuplot, LaTeX)
│   ├── platform/            # Native Rust egui desktop dashboard, SQLite, JSON schemas
│   ├── uji_5c.sh            # Automated verification test script for 5C platform
│   └── README.md            # Class 5C technical documentation
│
└── README.md                # Overarching collaborative repository documentation
```

---

## 5. Security and Zero-Credential Policy

This repository adheres to strict security standards. No passwords, private keys, API tokens, or broker credentials are committed. All secrets are loaded at runtime from local configuration files (`rahasia.toml` for 5C and `firmware/src/config.rs` for 5A) that are excluded via `.gitignore`. Templates with empty values (`rahasia.example.toml`) are provided for reference. Automated secret scanning verified zero credential leaks (`STATUS T-SEC-04: LULUS`).
