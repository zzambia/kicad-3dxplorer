//! Build steps:
//! - puts the program icon (assets/icon/app.ico) inside the Windows .exe, so
//!   Explorer, the taskbar and Alt+Tab show it. GPUI loads the window icon
//!   from resource number 1, which is the number `set_icon` uses. The icon is
//!   drawn by tools/make_icon.py;
//! - packs the example board (assets/sample/tinytapeout-demo) into one
//!   compressed file that the program carries and unpacks when it is opened
//!   (src/example.rs).

use std::io::Write;
use std::path::{Path, PathBuf};

const EXAMPLE: &str = "assets/sample/tinytapeout-demo";

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/app.ico");
    println!("cargo:rerun-if-changed={EXAMPLE}");
    println!("cargo:rerun-if-changed=build.rs");
    pack_example();
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon/app.ico")
            .set("ProductName", "KiCad 3Dxplorer")
            .set("FileDescription", "KiCad 3Dxplorer - 3D viewer for KiCad boards");
        if let Err(e) = res.compile() {
            // A missing Windows SDK must not stop the build: the program just
            // falls back to the default icon.
            println!("cargo:warning=icon not embedded: {e}");
        }
    }
}

/// Every file of the example folder, as (path inside the folder with `/`,
/// full path), sorted so the pack is the same on every build.
fn files(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        println!("cargo:rerun-if-changed={}", p.display());
        if p.is_dir() {
            files(&p, base, out);
        } else if let Ok(rel) = p.strip_prefix(base) {
            let rel = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
            out.push((rel, p));
        }
    }
}

/// The pack: for each file, its path length (u32, little endian), path,
/// data length (u32), data; all of it compressed with DEFLATE.
fn pack_example() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("example.pack");
    let mut list = Vec::new();
    files(Path::new(EXAMPLE), Path::new(EXAMPLE), &mut list);
    list.sort();
    let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    for (rel, path) in &list {
        let data = std::fs::read(path).expect("read example file");
        enc.write_all(&(rel.len() as u32).to_le_bytes()).unwrap();
        enc.write_all(rel.as_bytes()).unwrap();
        enc.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
        enc.write_all(&data).unwrap();
    }
    std::fs::write(&out, enc.finish().unwrap()).expect("write example pack");
}
