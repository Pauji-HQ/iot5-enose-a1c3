# Integrated IoT E-Nose System

<p align="center">
  <img src="https://img.shields.io/badge/Language-Rust-orange?style=flat-square&logo=rust" alt="Rust"/>
  <img src="https://img.shields.io/badge/Hardware-ESP32--S3-green?style=flat-square&logo=espressif" alt="ESP32-S3"/>
  <img src="https://img.shields.io/badge/Protocol-MQTT%205.0%20TLS-purple?style=flat-square&logo=mqtt" alt="MQTT"/>
  <img src="https://img.shields.io/badge/Database-SQLite%20WAL-blue?style=flat-square&logo=sqlite" alt="SQLite"/>
  <img src="https://img.shields.io/badge/GUI-egui-darkblue?style=flat-square" alt="egui"/>
  <img src="https://img.shields.io/badge/Reports-LaTeX%20%2B%20gnuplot-teal?style=flat-square" alt="LaTeX"/>
  <img src="https://img.shields.io/badge/Final%20Report-35%20Pages%20PDF-success?style=flat-square" alt="Report"/>
</p>

An end-to-end electronic nose (e-nose) system built in **Rust** for real-time 12-class gas classification. The project combines bare-metal TinyML inference on an ESP32-S3 with a native desktop monitoring platform (`egui`), featuring live MQTT telemetry over TLS, fail-safe dual-slot A/B OTA updates with automated rollback, and a reproducible reporting pipeline powered by `gnuplot` and LaTeX.

Trained on the benchmark **UCI Gas Sensor Array Under Flow Modulation** dataset (Dataset D1).

> **Academic Context:** Coursework project for IoT Technology (Odd Semester 2026/2027), Department of Instrumentation Engineering, Institut Teknologi Sepuluh Nopember (ITS), developed jointly by **Class 5A (Group 1)** and **Class 5C (Group 3)**.

---

## Final Consolidated Report

The complete, unabridged 35-page joint final report is available in the repository root:
* **PDF Document:** [`laporan_gabungan.pdf`](./laporan_gabungan.pdf)
* **LaTeX Source & Assets:** [`laporan_gabungan/`](./laporan_gabungan/) (compilable via `pdflatex` + `bibtex`)

---

## Team Collaboration

| Class & Role | Members | Core Responsibilities & Stack | Directory |
| :--- | :--- | :--- | :--- |
| **Class 5A (Group 1)**<br>Edge & TinyML | Revi Azizu Rohman (2042241029)<br>Ahmadin Fatkhurahman (2042241015) | • Dataset D1 training (Python LDA-shrinkage)<br>• int8 model quantization<br>• ESP32-S3 bare-metal firmware (`no_std` Rust)<br>• MQTT publisher & dual-slot OTA client with rollback | [`IoT5_5A_1_M8/`](./IoT5_5A_1_M8/) |
| **Class 5C (Group 3)**<br>Platform & Reporting | Ahmad Fauzi Abdul Razzaq (2042241017)<br>Ilham Zain Muttaqin (2042241003) | • MQTT ingestion & JSON schema validation<br>• Message deduplication & dead-letter queue (SQLite WAL)<br>• Native desktop monitoring dashboard (`egui`)<br>• OTA server, GUI report generator & automated LaTeX reporting | [`IoT5_5C_3_M8/`](./IoT5_5C_3_M8/) |

---

## Shared Technical Contracts

Both classes are coordinated through two versioned contracts frozen at Milestone M2:

| Contract | File | Topic / Scope | Key Specifications |
| :--- | :--- | :--- | :--- |
| **Telemetry Contract v1.0** | [`kontrak_mqtt_v1.0.md`](./IoT5_5C_3_M8/kontrak/kontrak_mqtt_v1.0.md) | `iot5/a1-c3/g01-b01/...` | JSON payload, schema validation, QoS 1, LWT status |
| **OTA Protocol Contract v1.0** | [`kontrak_ota_v1.0.md`](./IoT5_5C_3_M8/kontrak/kontrak_ota_v1.0.md) | `.../ota/offer`, `.../ota/chunk` | 1024 B chunks, base64, per-chunk ACK, dual-slot A/B rollback |

