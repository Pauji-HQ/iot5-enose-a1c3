mod config;
mod db;
mod mqtt;
mod ota;
mod penerimaan;
mod validasi;

use config::{AppConfig, SecretConfig};
use db::{
    buka, evaluasi_alarm_platform, format_ts_wib, muat_snapshot, sekarang_ms, DashboardSnapshot, Db,
    DeviceConnectivity,
};
use eframe::egui;
use egui_plot::{Line, Plot, PlotPoints};
use mqtt::{start_mqtt_worker, MqttCommand, MqttUiEvent};
use ota::{
    load_firmware_bin, spawn_ota_campaign, OtaAckPayload, OtaCampaignParams, OtaFirmwareFile,
    OtaUiEvent, ServerOtaState, SharedOtaAck,
};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use validasi::Validasi;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppPage {
    Dashboard,
    FirmwareOta,
    LaporanOtomatis,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DashboardSubTab {
    Inferences,
    DeadLetters,
    Alarms,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReportStatus {
    Idle,
    Running,
    Success,
    Failed,
}

pub enum ReportUiEvent {
    Finished {
        ok: bool,
        log: String,
        pdf_path: Option<PathBuf>,
        dok_pdf_path: Option<PathBuf>,
    },
}

pub struct EdgeAiApp {
    cfg: Option<AppConfig>,
    db: Option<Db>,
    mqtt_connected: bool,
    tx_cmd: Option<Sender<MqttCommand>>,
    rx_mqtt_ui: Option<Receiver<MqttUiEvent>>,
    tx_ota_ui: Sender<OtaUiEvent>,
    rx_ota_ui: Receiver<OtaUiEvent>,
    shared_ota_ack: SharedOtaAck,
    tx_report_ui: Sender<ReportUiEvent>,
    rx_report_ui: Receiver<ReportUiEvent>,
    current_page: AppPage,
    sub_tab: DashboardSubTab,
    exclude_synthetic: bool,
    snapshot: DashboardSnapshot,
    last_refresh: Instant,
    startup_error: Option<String>,
    notification_msg: Option<String>,
    notification_is_error: bool,
    ota_file: Option<OtaFirmwareFile>,
    ota_target_device: String,
    ota_fw_version: String,
    ota_fw_version_code: u32,
    ota_min_fw_version_code: u32,
    ota_allow_downgrade: bool,
    ota_timeout_unduh_s: u32,
    ota_timeout_self_test_s: u32,
    ota_rate_limit_ms: u64,
    ota_wait_ack: bool,
    ota_state: ServerOtaState,
    ota_progress: f32,
    ota_sent_chunks: usize,
    ota_total_chunks: usize,
    ota_last_ack: Option<OtaAckPayload>,
    ota_error_message: Option<String>,
    report_awal: String,
    report_akhir: String,
    report_copy_root_hasil: bool,
    report_compile_dok: bool,
    report_sync_dok_assets: bool,
    report_status: ReportStatus,
    report_log: String,
    report_last_pdf: Option<PathBuf>,
    report_last_dok_pdf: Option<PathBuf>,
    logo_texture: Option<egui::TextureHandle>,
}

fn find_bash_executable() -> String {
    #[cfg(target_os = "windows")]
    {
        let candidates = [
            r"C:\Program Files\Git\bin\bash.exe",
            r"C:\Program Files (x86)\Git\bin\bash.exe",
            r"C:\Git\bin\bash.exe",
        ];
        for c in candidates {
            if Path::new(c).exists() {
                return c.to_string();
            }
        }
        "bash".to_string()
    }
    #[cfg(not(target_os = "windows"))]
    {
        "bash".to_string()
    }
}

fn resolve_laporan_dir() -> Option<PathBuf> {
    if Path::new("laporan_otomatis/jalankan.sh").exists() {
        Some(PathBuf::from("laporan_otomatis"))
    } else if Path::new("../laporan_otomatis/jalankan.sh").exists() {
        Some(PathBuf::from("../laporan_otomatis"))
    } else {
        None
    }
}

fn resolve_dok_dir() -> Option<PathBuf> {
    if Path::new("dok/laporan.tex").exists() {
        Some(PathBuf::from("dok"))
    } else if Path::new("../dok/laporan.tex").exists() {
        Some(PathBuf::from("../dok"))
    } else {
        None
    }
}

fn copy_dir_files(src: &Path, dst: &Path, ext: &str) {
    if std::fs::create_dir_all(dst).is_err() {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(src) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some(ext) {
                if let Some(name) = p.file_name() {
                    let _ = std::fs::copy(&p, dst.join(name));
                }
            }
        }
    }
}

fn run_cmd_step(dir: &Path, program: &str, args: &[&str], log_buf: &mut String) -> bool {
    log_buf.push_str(&format!("\n[{}] {} {}\n", dir.display(), program, args.join(" ")));
    match Command::new(program).current_dir(dir).args(args).output() {
        Ok(out) => {
            if out.status.success() {
                log_buf.push_str("OK\n");
                true
            } else {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let stderr = String::from_utf8_lossy(&out.stderr);
                if !stdout.is_empty() {
                    log_buf.push_str(&stdout);
                }
                if !stderr.is_empty() {
                    log_buf.push_str(&stderr);
                }
                log_buf.push_str(&format!("Gagal: {}\n", out.status));
                false
            }
        }
        Err(e) => {
            log_buf.push_str(&format!("Gagal menjalankan '{}': {}\n", program, e));
            false
        }
    }
}

fn resolve_db_arg(berkas: &str) -> String {
    let p = Path::new(berkas);
    if let Ok(abs) = std::fs::canonicalize(p) {
        let s = abs.to_string_lossy().to_string();
        let cleaned = s.strip_prefix(r"\\?\").unwrap_or(&s);
        return cleaned.replace('\\', "/");
    }
    berkas.replace('\\', "/")
}

fn detect_db_date_range(db: &Db) -> Option<(String, String)> {
    let conn = db.lock().ok()?;
    let (min_ts, max_ts): (Option<i64>, Option<i64>) = conn
        .query_row(
            "SELECT MIN(ts_terima), MAX(ts_terima) FROM pesan",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok()?;
    let min_dt = chrono::DateTime::from_timestamp_millis(min_ts?)?;
    let max_dt = chrono::DateTime::from_timestamp_millis(max_ts?)?;
    Some((
        min_dt.format("%Y-%m-%d").to_string(),
        max_dt.format("%Y-%m-%d").to_string(),
    ))
}

fn find_latest_report_pdf(dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let p = entry.path();
        if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
            if name.starts_with("laporan_") && name.ends_with(".pdf") {
                if let Ok(meta) = entry.metadata() {
                    if let Ok(mtime) = meta.modified() {
                        if best.as_ref().is_none_or(|(t, _)| mtime > *t) {
                            best = Some((mtime, p));
                        }
                    }
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn open_pdf_external(path: &Path) {
    let path_str = path.to_string_lossy().to_string();
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd")
            .args(["/C", "start", "", &path_str])
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(&path_str).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(&path_str).spawn();
    }
}

impl EdgeAiApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let logo_texture =
            if let Ok(img) = ::image::load_from_memory(include_bytes!("../assets/logo.png")) {
                let size = [img.width() as usize, img.height() as usize];
                let rgba = img.to_rgba8();
                let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                Some(
                    cc.egui_ctx
                        .load_texture("gui_logo", color_image, Default::default()),
                )
            } else {
                None
            };

        let (tx_ota_ui, rx_ota_ui) = channel::<OtaUiEvent>();
        let (tx_report_ui, rx_report_ui) = channel::<ReportUiEvent>();
        let shared_ota_ack: SharedOtaAck = Arc::new(Mutex::new(None));

        let now_utc = chrono::Utc::now();
        let default_awal = (now_utc - chrono::TimeDelta::days(1))
            .format("%Y-%m-%d")
            .to_string();
        let default_akhir = now_utc.format("%Y-%m-%d").to_string();

        let mut app = Self {
            cfg: None,
            db: None,
            mqtt_connected: false,
            tx_cmd: None,
            rx_mqtt_ui: None,
            tx_ota_ui,
            rx_ota_ui,
            shared_ota_ack: Arc::clone(&shared_ota_ack),
            tx_report_ui,
            rx_report_ui,
            current_page: AppPage::Dashboard,
            sub_tab: DashboardSubTab::Inferences,
            exclude_synthetic: true,
            snapshot: DashboardSnapshot::default(),
            last_refresh: Instant::now(),
            startup_error: None,
            notification_msg: None,
            notification_is_error: false,
            ota_file: None,
            ota_target_device: "g01-b01".to_string(),
            ota_fw_version: "1.0.2".to_string(),
            ota_fw_version_code: 2,
            ota_min_fw_version_code: 1,
            ota_allow_downgrade: false,
            ota_timeout_unduh_s: 300,
            ota_timeout_self_test_s: 30,
            ota_rate_limit_ms: 50,
            ota_wait_ack: false,
            ota_state: ServerOtaState::Idle,
            ota_progress: 0.0,
            ota_sent_chunks: 0,
            ota_total_chunks: 0,
            ota_last_ack: None,
            ota_error_message: None,
            report_awal: default_awal,
            report_akhir: default_akhir,
            report_copy_root_hasil: true,
            report_compile_dok: true,
            report_sync_dok_assets: false,
            report_status: ReportStatus::Idle,
            report_log: String::new(),
            report_last_pdf: None,
            report_last_dok_pdf: resolve_dok_dir()
                .map(|d| d.join("laporan.pdf"))
                .filter(|p| p.exists()),
            logo_texture,
        };

        let cfg = match AppConfig::load() {
            Ok(c) => c,
            Err(e) => {
                app.startup_error = Some(e.to_string());
                return app;
            }
        };

        let db_conn = match buka(Path::new(&cfg.basisdata.berkas)) {
            Ok(c) => Arc::new(Mutex::new(c)),
            Err(e) => {
                app.startup_error = Some(format!("SQLite gagal dibuka: {e}"));
                return app;
            }
        };

        let skema_path = if Path::new("skema/muatan_v1.0.json").exists() {
            Path::new("skema/muatan_v1.0.json")
        } else {
            Path::new("platform/skema/muatan_v1.0.json")
        };
        let validasi = match Validasi::muat(skema_path) {
            Ok(v) => Arc::new(v),
            Err(e) => {
                app.startup_error = Some(format!("Skema JSON gagal dimuat: {e}"));
                return app;
            }
        };

        if let Ok(conn) = db_conn.lock() {
            if let Ok(snap) = muat_snapshot(&conn, &cfg, app.exclude_synthetic) {
                app.snapshot = snap;
            }
        }
        if let Some((awal_db, akhir_db)) = detect_db_date_range(&db_conn) {
            app.report_awal = awal_db;
            app.report_akhir = akhir_db;
        }

        let secret = match SecretConfig::load() {
            Ok(s) => s,
            Err(e) => {
                app.cfg = Some(cfg);
                app.db = Some(db_conn);
                app.notification_msg = Some(format!("Mode luring (MQTT nonaktif): {e}"));
                app.notification_is_error = true;
                return app;
            }
        };

        let (tx_mqtt_ui, rx_mqtt_ui) = channel::<MqttUiEvent>();
        let tx_cmd = start_mqtt_worker(
            cfg.clone(),
            secret,
            Arc::clone(&db_conn),
            validasi,
            tx_mqtt_ui,
            shared_ota_ack,
            cc.egui_ctx.clone(),
        );

        app.cfg = Some(cfg);
        app.db = Some(db_conn);
        app.tx_cmd = Some(tx_cmd);
        app.rx_mqtt_ui = Some(rx_mqtt_ui);
        app
    }

    fn refresh_snapshot(&mut self) {
        if let (Some(ref db), Some(ref cfg)) = (&self.db, &self.cfg) {
            if let Ok(conn) = db.lock() {
                let _ = evaluasi_alarm_platform(&conn, cfg);
                if let Ok(snap) = muat_snapshot(&conn, cfg, self.exclude_synthetic) {
                    self.snapshot = snap;
                }
            }
        }
        self.last_refresh = Instant::now();
    }

    fn start_report_generation(&mut self, ctx: &egui::Context) {
        let Some(ref cfg) = self.cfg else {
            return;
        };
        let Some(laporan_dir) = resolve_laporan_dir() else {
            self.report_status = ReportStatus::Failed;
            self.report_log = "Folder laporan_otomatis/jalankan.sh tidak ditemukan.".to_string();
            return;
        };

        if let Some(ref db) = self.db {
            if let Ok(conn) = db.lock() {
                let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
            }
        }

        let db_arg = resolve_db_arg(&cfg.basisdata.berkas);
        let awal = self.report_awal.trim().to_string();
        let akhir = self.report_akhir.trim().to_string();
        let copy_root = self.report_copy_root_hasil;
        let compile_dok = self.report_compile_dok;
        let sync_dok_assets = self.report_sync_dok_assets;
        let dok_dir_opt = resolve_dok_dir();
        let tx_ui = self.tx_report_ui.clone();
        let egui_ctx = ctx.clone();

        self.report_status = ReportStatus::Running;
        self.report_log = format!(
            "Menjalankan ./jalankan.sh {} {} {} ...\n",
            awal, akhir, db_arg
        );
        self.report_last_pdf = None;

        thread::spawn(move || {
            let bash_bin = find_bash_executable();
            let output = Command::new(&bash_bin)
                .current_dir(&laporan_dir)
                .args(["./jalankan.sh", &awal, &akhir, &db_arg])
                .output();

            match output {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    let mut log_buf = String::new();
                    if !stdout.is_empty() {
                        log_buf.push_str(&stdout);
                        if !log_buf.ends_with('\n') {
                            log_buf.push('\n');
                        }
                    }
                    if !stderr.is_empty() {
                        log_buf.push_str(&stderr);
                        if !log_buf.ends_with('\n') {
                            log_buf.push('\n');
                        }
                    }

                    if !out.status.success() {
                        log_buf.push_str(&format!(
                            "Skrip berhenti dengan kode keluar: {}\n",
                            out.status
                        ));
                        let _ = tx_ui.send(ReportUiEvent::Finished {
                            ok: false,
                            log: log_buf,
                            pdf_path: None,
                            dok_pdf_path: None,
                        });
                        egui_ctx.request_repaint();
                        return;
                    }

                    let hasil_sub = laporan_dir.join("hasil");
                    let latest_pdf = find_latest_report_pdf(&hasil_sub);
                    let mut final_pdf = latest_pdf.clone();

                    if copy_root {
                        let root_hasil = laporan_dir
                            .parent()
                            .unwrap_or_else(|| Path::new("."))
                            .join("hasil");
                        if std::fs::create_dir_all(&root_hasil).is_ok() {
                            for fname in ["stat.json", "stat.json.sha256", "laporan.sha256"] {
                                let src_f = hasil_sub.join(fname);
                                if src_f.exists() {
                                    let _ = std::fs::copy(&src_f, root_hasil.join(fname));
                                }
                            }
                            if let Some(ref pdf) = latest_pdf {
                                if let Some(pdf_name) = pdf.file_name() {
                                    let dst_pdf = root_hasil.join(pdf_name);
                                    if std::fs::copy(pdf, &dst_pdf).is_ok() {
                                        final_pdf = Some(dst_pdf);
                                    }
                                }
                            }
                            log_buf.push_str("Hasil disalin ke folder hasil/ root.\n");
                        }
                    }

                    if let Some(ref p) = final_pdf {
                        log_buf.push_str(&format!("PDF otomatis siap: {}\n", p.display()));
                    }

                    let mut all_ok = true;
                    let mut final_dok_pdf: Option<PathBuf> = None;

                    if compile_dok {
                        if let Some(dok_dir) = dok_dir_opt {
                            if sync_dok_assets {
                                copy_dir_files(&laporan_dir.join("dat"), &dok_dir.join("dat"), "dat");
                                copy_dir_files(&laporan_dir.join("gbr"), &dok_dir.join("gbr"), "pdf");
                                copy_dir_files(&laporan_dir.join("gnuplot"), &dok_dir.join("gnuplot"), "gp");
                                log_buf.push_str("Berkas dat/, gbr/, dan gnuplot/ disalin ke dok/.\n");
                            }

                            let pdf_args = ["-interaction=nonstopmode", "-no-shell-escape", "laporan.tex"];
                            let ok1 = run_cmd_step(&dok_dir, "pdflatex", &pdf_args, &mut log_buf);
                            let ok_bib = ok1 && run_cmd_step(&dok_dir, "bibtex", &["laporan"], &mut log_buf);
                            let ok2 = ok_bib && run_cmd_step(&dok_dir, "pdflatex", &pdf_args, &mut log_buf);
                            let ok3 = ok2 && run_cmd_step(&dok_dir, "pdflatex", &pdf_args, &mut log_buf);

                            let dok_pdf = dok_dir.join("laporan.pdf");
                            if ok3 && dok_pdf.exists() {
                                log_buf.push_str(&format!(
                                    "PDF laporan akhir siap: {}\n",
                                    dok_pdf.display()
                                ));
                                final_dok_pdf = Some(dok_pdf);
                            } else {
                                all_ok = false;
                            }
                        } else {
                            all_ok = false;
                            log_buf.push_str("Folder dok/laporan.tex tidak ditemukan.\n");
                        }
                    }

                    let _ = tx_ui.send(ReportUiEvent::Finished {
                        ok: all_ok,
                        log: log_buf,
                        pdf_path: final_pdf,
                        dok_pdf_path: final_dok_pdf,
                    });
                }
                Err(e) => {
                    let _ = tx_ui.send(ReportUiEvent::Finished {
                        ok: false,
                        log: format!("Gagal mengeksekusi '{}': {}", bash_bin, e),
                        pdf_path: None,
                        dok_pdf_path: None,
                    });
                }
            }
            egui_ctx.request_repaint();
        });
    }

    fn industrial_card_frame() -> egui::Frame {
        egui::Frame::NONE
            .fill(egui::Color32::from_rgb(24, 27, 34))
            .stroke(egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_rgb(44, 50, 62),
            ))
            .inner_margin(egui::Margin::same(12))
            .corner_radius(egui::CornerRadius::same(6))
    }

    fn state_color(state: &str) -> egui::Color32 {
        match state {
            "CONFIRMED" => egui::Color32::from_rgb(46, 204, 113),
            "FAILED" | "ROLLED_BACK" => egui::Color32::from_rgb(231, 76, 60),
            "DOWNLOADING" | "VERIFYING" | "READY_TO_BOOT" | "REBOOTING" | "SELF_TEST" => {
                egui::Color32::from_rgb(52, 152, 219)
            }
            "OFFERED" => egui::Color32::from_rgb(241, 196, 15),
            _ => egui::Color32::from_rgb(140, 150, 165),
        }
    }

    fn render_dashboard_view(&mut self, ui: &mut egui::Ui) {
        let available_width = ui.available_width();
        let spacing = ui.spacing().item_spacing.x;
        let left_width = (available_width - spacing) * 0.44;
        let right_width = (available_width - spacing) * 0.56;

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(left_width, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    Self::industrial_card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.heading("D1 & D2 · Perangkat Terdaftar");
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Refresh").clicked() {
                                        self.refresh_snapshot();
                                    }
                                },
                            );
                        });
                        ui.add_space(6.0);

                        if self.snapshot.devices.is_empty() {
                            ui.label(
                                egui::RichText::new("Menunggu pesan state/online atau telemetri...")
                                    .color(egui::Color32::from_rgb(130, 140, 155)),
                            );
                        } else {
                            egui::Grid::new("devices_table")
                                .striped(true)
                                .min_col_width(64.0)
                                .spacing([10.0, 6.0])
                                .show(ui, |ui| {
                                    ui.strong("Device ID");
                                    ui.strong("Status (D1)");
                                    ui.strong("FW (D2)");
                                    ui.strong("Slot");
                                    ui.strong("Mode");
                                    ui.strong("Terakhir");
                                    ui.end_row();

                                    for dev in &self.snapshot.devices {
                                        ui.label(&dev.device_id);
                                        let (st_txt, st_clr) = match dev.connectivity {
                                            DeviceConnectivity::Online => (
                                                "● Online",
                                                egui::Color32::from_rgb(46, 204, 113),
                                            ),
                                            DeviceConnectivity::OfflineShutdown => (
                                                "○ Offline (Shutdown)",
                                                egui::Color32::from_rgb(241, 196, 15),
                                            ),
                                            DeviceConnectivity::LostContact => (
                                                "✕ Hilang Kontak",
                                                egui::Color32::from_rgb(231, 76, 60),
                                            ),
                                            DeviceConnectivity::Unknown => (
                                                "? Tidak Diketahui",
                                                egui::Color32::from_rgb(140, 150, 165),
                                            ),
                                        };
                                        ui.colored_label(st_clr, st_txt);
                                        ui.label(&dev.fw_version);
                                        ui.label(&dev.slot_aktif);
                                        ui.label(&dev.mode);
                                        ui.label(format_ts_wib(dev.terakhir_terlihat));
                                        ui.end_row();
                                    }
                                });
                        }
                    });

                    ui.add_space(10.0);

                    Self::industrial_card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.heading("D5 · Kesehatan Penerimaan (Ingestion)");
                        ui.add_space(6.0);

                        let ing = &self.snapshot.ingestion;
                        egui::Grid::new("ingestion_metrics_grid")
                            .num_columns(4)
                            .spacing([18.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Diterima");
                                ui.label("Ditolak (Surat Mati)");
                                ui.label("Duplikat Dibuang");
                                ui.label("Laju Tolak Jendela");
                                ui.end_row();

                                ui.colored_label(
                                    egui::Color32::from_rgb(46, 204, 113),
                                    egui::RichText::new(format!(
                                        "{} (+{}/m)",
                                        ing.total_diterima, ing.menit_diterima
                                    ))
                                    .size(16.0)
                                    .strong(),
                                );
                                ui.colored_label(
                                    egui::Color32::from_rgb(231, 76, 60),
                                    egui::RichText::new(format!(
                                        "{} (+{}/m)",
                                        ing.total_ditolak, ing.menit_ditolak
                                    ))
                                    .size(16.0)
                                    .strong(),
                                );
                                ui.colored_label(
                                    egui::Color32::from_rgb(241, 196, 15),
                                    egui::RichText::new(format!(
                                        "{} (+{}/m)",
                                        ing.total_duplikat, ing.menit_duplikat
                                    ))
                                    .size(16.0)
                                    .strong(),
                                );
                                ui.colored_label(
                                    egui::Color32::from_rgb(52, 152, 219),
                                    egui::RichText::new(format!("{:.2}%", ing.laju_tolak_jendela))
                                        .size(16.0)
                                        .strong(),
                                );
                                ui.end_row();
                            });
                    });

                    ui.add_space(10.0);

                    Self::industrial_card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.heading("D4 · Kemajuan Kampanye OTA");
                        ui.add_space(6.0);

                        if self.snapshot.ota_rows.is_empty() {
                            ui.label(
                                egui::RichText::new("Belum ada riwayat ota/status")
                                    .color(egui::Color32::from_rgb(130, 140, 155)),
                            );
                        } else {
                            let now_ms = sekarang_ms();
                            for row in self.snapshot.ota_rows.iter().take(4) {
                                let dur_s = ((now_ms - row.state_sejak).max(0)) / 1000;
                                let frac = if row.chunk_total > 0 {
                                    (row.chunk_diterima as f32 / row.chunk_total as f32)
                                        .clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                                ui.horizontal(|ui| {
                                    ui.strong(&row.device_id);
                                    ui.label(&row.campaign_id);
                                    ui.colored_label(
                                        Self::state_color(&row.state),
                                        egui::RichText::new(&row.state).strong(),
                                    );
                                    ui.label(format!("{}s", dur_s));
                                    if row.mandek {
                                        ui.colored_label(
                                            egui::Color32::from_rgb(231, 76, 60),
                                            "MANDEK",
                                        );
                                    }
                                });
                                ui.add(
                                    egui::ProgressBar::new(frac)
                                        .text(format!(
                                            "{} / {} chunks",
                                            row.chunk_diterima, row.chunk_total
                                        ))
                                        .fill(Self::state_color(&row.state)),
                                );
                                if let Some(ref reason) = row.alasan {
                                    ui.label(format!("Alasan: {}", reason));
                                }
                                ui.add_space(4.0);
                            }
                        }
                    });

                    ui.add_space(10.0);

                    Self::industrial_card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.heading("Distribusi Kelas D1 (12 Kelas)");
                        ui.add_space(6.0);
                        egui::Grid::new("class_dist_grid")
                            .num_columns(4)
                            .spacing([12.0, 4.0])
                            .show(ui, |ui| {
                                for (idx, (name, cnt)) in
                                    self.snapshot.class_counts.iter().enumerate()
                                {
                                    ui.label(format!("{}: {}", name, cnt));
                                    if idx % 4 == 3 {
                                        ui.end_row();
                                    }
                                }
                            });
                    });
                },
            );

            ui.allocate_ui_with_layout(
                egui::vec2(right_width, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    Self::industrial_card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.heading("D3 · Deret Waktu Inferensi (D1 12 Kelas)");
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .checkbox(
                                            &mut self.exclude_synthetic,
                                            "Saring synthetic=true",
                                        )
                                        .changed()
                                    {
                                        self.refresh_snapshot();
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);

                        let conf_points: PlotPoints<'_> = self
                            .snapshot
                            .inferences
                            .iter()
                            .rev()
                            .enumerate()
                            .map(|(i, row)| [i as f64, row.skor_maks * 100.0])
                            .collect();

                        let lat_points: PlotPoints<'_> = self
                            .snapshot
                            .inferences
                            .iter()
                            .rev()
                            .enumerate()
                            .map(|(i, row)| [i as f64, row.latensi_us as f64 / 1000.0])
                            .collect();

                        Plot::new("inference_timeseries_plot")
                            .height(175.0)
                            .include_y(0.0)
                            .include_y(100.0)
                            .show(ui, |plot_ui| {
                                plot_ui.line(
                                    Line::new("Confidence (%)", conf_points).stroke(
                                        egui::Stroke::new(
                                            2.0,
                                            egui::Color32::from_rgb(46, 204, 113),
                                        ),
                                    ),
                                );
                                plot_ui.line(
                                    Line::new("Latensi (ms)", lat_points).stroke(egui::Stroke::new(
                                        2.0,
                                        egui::Color32::from_rgb(52, 152, 219),
                                    )),
                                );
                            });
                    });

                    ui.add_space(10.0);

                    Self::industrial_card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.selectable_value(
                                &mut self.sub_tab,
                                DashboardSubTab::Inferences,
                                format!("Inferensi ({})", self.snapshot.inferences.len()),
                            );
                            ui.selectable_value(
                                &mut self.sub_tab,
                                DashboardSubTab::DeadLetters,
                                format!("Surat Mati ({})", self.snapshot.dead_letters.len()),
                            );
                            ui.selectable_value(
                                &mut self.sub_tab,
                                DashboardSubTab::Alarms,
                                format!(
                                    "D6 · Alarm Aktif ({})",
                                    self.snapshot.active_alarm_count
                                ),
                            );
                        });
                        ui.separator();

                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .max_height((ui.available_height() - 16.0).max(180.0))
                            .show(ui, |ui| match self.sub_tab {
                                DashboardSubTab::Inferences => {
                                    egui::Grid::new("inference_table")
                                        .striped(true)
                                        .min_col_width(58.0)
                                        .spacing([10.0, 6.0])
                                        .show(ui, |ui| {
                                            ui.strong("Waktu");
                                            ui.strong("Device");
                                            ui.strong("Prediksi");
                                            ui.strong("Acuan");
                                            ui.strong("Skor");
                                            ui.strong("Latensi");
                                            ui.strong("Mode");
                                            ui.strong("Penanda");
                                            ui.end_row();

                                            for row in &self.snapshot.inferences {
                                                ui.label(format_ts_wib(row.ts_terima));
                                                ui.label(&row.device_id);
                                                ui.strong(&row.label);
                                                ui.label(
                                                    row.label_acuan.as_deref().unwrap_or("-"),
                                                );
                                                ui.label(format!("{:.2}%", row.skor_maks * 100.0));
                                                ui.label(format!("{} us", row.latensi_us));
                                                let mode_txt = if row.synthetic {
                                                    format!("{} (syn)", row.mode)
                                                } else {
                                                    row.mode.clone()
                                                };
                                                ui.label(mode_txt);
                                                if let Some(ref p) = row.penanda {
                                                    ui.colored_label(
                                                        egui::Color32::from_rgb(241, 196, 15),
                                                        p,
                                                    );
                                                } else {
                                                    ui.label("-");
                                                }
                                                ui.end_row();
                                            }
                                        });
                                }
                                DashboardSubTab::DeadLetters => {
                                    egui::Grid::new("dead_letter_table")
                                        .striped(true)
                                        .min_col_width(70.0)
                                        .spacing([10.0, 6.0])
                                        .show(ui, |ui| {
                                            ui.strong("Waktu");
                                            ui.strong("Topik");
                                            ui.strong("Alasan Penolakan");
                                            ui.strong("Cuplikan Muatan");
                                            ui.end_row();

                                            for dl in &self.snapshot.dead_letters {
                                                ui.label(format_ts_wib(dl.ts_terima));
                                                ui.label(&dl.topik);
                                                ui.colored_label(
                                                    egui::Color32::from_rgb(231, 76, 60),
                                                    &dl.alasan,
                                                );
                                                ui.label(&dl.muatan_preview);
                                                ui.end_row();
                                            }
                                        });
                                }
                                DashboardSubTab::Alarms => {
                                    egui::Grid::new("alarms_table")
                                        .striped(true)
                                        .min_col_width(64.0)
                                        .spacing([10.0, 6.0])
                                        .show(ui, |ui| {
                                            ui.strong("Mulai");
                                            ui.strong("Device");
                                            ui.strong("Sumber");
                                            ui.strong("Tingkat");
                                            ui.strong("Jenis");
                                            ui.strong("Status");
                                            ui.strong("Pesan");
                                            ui.end_row();

                                            for al in &self.snapshot.alarms {
                                                ui.label(format_ts_wib(al.mulai));
                                                ui.label(&al.device_id);
                                                ui.label(&al.sumber);
                                                let lvl_clr = match al.tingkat.as_str() {
                                                    "kritis" => {
                                                        egui::Color32::from_rgb(231, 76, 60)
                                                    }
                                                    "peringatan" => {
                                                        egui::Color32::from_rgb(241, 196, 15)
                                                    }
                                                    _ => egui::Color32::from_rgb(52, 152, 219),
                                                };
                                                ui.colored_label(lvl_clr, &al.tingkat);
                                                ui.label(&al.jenis);
                                                if al.selesai.is_some() {
                                                    ui.colored_label(
                                                        egui::Color32::from_rgb(130, 140, 155),
                                                        "Selesai",
                                                    );
                                                } else {
                                                    ui.colored_label(
                                                        egui::Color32::from_rgb(231, 76, 60),
                                                        "AKTIF",
                                                    );
                                                }
                                                ui.label(&al.pesan);
                                                ui.end_row();
                                            }
                                        });
                                }
                            });
                    });
                },
            );
        });
    }

    fn render_ota_view(&mut self, ui: &mut egui::Ui) {
        let available_width = ui.available_width();
        let spacing = ui.spacing().item_spacing.x;
        let col_width = (available_width - spacing) * 0.5;

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(col_width, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    Self::industrial_card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.heading("Server OTA · Rilis & Pengiriman Firmware");
                        ui.add_space(10.0);

                        let is_uploading = self.ota_state == ServerOtaState::Publishing;

                        ui.add_enabled_ui(!is_uploading, |ui| {
                            egui::Grid::new("ota_form_grid")
                                .num_columns(2)
                                .spacing([12.0, 8.0])
                                .show(ui, |ui| {
                                    ui.label("Target Device ID");
                                    ui.horizontal(|ui| {
                                        ui.text_edit_singleline(&mut self.ota_target_device);
                                        if !self.snapshot.devices.is_empty() {
                                            egui::ComboBox::from_id_salt("ota_dev_pick")
                                                .selected_text("Pilih")
                                                .show_ui(ui, |ui| {
                                                    for d in &self.snapshot.devices {
                                                        if ui
                                                            .selectable_label(
                                                                self.ota_target_device
                                                                    == d.device_id,
                                                                &d.device_id,
                                                            )
                                                            .clicked()
                                                        {
                                                            self.ota_target_device =
                                                                d.device_id.clone();
                                                        }
                                                    }
                                                });
                                        }
                                    });
                                    ui.end_row();

                                    ui.label("Firmware Version");
                                    ui.text_edit_singleline(&mut self.ota_fw_version);
                                    ui.end_row();

                                    ui.label("Version Code");
                                    ui.add(egui::DragValue::new(&mut self.ota_fw_version_code));
                                    ui.end_row();

                                    ui.label("Min Version Code");
                                    ui.add(egui::DragValue::new(&mut self.ota_min_fw_version_code));
                                    ui.end_row();

                                    ui.label("Allow Downgrade");
                                    ui.checkbox(&mut self.ota_allow_downgrade, "Ya");
                                    ui.end_row();

                                    ui.label("Timeout Unduh (s)");
                                    ui.add(egui::DragValue::new(&mut self.ota_timeout_unduh_s));
                                    ui.end_row();

                                    ui.label("Timeout Self-Test (s)");
                                    ui.add(egui::DragValue::new(&mut self.ota_timeout_self_test_s));
                                    ui.end_row();

                                    ui.label("Rate Limit Chunk (ms)");
                                    ui.add(egui::DragValue::new(&mut self.ota_rate_limit_ms));
                                    ui.end_row();

                                    ui.label("Sinkronisasi ACK");
                                    ui.checkbox(
                                        &mut self.ota_wait_ack,
                                        "Tunggu ota/ack tiap potongan",
                                    );
                                    ui.end_row();
                                });
                        });

                        ui.add_space(10.0);
                        if ui
                            .add_enabled(!is_uploading, egui::Button::new("Select .bin File"))
                            .clicked()
                        {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Binary Firmware", &["bin"])
                                .pick_file()
                            {
                                match load_firmware_bin(&path) {
                                    Ok(fw) => {
                                        self.ota_total_chunks = fw.bytes.len().div_ceil(1024);
                                        self.ota_sent_chunks = 0;
                                        self.ota_progress = 0.0;
                                        self.ota_state = ServerOtaState::Idle;
                                        self.ota_error_message = None;
                                        self.ota_file = Some(fw);
                                    }
                                    Err(e) => {
                                        self.ota_error_message = Some(e.to_string());
                                        self.ota_state = ServerOtaState::Failed;
                                    }
                                }
                            }
                        }

                        ui.add_space(6.0);
                        if let Some(ref fw) = self.ota_file {
                            ui.label(format!(
                                "Berkas: {} ({} byte, {} potongan 1024B)",
                                fw.file_name,
                                fw.bytes.len(),
                                fw.bytes.len().div_ceil(1024)
                            ));
                            ui.label(format!("SHA-256: {}", fw.sha256));
                        } else {
                            ui.label(
                                egui::RichText::new("Belum ada berkas .bin dipilih")
                                    .color(egui::Color32::from_rgb(140, 150, 165)),
                            );
                        }

                        ui.add_space(12.0);
                        ui.add(
                            egui::ProgressBar::new(self.ota_progress)
                                .text(format!(
                                    "{} / {} chunks ({:.0}%)",
                                    self.ota_sent_chunks,
                                    self.ota_total_chunks,
                                    self.ota_progress * 100.0
                                ))
                                .fill(egui::Color32::from_rgb(52, 152, 219))
                                .animate(is_uploading),
                        );

                        if let Some(ref ack) = self.ota_last_ack {
                            ui.label(format!(
                                "ACK terakhir: campaign={} seq={} diterima={} hash_ok={}",
                                ack.campaign_id, ack.seq, ack.diterima, ack.chunk_hash_cocok
                            ));
                        }

                        ui.add_space(8.0);
                        match self.ota_state {
                            ServerOtaState::Idle => {
                                ui.label("Status Server: Siap");
                            }
                            ServerOtaState::Publishing => {
                                ui.colored_label(
                                    egui::Color32::from_rgb(52, 152, 219),
                                    "Status Server: Mengirim manifes ota/offer & potongan base64 ota/chunk...",
                                );
                            }
                            ServerOtaState::Completed => {
                                ui.colored_label(
                                    egui::Color32::from_rgb(46, 204, 113),
                                    "Status Server: Seluruh potongan terkirim; pantau ota/status perangkat di kanan.",
                                );
                            }
                            ServerOtaState::Failed => {
                                let err = self
                                    .ota_error_message
                                    .clone()
                                    .unwrap_or_else(|| "Gagal mengirim OTA".to_string());
                                ui.colored_label(
                                    egui::Color32::from_rgb(231, 76, 60),
                                    format!("Status Server: {}", err),
                                );
                            }
                        }

                        ui.add_space(12.0);
                        let can_flash = self.ota_file.is_some()
                            && !is_uploading
                            && self.mqtt_connected
                            && !self.ota_target_device.trim().is_empty();
                        if ui
                            .add_enabled(can_flash, egui::Button::new("Flash Firmware"))
                            .clicked()
                        {
                            if let (Some(fw), Some(tx_cmd), Some(cfg)) =
                                (self.ota_file.clone(), self.tx_cmd.clone(), self.cfg.clone())
                            {
                                self.ota_state = ServerOtaState::Publishing;
                                self.ota_progress = 0.0;
                                self.ota_sent_chunks = 0;
                                self.ota_error_message = None;
                                self.ota_last_ack = None;
                                spawn_ota_campaign(
                                    OtaCampaignParams {
                                        tenant: cfg.langganan.tenant,
                                        device_id: self.ota_target_device.trim().to_string(),
                                        fw_version: self.ota_fw_version.trim().to_string(),
                                        fw_version_code: self.ota_fw_version_code,
                                        min_fw_version_code: self.ota_min_fw_version_code,
                                        allow_downgrade: self.ota_allow_downgrade,
                                        timeout_unduh_s: self.ota_timeout_unduh_s,
                                        timeout_self_test_s: self.ota_timeout_self_test_s,
                                        rate_limit_ms: self.ota_rate_limit_ms,
                                        wait_ack: self.ota_wait_ack,
                                        firmware: fw,
                                    },
                                    tx_cmd,
                                    self.tx_ota_ui.clone(),
                                    Arc::clone(&self.shared_ota_ack),
                                    ui.ctx().clone(),
                                );
                            }
                        }
                    });
                },
            );

            ui.allocate_ui_with_layout(
                egui::vec2(col_width, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    Self::industrial_card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.heading("Mesin Keadaan Klien OTA (10 State)");
                        ui.add_space(8.0);

                        let states = [
                            "IDLE",
                            "OFFERED",
                            "DOWNLOADING",
                            "VERIFYING",
                            "READY_TO_BOOT",
                            "REBOOTING",
                            "SELF_TEST",
                            "CONFIRMED",
                            "FAILED",
                            "ROLLED_BACK",
                        ];

                        let active_state = self
                            .snapshot
                            .ota_rows
                            .iter()
                            .find(|r| r.device_id == self.ota_target_device)
                            .map(|r| r.state.as_str())
                            .unwrap_or("IDLE");

                        egui::Grid::new("ota_states_grid")
                            .num_columns(5)
                            .spacing([8.0, 8.0])
                            .show(ui, |ui| {
                                for (idx, st) in states.iter().enumerate() {
                                    let is_cur = *st == active_state;
                                    let clr = Self::state_color(st);
                                    let text = if is_cur {
                                        egui::RichText::new(format!("▶ {}", st))
                                            .strong()
                                            .color(egui::Color32::WHITE)
                                    } else {
                                        egui::RichText::new(*st).color(clr)
                                    };
                                    egui::Frame::NONE
                                        .fill(if is_cur {
                                            clr
                                        } else {
                                            egui::Color32::from_rgb(30, 34, 42)
                                        })
                                        .stroke(egui::Stroke::new(1.0, clr))
                                        .inner_margin(egui::Margin::symmetric(8, 4))
                                        .corner_radius(egui::CornerRadius::same(4))
                                        .show(ui, |ui| {
                                            ui.add(egui::Label::new(text).extend());
                                        });
                                    if idx % 5 == 4 {
                                        ui.end_row();
                                    }
                                }
                            });

                        ui.add_space(12.0);
                        ui.separator();
                        ui.heading("Riwayat & Status Kampanye per Perangkat");
                        ui.add_space(6.0);

                        let now_ms = sekarang_ms();
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .max_height((ui.available_height() - 20.0).max(200.0))
                            .show(ui, |ui| {
                                egui::Grid::new("ota_history_grid")
                                    .striped(true)
                                    .min_col_width(60.0)
                                    .spacing([10.0, 6.0])
                                    .show(ui, |ui| {
                                        ui.strong("Device");
                                        ui.strong("Campaign");
                                        ui.strong("State");
                                        ui.strong("Chunk");
                                        ui.strong("Durasi");
                                        ui.strong("Alasan");
                                        ui.end_row();

                                        for row in &self.snapshot.ota_rows {
                                            let dur_s = ((now_ms - row.state_sejak).max(0)) / 1000;
                                            ui.label(&row.device_id);
                                            ui.label(&row.campaign_id);
                                            ui.colored_label(
                                                Self::state_color(&row.state),
                                                &row.state,
                                            );
                                            ui.label(format!(
                                                "{}/{}",
                                                row.chunk_diterima, row.chunk_total
                                            ));
                                            ui.label(format!("{}s", dur_s));
                                            ui.label(row.alasan.as_deref().unwrap_or("-"));
                                            ui.end_row();
                                        }
                                    });
                            });
                    });
                },
            );
        });
    }

    fn render_report_view(&mut self, ui: &mut egui::Ui) {
        let available_width = ui.available_width();
        let spacing = ui.spacing().item_spacing.x;
        let left_width = (available_width - spacing) * 0.40;
        let right_width = (available_width - spacing) * 0.60;

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(left_width, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    Self::industrial_card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.heading("Generator Laporan Otomatis (jalankan.sh)");
                        ui.add_space(10.0);

                        let is_running = self.report_status == ReportStatus::Running;

                        ui.add_enabled_ui(!is_running, |ui| {
                            egui::Grid::new("report_form_grid")
                                .num_columns(2)
                                .spacing([12.0, 8.0])
                                .show(ui, |ui| {
                                    ui.label("Periode Awal (UTC)");
                                    ui.text_edit_singleline(&mut self.report_awal);
                                    ui.end_row();

                                    ui.label("Periode Akhir (UTC)");
                                    ui.text_edit_singleline(&mut self.report_akhir);
                                    ui.end_row();

                                    ui.label("Salin ke hasil/ root");
                                    ui.checkbox(
                                        &mut self.report_copy_root_hasil,
                                        "Salin PDF, stat.json, dan .sha256",
                                    );
                                    ui.end_row();
                                });
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(!is_running, egui::Button::new("Semua Data (DB)"))
                                .clicked()
                            {
                                if let Some(ref db) = self.db {
                                    if let Some((awal_db, akhir_db)) = detect_db_date_range(db) {
                                        self.report_awal = awal_db;
                                        self.report_akhir = akhir_db;
                                    }
                                }
                            }
                            if ui
                                .add_enabled(!is_running, egui::Button::new("Hari Ini (UTC)"))
                                .clicked()
                            {
                                let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
                                self.report_awal = today.clone();
                                self.report_akhir = today;
                            }
                            if ui
                                .add_enabled(!is_running, egui::Button::new("2 Hari Terakhir"))
                                .clicked()
                            {
                                let now_utc = chrono::Utc::now();
                                self.report_awal = (now_utc - chrono::TimeDelta::days(1))
                                    .format("%Y-%m-%d")
                                    .to_string();
                                self.report_akhir = now_utc.format("%Y-%m-%d").to_string();
                            }
                        });

                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            let can_run = !is_running
                                && !self.report_awal.trim().is_empty()
                                && !self.report_akhir.trim().is_empty()
                                && self.cfg.is_some();
                            if ui
                                .add_enabled(can_run, egui::Button::new("Buat Laporan PDF (.sh)"))
                                .clicked()
                            {
                                self.start_report_generation(ui.ctx());
                            }

                            if let Some(ref pdf_path) = self.report_last_pdf {
                                if pdf_path.exists() && ui.button("Buka PDF Otomatis").clicked() {
                                    open_pdf_external(pdf_path);
                                }
                            }

                            if let Some(ref dok_pdf_path) = self.report_last_dok_pdf {
                                if dok_pdf_path.exists() && ui.button("Buka Laporan Akhir (dok)").clicked() {
                                    open_pdf_external(dok_pdf_path);
                                }
                            }
                        });

                        ui.add_space(10.0);
                        match self.report_status {
                            ReportStatus::Idle => {
                                ui.label("Status: Siap membangkitkan laporan dari platform.db");
                            }
                            ReportStatus::Running => {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.colored_label(
                                        egui::Color32::from_rgb(52, 152, 219),
                                        "Menjalankan agregasi -> statistik -> gnuplot -> pdflatex...",
                                    );
                                });
                            }
                            ReportStatus::Success => {
                                ui.colored_label(
                                    egui::Color32::from_rgb(46, 204, 113),
                                    "Status: Laporan PDF berhasil dibangkitkan",
                                );
                            }
                            ReportStatus::Failed => {
                                ui.colored_label(
                                    egui::Color32::from_rgb(231, 76, 60),
                                    "Status: Pembangkitan laporan gagal (cek log di kanan)",
                                );
                            }
                        }

                        if let Some(ref pdf_path) = self.report_last_pdf {
                            ui.add_space(6.0);
                            ui.label(format!("Otomatis: {}", pdf_path.display()));
                        }
                        if let Some(ref dok_pdf_path) = self.report_last_dok_pdf {
                            ui.label(format!("Laporan Akhir: {}", dok_pdf_path.display()));
                        }
                    });
                },
            );

            ui.allocate_ui_with_layout(
                egui::vec2(right_width, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    Self::industrial_card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.heading("Log Eksekusi jalankan.sh");
                        ui.add_space(6.0);
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .max_height((ui.available_height() - 20.0).max(240.0))
                            .show(ui, |ui| {
                                if self.report_log.is_empty() {
                                    ui.label(
                                        egui::RichText::new("Belum ada keluaran eksekusi.")
                                            .color(egui::Color32::from_rgb(130, 140, 155)),
                                    );
                                } else {
                                    ui.add(
                                        egui::TextEdit::multiline(&mut self.report_log.as_str())
                                            .font(egui::TextStyle::Monospace)
                                            .desired_width(f32::INFINITY),
                                    );
                                }
                            });
                    });
                },
            );
        });
    }
}

