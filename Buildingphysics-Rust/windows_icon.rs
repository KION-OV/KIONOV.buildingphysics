//! Single-section COFF resource object. Keeps Windows builds offline, including
//! cross builds without an SDK resource compiler. Only integer IDs are needed.
use std::{env, fs, path::Path};

fn u16le(b: &[u8]) -> usize {
    u16::from_le_bytes(b[..2].try_into().unwrap()) as usize
}
fn u32le(b: &[u8]) -> usize {
    u32::from_le_bytes(b[..4].try_into().unwrap()) as usize
}
fn word(buf: &mut Vec<u8>, n: usize) {
    buf.extend(u16::try_from(n).unwrap().to_le_bytes())
}
fn dword(buf: &mut Vec<u8>, n: usize) {
    buf.extend(u32::try_from(n).unwrap().to_le_bytes())
}

fn directory(
    buf: &mut Vec<u8>,
    ids: impl Iterator<Item = usize>,
    base: usize,
    stride: usize,
    child: bool,
) {
    let ids: Vec<_> = ids.collect();
    buf.extend([0; 14]);
    word(buf, ids.len());
    for (i, id) in ids.into_iter().enumerate() {
        dword(buf, id);
        dword(buf, (base + i * stride) | if child { 1 << 31 } else { 0 });
    }
}

pub fn embed(out: &Path) {
    println!("cargo:rerun-if-changed=assets/Icon.ico");
    let ico = fs::read("assets/Icon.ico").unwrap();
    assert_eq!(&ico[..4], &[0, 0, 1, 0]);
    let n = u16le(&ico[4..]);
    assert!(n > 0);
    let mut group = ico[..6].to_vec();
    let mut images = Vec::new();
    for (i, e) in ico[6..6 + 16 * n].chunks_exact(16).enumerate() {
        let offset = u32le(&e[12..]);
        images.push(&ico[offset..offset + u32le(&e[8..])]);
        group.extend(&e[..12]);
        word(&mut group, i + 1);
    }
    images.push(&group);

    // RT_ICON and RT_GROUP_ICON, each with a neutral language entry.
    let mut data = Vec::new();
    let names = 32;
    let group_names = names + 16 + n * 8;
    let languages = group_names + 24;
    let entries = languages + (n + 1) * 24;
    let mut pos = entries + (n + 1) * 16;
    directory(
        &mut data,
        [3, 14].into_iter(),
        names,
        group_names - names,
        true,
    );
    directory(&mut data, 1..=n, languages, 24, true);
    directory(&mut data, [1].into_iter(), languages + n * 24, 0, true);
    for i in 0..=n {
        directory(&mut data, [0].into_iter(), entries + i * 16, 0, false)
    }
    for image in &images {
        dword(&mut data, pos);
        dword(&mut data, image.len());
        data.extend([0; 8]);
        pos += (image.len() + 3) & !3;
    }
    for image in images {
        data.extend(image);
        data.resize(data.len().next_multiple_of(4), 0);
    }
    assert_eq!(pos, data.len());
    // Link each IMAGE_RESOURCE_DATA_ENTRY RVA relative to the section symbol.
    let (machine, addr32nb) = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "x86_64" => (0x8664, 3),
        "x86" => (0x14c, 7),
        "aarch64" => (0xaa64, 2),
        arch => panic!("Windows resource architecture: {arch}"),
    };
    let mut obj = Vec::new();
    let rel = 60 + data.len();
    word(&mut obj, machine);
    word(&mut obj, 1);
    dword(&mut obj, 0);
    dword(&mut obj, rel + 10 * (n + 1));
    dword(&mut obj, 1);
    dword(&mut obj, 0);
    obj.extend(b".rsrc\0\0\0");
    obj.extend([0; 8]);
    for value in [data.len(), 60, rel, 0] {
        dword(&mut obj, value)
    }
    word(&mut obj, n + 1);
    word(&mut obj, 0);
    dword(&mut obj, 0x40300040);
    obj.extend(data);
    for i in 0..=n {
        dword(&mut obj, entries + i * 16);
        dword(&mut obj, 0);
        word(&mut obj, addr32nb);
    }
    obj.extend(b".rsrc\0\0\0");
    dword(&mut obj, 0);
    word(&mut obj, 1);
    word(&mut obj, 0);
    obj.extend([3, 0]);
    dword(&mut obj, 4);
    let file = out.join("program-icon.obj");
    fs::write(&file, obj).unwrap();
    println!(
        "cargo:rustc-link-arg-bin=kionov-buildingphysics={}",
        file.display()
    );
}
