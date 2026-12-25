//! The name of the Rust code this library is built from, put into it (BUILT_FROM in lib.rs), so that what makes the game
//! for others can tell an old one from this checkout's: code_name() in tools/game_copy.sh works out the same name, by
//! `find`, `sort` and `cksum`, and is what this has to agree with (lib.rs's test).
use std::path::{Path, PathBuf};

/// The files the library is built from: all of crates/ but the tests, the Python binding and what an editor or the Mac
/// leaves (.DS_Store)
fn files(folder: &Path, root: &Path, found: &mut Vec<String>) {
    let entries = std::fs::read_dir(folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
    for path in entries.map(|entry| entry.expect("a folder's entry").path()) {
        let name = path.strip_prefix(root).expect("under the root").to_str().expect("a plain name").replace('\\', "/");
        let parts: Vec<&str> = name.split('/').collect();
        if parts[1] == "python" || (parts.len() > 2 && parts[2] == "tests") {
            continue;
        }
        if path.is_dir() {
            // (a file put into it changes the name too)
            if parts.len() > 2 {
                println!("cargo::rerun-if-changed={}", path.display());
            }
            files(&path, root, found);
        } else if !parts[parts.len() - 1].starts_with('.') {
            found.push(name);
        }
    }
}

/// POSIX's `cksum`: a CRC with the length after the bytes
fn cksum(bytes: &[u8]) -> u32 {
    let length = std::iter::successors(Some(bytes.len()), |n| Some(n >> 8)).take_while(|&n| n > 0).map(|n| n as u8);
    let crc = bytes.iter().copied().chain(length).fold(0u32, |crc, byte| {
        (0..8).fold(crc ^ (u32::from(byte) << 24), |c, _| (c << 1) ^ (if c >> 31 == 1 { 0x04c1_1db7 } else { 0 }))
    });
    !crc
}

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("run by cargo")).join("../..");
    let mut names = vec!["Cargo.toml".to_string(), "Cargo.lock".to_string()];
    let mut found = Vec::new();
    files(&root.join("crates"), &root, &mut found);
    found.sort();
    names.append(&mut found);
    let mut all = Vec::new();
    for name in &names {
        let path = root.join(name);
        all.extend_from_slice(format!("{name}\n").as_bytes());
        all.extend(std::fs::read(&path).unwrap_or_else(|e| panic!("{name}: {e}")));
        println!("cargo::rerun-if-changed={}", path.display());
    }
    println!("cargo::rustc-env=ETERNAL_TIDE_CODE={}-{}", cksum(&all), all.len());
}
