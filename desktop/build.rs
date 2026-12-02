//! On Linux Rune links libxkbcommon, and without its -dev package there's only the runtime
//! `libxkbcommon.so.0`, no `libxkbcommon.so` for the linker to find: then link that one.

use std::path::Path;

const DIRS: [&str; 4] = [
    "/usr/lib/x86_64-linux-gnu",
    "/usr/lib/aarch64-linux-gnu",
    "/usr/lib64",
    "/usr/lib",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(unix)]
    link_xkbcommon();
}

#[cfg(unix)]
fn link_xkbcommon() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    if DIRS.iter().any(|d| Path::new(d).join("libxkbcommon.so").exists()) {
        return;
    }
    let Some(runtime) = DIRS
        .iter()
        .map(|d| Path::new(d).join("libxkbcommon.so.0"))
        .find(|p| p.exists())
    else {
        return;
    };
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let link = Path::new(&out).join("libxkbcommon.so");
    let _ = std::fs::remove_file(&link);
    if std::os::unix::fs::symlink(&runtime, &link).is_ok() {
        println!("cargo:rustc-link-search=native={out}");
    }
}
