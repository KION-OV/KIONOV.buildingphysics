//! Build the isolated fixed-source worker for the same target as the app.
//! Its own lock file keeps the solver independent of GUI dependency changes.
use std::{env, fs, path::PathBuf, process::Command};

mod windows_icon;

fn main() {
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        windows_icon::embed(&dir);
    }
    let target = env::var("TARGET").unwrap();
    // A second Cargo build below OUT_DIR can exceed the MinGW path limit,
    // including for native Windows builds. Keep its artifacts in a sibling
    // target tree. The target triple below it separates native and cross builds.
    let dest = if cfg!(windows) {
        let base = env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("target")
            });
        base.join("solver-worker")
    } else {
        dir.join("solver-target")
    };
    println!("cargo:rerun-if-changed=build.rs");
    // Never watch Solver64/target (it may also be used for standalone tests).
    for item in fs::read_dir("Solver64").unwrap() {
        let path = item.unwrap().path();
        if path.file_name().unwrap() != "target" {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    let status = Command::new(env::var_os("CARGO").unwrap())
        .args([
            "build",
            "--locked",
            "--release",
            "--manifest-path",
            "Solver64/Cargo.toml",
            "--no-default-features",
            "--bin",
            "hygro3d",
            "--target",
            &target,
        ])
        .arg("--target-dir")
        .arg(&dest)
        .status()
        .expect("Hygro3D · Cargo");
    assert!(status.success(), "Hygro3D · {status}");
    let name = if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        "hygro3d.exe"
    } else {
        "hygro3d"
    };
    fs::copy(
        dest.join(target).join("release").join(name),
        dir.join("solver64.bin"),
    )
    .expect("Hygro3D · worker");
}
