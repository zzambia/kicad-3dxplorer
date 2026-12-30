//! The example board: the Tiny Tapeout 4+ demo board by Pat Deegan
//! (Psychogenic Technologies), Apache 2.0, as shipped with KiCad's demos; see
//! assets/sample/tinytapeout-demo/NOTICE.md. It comes with every 3D model it
//! shows, so it looks complete even where KiCad is not installed.
//!
//! The board and its own 3D models travel inside the program (packed by
//! build.rs). The first time the example is opened they are unpacked into a
//! folder of their own, so the board opens like any other file and finds its
//! models in that folder (see `vrml::resolve`).

use flate2::read::DeflateDecoder;
use std::io::Read;
use std::path::{Path, PathBuf};

const PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/example.pack"));
const FOLDER: &str = "tinytapeout-demo";
const BOARD: &str = "tinytapeout-demo.kicad_pcb";
/// Written last: the folder is complete.
const DONE: &str = ".unpacked";

/// Where the example is unpacked: the user's local application data, else
/// the temporary folder. The name changes with the pack's contents, so a newer
/// program never reuses older files.
fn target_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(std::env::temp_dir);
    // FNV-1a of the pack: short and stable.
    let hash = PACK.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    base.join("KiCad 3Dxplorer").join("examples").join(format!("{FOLDER}-{:08x}", hash as u32))
}

/// The files of the pack: (path inside the folder, contents).
fn entries() -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut data = Vec::new();
    DeflateDecoder::new(PACK).read_to_end(&mut data).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let mut at = 0usize;
    let take = |at: &mut usize, n: usize| -> Result<&[u8], String> {
        let s = data.get(*at..*at + n).ok_or("damaged example pack")?;
        *at += n;
        Ok(s)
    };
    let number = |at: &mut usize| take(at, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    while at < data.len() {
        let n = number(&mut at)?;
        let name = String::from_utf8_lossy(take(&mut at, n)?).into_owned();
        let len = number(&mut at)?;
        out.push((name, take(&mut at, len)?.to_vec()));
    }
    Ok(out)
}

fn unpack(dir: &Path) -> Result<(), String> {
    let files = entries()?;
    if !files.iter().any(|(n, _)| n == BOARD) {
        return Err("the example board is not in this build".into());
    }
    for (name, body) in &files {
        // Only plain relative paths inside the folder.
        if name.split('/').any(|p| p.is_empty() || p == "." || p == "..") || name.contains(':') {
            return Err(format!("bad path in example pack: {name}"));
        }
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, body).map_err(|e| e.to_string())?;
    }
    std::fs::write(dir.join(DONE), b"").map_err(|e| e.to_string())
}

/// The example board's file, unpacked if needed. None when this build has no
/// example or it cannot be written.
pub fn board_path() -> Option<PathBuf> {
    if PACK.is_empty() {
        return None;
    }
    let dir = target_dir();
    if !dir.join(DONE).is_file() {
        if let Err(e) = unpack(&dir) {
            eprintln!("example board: {e}");
            return None;
        }
        // Earlier examples unpacked by older versions are no longer needed.
        if let Some(parent) = dir.parent() {
            for e in std::fs::read_dir(parent).into_iter().flatten().flatten() {
                if e.path() != dir && e.path().join(DONE).is_file() {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
    }
    Some(dir.join(BOARD))
}
