use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("TARGET").as_deref() == Ok("x86_64-unknown-linux-musl") {
        // musl implements dlopen/dlsym in libc. Its compatibility libdl.a is an
        // empty ar archive which the self-contained Rust cross target omits.
        // Keep this search path private to the PlanReader link step.
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        fs::write(out.join("libdl.a"), b"!<arch>\n").unwrap();
        println!("cargo:rustc-link-search=native={}", out.display());
    }
}