---

## Integration Test Results (I1 through I6)

All joint integration milestones were carried out on December 18, 2026, using HiveMQ Cloud (TLS port 8883) with device ID `g01-b01`:

### I1: Contract Verification
Both groups verified identical SHA-256 checksums across repositories before starting integration. Initial telemetry packets were parsed by the platform without schema rejections.

| Contract File | Class 5A Checksum | Class 5C Checksum | Status |
| :--- | :--- | :--- | :--- |
| `kontrak_mqtt_v1.0.md` | `a9e381dfdc8dbc3965...` | `a9e381dfdc8dbc3965...` | Matched |
| `kontrak_ota_v1.0.md` | `91fc5e8ed188fa3560...` | `91fc5e8ed188fa3560...` | Matched |

<p align="center">
  <img src="./IoT5_5C_3_M8/dok/gbr_bukti/I1_hash_kontrak_5C.jpg" width="80%" alt="I1 Contract Verification Hash Check"/>
</p>

### I2: Continuous Telemetry (35 Minutes)
ESP32-S3 streamed telemetry continuously for approximately 35 minutes. Exactly 2,082 inference messages were published and 2,082 were saved into SQLite (zero message loss, zero schema rejections).

<p align="center">
  <img src="./IoT5_5C_3_M8/dok/gbr_bukti/I2_dasbor_5C_akhir.jpg" width="95%" alt="I2 Dashboard Status"/>
</p>

### I3: Successful OTA Campaign
Firmware `fw_1.0.1.bin` (1.25 MB, 1,228 chunks) was pushed via MQTT. The board downloaded all chunks, validated the SHA-256 checksum, passed self-tests, and reported `CONFIRMED`.

<p align="center">
  <img src="./IoT5_5C_3_M8/dok/gbr_bukti/I3_ota_5C_confirmed.png" width="95%" alt="I3 OTA Confirmed"/>
</p>

### I4: OTA Self-Test Failure and Rollback
A test firmware (`fw_1.0.2_gagal.bin`) with an intentional self-test failure was pushed. Upon boot, the board detected the failed self-test, invalidated slot B, rolled back to slot A (`v1.0.1`), and reported `ROLLED_BACK`.

<p align="center">
  <img src="./IoT5_5C_3_M8/dok/gbr_bukti/I4_ota_5C_rolled_back.jpg" width="95%" alt="I4 OTA Rollback"/>
</p>

### I6: Fault Tolerance and Recovery
* **Network cut:** ESP32-S3 reconnected automatically in under 1 minute once Wi-Fi was restored.
* **Power cut:** Last Will and Testament (LWT) triggered the `Hilang Kontak` warning in the dashboard after 90 seconds.
* **Platform restart:** 116 messages were lost while the platform app was closed due to non-persistent MQTT sessions (documented openly as a system limitation).

<p align="center">
  <img src="./IoT5_5C_3_M8/dok/gbr_bukti/I6_dasbor_5C_papan_dicabut.jpg" width="95%" alt="I6 Power Cut Alarm"/>
</p>

### Additional Feature: In-App Automated Report Generator
The desktop GUI includes a dedicated **Laporan Otomatis** tab that synchronizes SQLite WAL transactions, automatically extracts dataset date bounds via `Semua Data (DB)`, executes `jalankan.sh` asynchronously, compiles both periodic and final LaTeX documents, and provides one-click PDF inspection buttons.

<p align="center">
  <img src="./IoT5_5C_3_M8/dok/gbr_bukti/Tambahan_Otomasi_laporan.png" width="95%" alt="In-App Automated Report Generator"/>
</p>

---

## Repository Structure

