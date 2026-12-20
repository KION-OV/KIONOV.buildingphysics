"""Build a local test driver using Plan's actual codecs and model kernel.

No CAD sources or drawing data are added to the application or its packages.
The driver never writes to the sibling project and refuses existing outputs.
"""
from pathlib import Path
import argparse
import os
import re
import subprocess
import tempfile

PROBE = r"""
fn main() -> Result<(), String> {
    let paths = std::env::args_os().skip(1).map(std::path::PathBuf::from).collect::<Vec<_>>();
    if paths.len()!=3 || paths[1].exists() || paths[2].exists() {
        return Err("Input, new .kplan and new .json required".into());
    }
    let raw = std::fs::read(&paths[0]).map_err(|e|e.to_string())?;
    let ((d,b),old) = detail::decode_project(&raw)?;
    assert!(!old);
    modellkern::migrate(&paths[0],&paths[1])?;
    let (doc,book,revision)=modellkern::load(&paths[1])?;
    assert_eq!(doc,d);
    assert_eq!(book,b);
    let bytes=detail::encode(&doc,&book);
    assert_eq!(detail::decode(bytes.as_bytes())?, (doc,book));
    use std::io::Write;
    std::fs::OpenOptions::new().create_new(true).write(true).open(&paths[2])
        .and_then(|mut f|f.write_all(bytes.as_bytes())).map_err(|e|e.to_string())?;
    println!("KIONOV.plan roundtrip {} {}", revision.number, revision.digest);
    Ok(())
}
"""


def driver(root, temp, target):
    """Reuse the local Plan release sources without launching a second UI."""
    manifest = (root / "Cargo.toml").read_text(encoding="utf-8")
    manifest = manifest.replace('name = "kionov-plan"', 'name = "kh-plan-io"')
    manifest = re.sub(r"(?m)^(?:default-)?members = .*$", "", manifest)
    manifest = re.sub(r'path = "([^"]+)"', lambda m: 'path = "' + (root / m[1]).as_posix() + '"', manifest)
    (temp / "Cargo.toml").write_text(manifest, encoding="utf-8")
    source = (root / "Cargo.lock").read_text(encoding="utf-8")
    (temp / "Cargo.lock").write_text(source.replace('name = "kionov-plan"', 'name = "kh-plan-io"'), encoding="utf-8")
    for item in (root / "src").rglob("*.rs"):
        text = item.read_text(encoding="utf-8")
        # Only the copies see these paths. Runtime user data is never read.
        text = re.sub(r'((?:include(?:_str|_bytes)?!\(\s*|#\[path\s*=\s*)")([^"]+)"',
                      lambda m: m[1] + (item.parent / m[2]).resolve().as_posix() + '"', text)
        dest = temp / item.relative_to(root)
        dest.parent.mkdir(parents=True, exist_ok=True)
        if dest == temp / "src/main.rs":
            text = text.replace('#![cfg_attr(windows, windows_subsystem = "windows")]',
                                "#![allow(unused,dead_code)]")
            text = text.replace("fn main() {", "fn application_main() {", 1) + PROBE
        dest.write_text(text, encoding="utf-8")
    subprocess.run(["cargo", "build", "--release", "--offline", "--jobs", "2",
                    "--config", "profile.release.package.kh-plan-io.opt-level=0",
                    "--manifest-path", str(temp / "Cargo.toml"), "--target-dir", str(target)], check=True)
    return target / "release" / ("kh-plan-io.exe" if os.name == "nt" else "kh-plan-io")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("sources", nargs="+", type=Path)
    parser.add_argument("--root", type=Path, default=Path("../Plan-Rust"))
    parser.add_argument("--target", type=Path, default=Path("target"))
    parser.add_argument("--dest", type=Path, required=True)
    args = parser.parse_args()
    args.dest.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(prefix="kh-plan-io-") as temp:
        probe = driver(args.root.resolve(), Path(temp), args.target.resolve())
        for n, file in enumerate(args.sources, 1):
            new = args.dest / f"P{n:02}"
            subprocess.run([str(probe), str(file), str(new.with_suffix(".kplan")), str(new.with_suffix(".json"))], check=True)


if __name__ == "__main__":
    main()