impl eframe::App for EdgeAiApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.request_repaint_after(Duration::from_millis(200));

        if ui.input(|i| i.key_pressed(egui::Key::F11)) {
            let current = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ui.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!current));
        }

        let mut need_refresh = false;
        if let Some(ref rx) = self.rx_mqtt_ui {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    MqttUiEvent::Connected => {
                        self.mqtt_connected = true;
                        self.notification_msg = None;
                    }
                    MqttUiEvent::Disconnected(err) => {
                        self.mqtt_connected = false;
                        self.notification_msg = Some(format!("MQTT terputus: {err}"));
                        self.notification_is_error = true;
                    }
                    MqttUiEvent::DatabaseUpdated => {
                        need_refresh = true;
                    }
                }
            }
        }

        while let Ok(ev) = self.rx_ota_ui.try_recv() {
            match ev {
                OtaUiEvent::Progress(prog, sent, total) => {
                    self.ota_progress = prog;
                    self.ota_sent_chunks = sent;
                    self.ota_total_chunks = total;
                }
                OtaUiEvent::AckObserved(ack) => {
                    self.ota_last_ack = Some(ack);
                }
                OtaUiEvent::Finished(res) => match res {
                    Ok(()) => {
                        self.ota_state = ServerOtaState::Completed;
                        self.ota_progress = 1.0;
                    }
                    Err(e) => {
                        self.ota_state = ServerOtaState::Failed;
                        self.ota_error_message = Some(e);
                    }
                },
            }
        }

        while let Ok(ev) = self.rx_report_ui.try_recv() {
            match ev {
                ReportUiEvent::Finished {
                    ok,
                    log,
                    pdf_path,
                    dok_pdf_path,
                } => {
                    self.report_status = if ok {
                        ReportStatus::Success
                    } else {
                        ReportStatus::Failed
                    };
                    self.report_log = log;
                    self.report_last_pdf = pdf_path;
                    if dok_pdf_path.is_some() {
                        self.report_last_dok_pdf = dok_pdf_path;
                    }
                }
            }
        }

        if need_refresh || self.last_refresh.elapsed() >= Duration::from_secs(2) {
            self.refresh_snapshot();
        }

        let nav_disabled = self.ota_state == ServerOtaState::Publishing;

        egui::Panel::top("header_panel")
            .frame(
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgb(18, 20, 26))
                    .inner_margin(egui::Margin::symmetric(14, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(ref tex) = self.logo_texture {
                        ui.image((tex.id(), egui::vec2(26.0, 26.0)));
                    }
                    ui.label(
                        egui::RichText::new("GUI E-Nose · Platform 5C")
                            .strong()
                            .size(17.0)
                            .color(egui::Color32::WHITE),
                    );
                    ui.separator();

                    ui.add_enabled_ui(!nav_disabled, |ui| {
                        if ui
                            .selectable_label(
                                self.current_page == AppPage::Dashboard,
                                "Monitoring Dasbor",
                            )
                            .clicked()
                        {
                            self.current_page = AppPage::Dashboard;
                        }
                        if ui
                            .selectable_label(
                                self.current_page == AppPage::FirmwareOta,
                                "Firmware OTA",
                            )
                            .clicked()
                        {
                            self.current_page = AppPage::FirmwareOta;
                        }
                        if ui
                            .selectable_label(
                                self.current_page == AppPage::LaporanOtomatis,
                                "Laporan Otomatis",
                            )
                            .clicked()
                        {
                            self.current_page = AppPage::LaporanOtomatis;
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.mqtt_connected {
                            ui.colored_label(
                                egui::Color32::from_rgb(46, 204, 113),
                                "● Broker Connected",
                            );
                        } else {
                            ui.colored_label(
                                egui::Color32::from_rgb(231, 76, 60),
                                "○ Broker Disconnected",
                            );
                        }
                        ui.separator();
                        if let Some(ref cfg) = self.cfg {
                            ui.label(format!("tenant: {}", cfg.langganan.tenant));
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgb(14, 16, 20))
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ui, |ui| {
                if let Some(ref err) = self.startup_error {
                    ui.colored_label(egui::Color32::from_rgb(231, 76, 60), err);
                    return;
                }

                let mut close_notification = false;
                if let Some(ref msg) = self.notification_msg {
                    let color = if self.notification_is_error {
                        egui::Color32::from_rgb(231, 76, 60)
                    } else {
                        egui::Color32::from_rgb(46, 204, 113)
                    };
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(28, 30, 36))
                        .stroke(egui::Stroke::new(1.0_f32, color))
                        .inner_margin(egui::Margin::same(8))
                        .corner_radius(egui::CornerRadius::same(4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.colored_label(color, msg);
                                if ui.button("Dismiss").clicked() {
                                    close_notification = true;
                                }
                            });
                        });
                    ui.add_space(8.0);
                }
                if close_notification {
                    self.notification_msg = None;
                }

                match self.current_page {
                    AppPage::Dashboard => self.render_dashboard_view(ui),
                    AppPage::FirmwareOta => self.render_ota_view(ui),
                    AppPage::LaporanOtomatis => self.render_report_view(ui),
                }
            });
    }
}

fn main() -> eframe::Result<()> {
    let icon_data = if let Ok(img) = ::image::load_from_memory(include_bytes!("../assets/logo.png"))
    {
        let (w, h) = (img.width(), img.height());
        Some(egui::IconData {
            rgba: img.to_rgba8().into_raw(),
            width: w,
            height: h,
        })
    } else {
        None
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1600.0, 960.0])
        .with_min_inner_size([1280.0, 720.0])
        .with_resizable(true)
        .with_title("GUI E-Nose · Platform 5C");

    if let Some(icon) = icon_data {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "GUI E-Nose",
        options,
        Box::new(|cc| Ok(Box::new(EdgeAiApp::new(cc)))),
    )
}