```text
.
├── IoT5_5A_1_M8/        # Class 5A workspace (Firmware Rust no_std, Python training, D1 dataset)
│   ├── data/            # Dataset D1 cards and SHA-256 checksums
│   ├── dok/             # Academic report (LaTeX source, PDF, gnuplot scripts)
│   ├── firmware/        # ESP32-S3 firmware in bare-metal Rust
│   ├── hasil/           # Training metrics, serial logs, and exported weights
│   ├── kontrak/         # Shared contracts and integration minutes (I1-I6)
│   └── README.md        # Technical documentation for 5A
│
├── IoT5_5C_3_M8/        # Class 5C workspace (egui platform, SQLite, OTA server, reporting)
│   ├── dok/             # Academic report (LaTeX source, PDF, screenshots)
│   ├── hasil/           # Test evidence (dead-letter samples, dedup logs, stats)
│   ├── kontrak/         # Shared contracts and integration minutes (I1-I6)
│   ├── laporan_otomatis/# Bash script, SQL queries, gnuplot, and LaTeX templates
│   ├── platform/        # Desktop monitoring app in Rust (egui)
│   ├── uji_5c.sh        # Automated test verification script
│   └── README.md        # Technical documentation for 5C
│
├── laporan_gabungan/    # Unified joint final academic report (Classes 5A & 5C)
│   ├── gbr_5a/          # Gnuplot vectors and figures from Class 5A
│   ├── gbr_5c/          # Gnuplot vectors and figures from Class 5C
│   ├── gbr_bukti/       # Interface and terminal screenshots
│   ├── ttd/             # Digital signatures of all 4 team members
│   ├── lampiran_ba.tex  # Full integration minutes documentation (I1-I6)
│   ├── laporan_gabungan.tex # Master LaTeX document
│   ├── referensi.bib    # Consolidated bibliography
│   └── nilai_5a.tex     # Injected benchmark metrics
│
├── laporan_gabungan.pdf # Final compiled 35-page collaborative report
└── README.md            # Overarching project documentation (this file)
```

---

## Quickstart

### Class 5A (Edge / ESP32-S3)
```bash
cd IoT5_5A_1_M8

# Set up local Wi-Fi and MQTT credentials in firmware/src/config.rs
# Build firmware inside firmware/
cd firmware && cargo build --release
```
For full Python training, quantization, host testing (`tools/uji_host`), and flashing steps, see [`IoT5_5A_1_M8/README.md`](./IoT5_5A_1_M8/README.md).

### Class 5C (Platform & Automated Reporting)
```bash
cd IoT5_5C_3_M8

# Copy secret config template and fill in MQTT credentials
cp rahasia.example.toml rahasia.toml

# Launch the native egui dashboard
cargo run --manifest-path platform/Cargo.toml

# Generate the automated LaTeX & gnuplot report via CLI (Git Bash on Windows)
cd laporan_otomatis && ./jalankan.sh 2026-12-17 2026-12-18
```
*Note:* The report generation pipeline can also be triggered directly from the GUI under the **Laporan Otomatis** tab.

### Compiling the Unified Final Report
```bash
cd laporan_gabungan
pdflatex -interaction=nonstopmode -no-shell-escape laporan_gabungan.tex
bibtex laporan_gabungan
pdflatex -interaction=nonstopmode -no-shell-escape laporan_gabungan.tex
pdflatex -interaction=nonstopmode -no-shell-escape laporan_gabungan.tex
```

---

## Security & Secrets Handling

Real credentials (`rahasia.toml` for 5C and `firmware/src/config.rs` for 5A) are excluded via `.gitignore` and omitted from this repository. Only empty templates (`rahasia.example.toml`) are tracked. Working files and Git commit history were scanned with zero leaked secrets.

---

## References

| Source | Citation |
| :--- | :--- |
| **Dataset D1** | A. Ziyatdinov and J. Fonollosa, *Gas Sensor Array Under Flow Modulation*, UCI Machine Learning Repository, 2014. DOI: [`10.24432/C5BG7G`](https://doi.org/10.24432/C5BG7G) (CC BY 4.0). |
| **Paper** | A. Ziyatdinov, J. Fonollosa, L. Fernandez, A. Gutierrez-Galvez, S. Marco, and A. Perera, *Bioinspired early detection through gas flow modulation in chemo-sensory systems*, Sensors and Actuators B: Chemical, vol. 206, pp. 538-547, 2015. |

---

<p align="center">
  <b>IoT Technology · Odd Semester 2026/2027</b><br/>
  <sub>Lecturer: Ahmad Radhy, S.Si., M.Si. · Department of Instrumentation Engineering, Faculty of Vocational Studies, ITS Surabaya</sub>
</p>
