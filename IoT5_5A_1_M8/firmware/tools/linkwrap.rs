//! Pembungkus linker: jalankan linker asli, lalu (khusus build release) buat
//! `firmware.bin` dengan `espflash save-image`, sehingga `cargo build
//! --release` langsung menghasilkan file yang siap di-upload ke ThingsBoard.
//!
//! Dipasang lewat `.cargo/config.toml` (`linker = "tools/linkwrap"`) dan
//! dikompilasi otomatis oleh build.rs. Cukup std, tanpa dependency.
//!
//! Environment (opsional): LINKWRAP_LINKER (default xtensa-esp32s3-elf-gcc),
//! LINKWRAP_ESPFLASH (default espflash). Tes: `rustc --test tools/linkwrap.rs`.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let linker = env::var_os("LINKWRAP_LINKER").unwrap_or_else(|| "xtensa-esp32s3-elf-gcc".into());

    // Hanya build release dari binary firmware yang dibuatkan firmware.bin.
    let elf = find_output(&args).filter(|p| is_release_bin(p));
    let bin = bin_path();
    if elf.is_some() {
        // Jangan sampai firmware.bin lama dianggap hasil build ini kalau gagal.
        let _ = fs::remove_file(&bin);
    }

    let status = match Command::new(&linker).args(&args).status() {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "linkwrap: tidak bisa menjalankan {:?}: {e}. Pastikan toolchain esp ada di PATH.",
                linker
            );
            return ExitCode::from(1);
        }
    };
    if !status.success() {
        return ExitCode::from(status.code().unwrap_or(1) as u8);
    }

    if let Some(elf) = elf {
        let espflash = env::var_os("LINKWRAP_ESPFLASH").unwrap_or_else(|| "espflash".into());
        let result = Command::new(&espflash)
            .args(["save-image", "--chip", "esp32s3"])
            .arg(&elf)
            .arg(&bin)
            .status();
        let ok = matches!(&result, Ok(s) if s.success()) && bin.exists();
        if !ok {
            let _ = fs::remove_file(&bin);
            match result {
                Err(e) => eprintln!("linkwrap: tidak bisa menjalankan espflash: {e}. Pasang dengan `cargo install espflash`."),
                Ok(s) => eprintln!("linkwrap: espflash save-image gagal ({s})."),
            }
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}

/// Lokasi firmware.bin: root proyek (Cargo mengisi CARGO_MANIFEST_DIR untuk rustc).
fn bin_path() -> PathBuf {
    env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("firmware.bin")
}

/// Target `-o` dari argumen linker, termasuk yang ada di response file
/// (`@file`) yang dipakai rustc kalau baris perintah terlalu panjang.
fn find_output(args: &[OsString]) -> Option<PathBuf> {
    let mut tokens: Vec<String> = Vec::new();
    for a in args {
        let a = a.to_string_lossy().into_owned();
        match a.strip_prefix('@').map(fs::read_to_string) {
            Some(Ok(content)) => tokens.extend(split_response_file(&content)),
            _ => tokens.push(a),
        }
    }
    let mut out = None;
    let mut it = tokens.iter();
    while let Some(t) = it.next() {
        if t == "-o" {
            out = it.next().map(PathBuf::from);
        }
    }
    out
}

/// Pecah isi response file gaya gcc: dipisah spasi, tanda kutip `'` dan `"`
/// mengelompokkan, backslash meloloskan karakter berikutnya.
fn split_response_file(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match (c, quote) {
            ('\\', _) => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                    in_token = true;
                }
            }
            (q, Some(open)) if q == open => quote = None,
            (q @ ('"' | '\''), None) => {
                quote = Some(q);
                in_token = true;
            }
            (c, None) if c.is_whitespace() => {
                if in_token {
                    out.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            (c, _) => {
                cur.push(c);
                in_token = true;
            }
        }
    }
    if in_token {
        out.push(cur);
    }
    out
}

/// ELF akhir build release: `.../release/deps/<nama>-<hash>` tanpa ekstensi.
fn is_release_bin(p: &Path) -> bool {
    let in_release = p.components().any(|c| c.as_os_str() == "release");
    let in_deps = p.parent().and_then(|d| d.file_name()).is_some_and(|n| n == "deps");
    in_release && in_deps && p.extension().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    #[test]
    fn output_dari_argumen_langsung() {
        let a = os(&["-Wl,--gc-sections", "-o", "t/release/deps/x-1", "a.o"]);
        assert_eq!(find_output(&a), Some(PathBuf::from("t/release/deps/x-1")));
    }

    #[test]
    fn tanpa_output() {
        assert_eq!(find_output(&os(&["-c", "a.c"])), None);
    }

    #[test]
    fn output_dari_response_file_windows() {
        let dir = env::temp_dir().join("linkwrap_test_rsp");
        fs::create_dir_all(&dir).unwrap();
        let rsp = dir.join("args.rsp");
        fs::write(&rsp, "\"-nostartfiles\"\n\"-o\"\n\"C:\\\\p q\\\\release\\\\deps\\\\x-1\"\n\"a.o\"\n").unwrap();
        let a = vec![OsString::from(format!("@{}", rsp.display()))];
        assert_eq!(find_output(&a), Some(PathBuf::from("C:\\p q\\release\\deps\\x-1")));
    }

    #[test]
    fn response_file_kutip_dan_kosong() {
        assert_eq!(split_response_file("a 'b c' \"d e\" f\\ g"), ["a", "b c", "d e", "f g"]);
        assert_eq!(split_response_file("\"\" x"), ["", "x"]);
    }

    #[test]
    fn hanya_release_bin_yang_dibuatkan_bin() {
        assert!(is_release_bin(Path::new("target/xtensa-esp32s3-none-elf/release/deps/esp32s3_ota-ab12")));
        assert!(!is_release_bin(Path::new("target/xtensa-esp32s3-none-elf/debug/deps/esp32s3_ota-ab12")));
        assert!(!is_release_bin(Path::new("target/release/deps/libx-ab12.rlib")));
        assert!(!is_release_bin(Path::new("target/release/esp32s3_ota")));
    }
}
