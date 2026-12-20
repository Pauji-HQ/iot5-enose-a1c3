use std::path::Path;
use std::process::Command;

fn main() {
    linker_be_nice();
    // linkall.x harus jadi linker script terakhir (kalau tidak, bisa bermasalah dengan flip-link).
    println!("cargo:rustc-link-arg=-Tlinkall.x");
    build_linkwrap();
}

/// Kompilasi tools/linkwrap.rs (pembungkus linker yang membuat firmware.bin,
/// lihat .cargo/config.toml) kalau belum ada atau source-nya lebih baru.
/// Pakai rustc langsung, bukan cargo, supaya tidak ikut target Xtensa.
fn build_linkwrap() {
    let src = Path::new("tools/linkwrap.rs");
    let exe = Path::new(if cfg!(windows) { "tools/linkwrap.exe" } else { "tools/linkwrap" });
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed={}", exe.display());

    let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if let (Some(e), Some(s)) = (mtime(exe), mtime(src)) {
        if e >= s {
            return;
        }
    }

    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let status = Command::new(rustc)
        .args(["--edition", "2021", "-O"])
        .arg(src)
        .arg("-o")
        .arg(exe)
        .status();
    match status {
        Ok(s) if s.success() => {}
        other => panic!("Gagal mengompilasi {} ({:?}); firmware.bin tidak akan dibuat.", src.display(), other),
    }
}

fn linker_be_nice() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        let kind = &args[1];
        let what = &args[2];

        match kind.as_str() {
            "undefined-symbol" => match what.as_str() {
                "_stack_start" => {
                    eprintln!();
                    eprintln!("💡 Is the linker script `linkall.x` missing?");
                    eprintln!();
                }
                what if what.starts_with("esp_rtos_") => {
                    eprintln!();
                    eprintln!(
                        "💡 `esp-radio` has no scheduler enabled. Make sure you have initialized `esp-rtos` or provided an external scheduler."
                    );
                    eprintln!();
                }
                "free"
                | "malloc"
                | "calloc"
                | "get_free_internal_heap_size"
                | "malloc_internal"
                | "realloc_internal"
                | "calloc_internal"
                | "free_internal" => {
                    eprintln!();
                    eprintln!(
                        "💡 Did you forget the `esp-alloc` dependency or didn't enable the `compat` feature on it?"
                    );
                    eprintln!();
                }
                _ => (),
            },
            // we don't have anything helpful for "missing-lib" yet
            _ => {
                std::process::exit(1);
            }
        }

        std::process::exit(0);
    }

    println!(
        "cargo:rustc-link-arg=-Wl,--error-handling-script={}",
        std::env::current_exe().unwrap().display()
    );
}
