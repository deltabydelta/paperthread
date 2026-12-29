//! Prepares the window's resources.
use std::process::Command;

fn main() {
    println!("cargo::rerun-if-changed=../../web");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "macos") {
        link_version_check();
    }
    tauri_build::build();
}

/// The speech library asks at run time which macOS it is on. Apple's compiler keeps that check in a library of its own,
/// which Rust does not link. It is needed as soon as the app is built for an older macOS than this one.
fn link_version_check() {
    let told =
        Command::new("clang").arg("--print-runtime-dir").output().expect("Apple's command line tools are needed");
    println!("cargo::rustc-link-search=native={}", String::from_utf8_lossy(&told.stdout).trim());
    println!("cargo::rustc-link-lib=static=clang_rt.osx");
}
