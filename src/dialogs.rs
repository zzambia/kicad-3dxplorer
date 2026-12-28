//! Native Windows file dialogs with file-type filters (GPUI's own dialogs
//! have no filters). They block, so call them from a background task.

use std::path::{Path, PathBuf};

/// Which kind of picture to save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageKind {
    Png,
    Jpeg,
    Pdf,
}

impl ImageKind {
    pub fn of(path: &Path) -> Option<ImageKind> {
        match path.extension()?.to_string_lossy().to_ascii_lowercase().as_str() {
            "png" => Some(ImageKind::Png),
            "jpg" | "jpeg" => Some(ImageKind::Jpeg),
            "pdf" => Some(ImageKind::Pdf),
            _ => None,
        }
    }
}

/// Turn a chosen file into the board to load: a `.kicad_pro` project points
/// to the `.kicad_pcb` with the same name in its folder.
pub fn board_for(path: &Path) -> PathBuf {
    let is_pro = path.extension().map(|e| e.eq_ignore_ascii_case("kicad_pro")).unwrap_or(false);
    if !is_pro {
        return path.to_path_buf();
    }
    let same = path.with_extension("kicad_pcb");
    if same.exists() {
        return same;
    }
    // Otherwise the only (or first) board in the project folder.
    if let Some(dir) = path.parent() {
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut boards: Vec<PathBuf> =
                rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e.eq_ignore_ascii_case("kicad_pcb")).unwrap_or(false)).collect();
            boards.sort();
            if let Some(b) = boards.into_iter().next() {
                return b;
            }
        }
    }
    same
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Filter text: pairs of (label, patterns) separated by NULs, ending in two NULs.
    fn filter(pairs: &[(String, &str)]) -> Vec<u16> {
        let mut v = Vec::new();
        for (label, pat) in pairs {
            v.extend(label.encode_utf16());
            v.push(0);
            v.extend(pat.encode_utf16());
            v.push(0);
        }
        v.push(0);
        v
    }

    pub fn run(owner: isize, save: bool, title: &str, pairs: &[(String, &str)], def_ext: &str, initial: Option<&Path>, name: &str) -> Option<(PathBuf, u32)> {
        unsafe {
            CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        }
        let filter = filter(pairs);
        let title = wide(title);
        let def_ext = wide(def_ext);
        let dir: Option<Vec<u16>> = initial.map(|d| d.as_os_str().encode_wide().chain(std::iter::once(0)).collect());
        let mut buf = vec![0u16; 4096];
        for (i, c) in name.encode_utf16().take(4000).enumerate() {
            buf[i] = c;
        }
        let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner as _;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.lpstrDefExt = def_ext.as_ptr();
        if let Some(d) = &dir {
            ofn.lpstrInitialDir = d.as_ptr();
        }
        ofn.Flags = OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST };
        let ok = unsafe { if save { GetSaveFileNameW(&mut ofn) } else { GetOpenFileNameW(&mut ofn) } };
        if ok == 0 {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some((PathBuf::from(std::ffi::OsString::from_wide(&buf[..len])), ofn.nFilterIndex))
    }
}

/// Ask for a KiCad board or project to open. `owner` is the window handle (0 for none).
#[cfg(windows)]
pub fn open_board(owner: isize, initial: Option<&Path>) -> Option<PathBuf> {
    let pairs = [
        (crate::t!("dlg-filter-both"), "*.kicad_pcb;*.kicad_pro"),
        (crate::t!("dlg-filter-pcb"), "*.kicad_pcb"),
        (crate::t!("dlg-filter-pro"), "*.kicad_pro"),
    ];
    win::run(owner, false, &crate::t!("dlg-open-title"), &pairs, "kicad_pcb", initial, "").map(|(p, _)| p)
}

/// Ask where to save a picture of the view; the extension follows the chosen type.
#[cfg(windows)]
pub fn save_image(owner: isize, initial: Option<&Path>, name: &str) -> Option<(PathBuf, ImageKind)> {
    let pairs = [(crate::t!("dlg-filter-png"), "*.png"), (crate::t!("dlg-filter-jpg"), "*.jpg;*.jpeg")];
    let (mut path, idx) = win::run(owner, true, &crate::t!("dlg-save-image-title"), &pairs, "png", initial, name)?;
    let kind = match ImageKind::of(&path).filter(|k| *k != ImageKind::Pdf) {
        Some(k) => k,
        None => {
            let k = if idx == 2 { ImageKind::Jpeg } else { ImageKind::Png };
            let mut s = path.into_os_string();
            s.push(if k == ImageKind::Jpeg { ".jpg" } else { ".png" });
            path = PathBuf::from(s);
            k
        }
    };
    Some((path, kind))
}

/// Ask where to save an A4 drawing sheet: PDF, PNG or JPEG.
#[cfg(windows)]
pub fn save_sheet(owner: isize, initial: Option<&Path>, name: &str) -> Option<(PathBuf, ImageKind)> {
    let pairs = [(crate::t!("dlg-filter-pdf"), "*.pdf"), (crate::t!("dlg-filter-png"), "*.png"), (crate::t!("dlg-filter-jpg"), "*.jpg;*.jpeg")];
    let (path, idx) = win::run(owner, true, &crate::t!("dlg-sheet-title"), &pairs, "pdf", initial, name)?;
    match ImageKind::of(&path) {
        Some(k) => Some((path, k)),
        None => {
            let (k, ext) = match idx {
                2 => (ImageKind::Png, ".png"),
                3 => (ImageKind::Jpeg, ".jpg"),
                _ => (ImageKind::Pdf, ".pdf"),
            };
            let mut s = path.into_os_string();
            s.push(ext);
            Some((PathBuf::from(s), k))
        }
    }
}

#[cfg(not(windows))]
pub fn save_sheet(_owner: isize, _initial: Option<&Path>, _name: &str) -> Option<(PathBuf, ImageKind)> {
    None
}

#[cfg(not(windows))]
pub fn open_board(_owner: isize, _initial: Option<&Path>) -> Option<PathBuf> {
    None
}

#[cfg(not(windows))]
pub fn save_image(_owner: isize, _initial: Option<&Path>, _name: &str) -> Option<(PathBuf, ImageKind)> {
    None
}
