//! Loader for the VRML (.wrl) component models shipped with KiCad.
//! Only what KiCad's models use: Shapes with a Material and an IndexedFaceSet.

use crate::render::{v3, V3};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct Mesh {
    /// Triangles in model units with a colour each.
    pub tris: Vec<([V3; 3], [f32; 3])>,
    /// Millimetres per model unit (KiCad VRML: 2.54, STEP: 1).
    pub unit: f32,
}

/// Load a VRML or STEP model.
pub fn load_any(path: &Path) -> Option<Mesh> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if ext == "step" || ext == "stp" || ext == "stpz" {
        crate::step::load(path).map(|m| Mesh { tris: m.tris, unit: 1.0 })
    } else {
        load(path)
    }
}

fn tokens(src: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for line in src.lines() {
        let line = match line.find('#') {
            Some(i) => &line[..i],
            None => line,
        };
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let c = bytes[i];
            if c.is_ascii_whitespace() || c == b',' {
                i += 1;
                continue;
            }
            if matches!(c, b'[' | b']' | b'{' | b'}') {
                out.push(&line[i..i + 1]);
                i += 1;
                continue;
            }
            let start = i;
            while i < bytes.len() {
                let c = bytes[i];
                if c.is_ascii_whitespace() || matches!(c, b',' | b'[' | b']' | b'{' | b'}') {
                    break;
                }
                i += 1;
            }
            out.push(&line[start..i]);
        }
    }
    out
}

pub fn load(path: &Path) -> Option<Mesh> {
    let bytes = std::fs::read(path).ok()?;
    let src = String::from_utf8_lossy(&bytes);
    if !src.trim_start().starts_with("#VRML") {
        return None;
    }
    let toks = tokens(&src);
    let mut materials: HashMap<String, [f32; 3]> = HashMap::new();
    let mut color = [0.6f32, 0.6, 0.6];
    let mut points: Vec<V3> = Vec::new();
    let mut tris = Vec::new();
    let mut pending_def: Option<String> = None;
    // Inside a Shape, its faces wait for the end of the Shape: the points
    // (`coord`) and the colour (`appearance`) may come after `coordIndex`,
    // as in the models exported by KiCad StepUp.
    let mut depth = 0usize;
    let mut shape: Option<usize> = None;
    let mut faces: Vec<Vec<usize>> = Vec::new();
    let mut i = 0;
    let num = |s: &str| s.parse::<f32>().ok();
    while i < toks.len() {
        let t = toks[i];
        match t {
            "Shape" if toks.get(i + 1) == Some(&"{") => {
                if shape.is_some() {
                    for f in faces.drain(..) {
                        emit(&f, &points, color, &mut tris);
                    }
                }
                points.clear();
                shape = Some(depth);
                depth += 1;
                i += 2;
                continue;
            }
            "{" => depth += 1,
            "}" => {
                depth = depth.saturating_sub(1);
                if shape == Some(depth) {
                    for f in faces.drain(..) {
                        emit(&f, &points, color, &mut tris);
                    }
                    shape = None;
                }
            }
            "DEF" => {
                // `DEF name Material {...}` names a material; other DEFs are ignored.
                pending_def = toks.get(i + 1).map(|s| s.to_string());
                i += 2;
                if toks.get(i) != Some(&"Material") {
                    pending_def = None;
                }
                continue;
            }
            "USE" => {
                if let Some(name) = toks.get(i + 1) {
                    if let Some(c) = materials.get(*name) {
                        color = *c;
                    }
                }
                i += 2;
                continue;
            }
            "Material" => {
                // Scan this Material block for diffuseColor.
                let def = pending_def.take();
                let mut j = i + 1;
                let mut depth = 0;
                while j < toks.len() {
                    match toks[j] {
                        "{" => depth += 1,
                        "}" => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        "diffuseColor" => {
                            if let (Some(r), Some(g), Some(b)) = (
                                toks.get(j + 1).and_then(|s| num(s)),
                                toks.get(j + 2).and_then(|s| num(s)),
                                toks.get(j + 3).and_then(|s| num(s)),
                            ) {
                                color = [r, g, b];
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                if let Some(d) = def {
                    materials.insert(d, color);
                }
                i = j + 1;
                continue;
            }
            "point" if toks.get(i + 1) == Some(&"[") => {
                points.clear();
                let mut j = i + 2;
                let mut vals = Vec::new();
                while j < toks.len() && toks[j] != "]" {
                    if let Some(v) = num(toks[j]) {
                        vals.push(v);
                    }
                    j += 1;
                }
                for c in vals.chunks_exact(3) {
                    points.push(v3(c[0], c[1], c[2]));
                }
                i = j + 1;
                continue;
            }
            "coordIndex" if toks.get(i + 1) == Some(&"[") => {
                let mut j = i + 2;
                let mut face: Vec<usize> = Vec::new();
                let mut found = Vec::new();
                while j < toks.len() && toks[j] != "]" {
                    if let Ok(v) = toks[j].parse::<i64>() {
                        if v < 0 {
                            found.push(std::mem::take(&mut face));
                        } else {
                            face.push(v as usize);
                        }
                    }
                    j += 1;
                }
                found.push(face);
                if shape.is_some() {
                    faces.extend(found);
                } else {
                    for f in found {
                        emit(&f, &points, color, &mut tris);
                    }
                }
                i = j + 1;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    for f in faces.drain(..) {
        emit(&f, &points, color, &mut tris);
    }
    (!tris.is_empty()).then_some(Mesh { tris, unit: 2.54 })
}

fn emit(face: &[usize], pts: &[V3], color: [f32; 3], out: &mut Vec<([V3; 3], [f32; 3])>) {
    if face.len() < 3 || face.iter().any(|&i| i >= pts.len()) {
        return;
    }
    for k in 1..face.len() - 1 {
        out.push(([pts[face[0]], pts[face[k]], pts[face[k + 1]]], color));
    }
}

/// Where KiCad keeps its 3D models on this computer, for a library variable.
fn default_model_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    #[cfg(windows)]
    {
        for base in ["C:\\Program Files\\KiCad", "C:\\Program Files (x86)\\KiCad"] {
            if let Ok(rd) = std::fs::read_dir(base) {
                let mut vers: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
                vers.sort();
                vers.reverse();
                for ver in vers {
                    v.push(ver.join("share").join("kicad").join("3dmodels"));
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    v.push(PathBuf::from("/Applications/KiCad/KiCad.app/Contents/SharedSupport/3dmodels"));
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        v.push(PathBuf::from("/usr/share/kicad/3dmodels"));
        v.push(PathBuf::from("/usr/local/share/kicad/3dmodels"));
        v.push(PathBuf::from("/usr/share/kicad-packages3D"));
    }
    v
}

fn expand_vars(path: &str, board_dir: Option<&Path>) -> Vec<String> {
    // Find ${VAR} or $(VAR).
    let mut results = vec![String::new()];
    let mut rest = path;
    while let Some(start) = rest.find('$') {
        let after = &rest[start + 1..];
        let (open, close) = match after.chars().next() {
            Some('{') => ('{', '}'),
            Some('(') => ('(', ')'),
            _ => {
                for r in &mut results {
                    r.push_str(&rest[..start + 1]);
                }
                rest = after;
                continue;
            }
        };
        let _ = open;
        let Some(end) = after.find(close) else { break };
        let var = &after[1..end];
        let prefix = &rest[..start];
        let mut values: Vec<String> = Vec::new();
        if var == "KIPRJMOD" {
            if let Some(d) = board_dir {
                values.push(d.to_string_lossy().into_owned());
            }
        } else {
            if let Ok(v) = std::env::var(var) {
                values.push(v);
            }
            if var.contains("3DMODEL") || var == "KISYS3DMOD" {
                // Try other KiCad versions' variables, then the install folders.
                for n in [10, 9, 8, 7, 6] {
                    if let Ok(v) = std::env::var(format!("KICAD{n}_3DMODEL_DIR")) {
                        values.push(v);
                    }
                }
                for d in default_model_dirs() {
                    values.push(d.to_string_lossy().into_owned());
                }
            }
        }
        if values.is_empty() {
            return Vec::new();
        }
        let mut next = Vec::new();
        for r in &results {
            for v in &values {
                next.push(format!("{r}{prefix}{v}"));
            }
        }
        results = next;
        rest = &after[end + 1..];
    }
    for r in &mut results {
        r.push_str(rest);
    }
    results
}

/// Find the model file for a footprint's model path: the file itself, or a
/// VRML/STEP twin with the same name; failing that, a file with the same
/// name somewhere in the board's own folder (boards moved from another
/// computer, or carrying copies of their models).
pub fn resolve(path: &str, board_dir: Option<&Path>) -> Option<PathBuf> {
    // KiCad also writes `:ALIAS:rest`, an alias of a 3D search path.
    let path = match path.strip_prefix(':').and_then(|r| r.split_once(':')) {
        Some((alias, rest)) if !alias.is_empty() && !alias.contains(['/', '\\']) => format!("${{{alias}}}/{rest}"),
        _ => path.to_string(),
    };
    let path = path.as_str();
    let cands: Vec<PathBuf> = expand_vars(path, board_dir)
        .into_iter()
        .map(|c| {
            let p = PathBuf::from(c.replace('\\', "/"));
            match (p.is_relative(), board_dir) {
                (true, Some(d)) => d.join(p),
                _ => p,
            }
        })
        .collect();
    for p in &cands {
        if p.is_file() {
            return Some(p.clone());
        }
    }
    for p in &cands {
        for ext in ["wrl", "step", "stp", "STEP", "WRL"] {
            let q = p.with_extension(ext);
            if q.is_file() {
                return Some(q);
            }
        }
    }
    let stem = Path::new(&path.replace('\\', "/")).file_stem()?.to_string_lossy().to_ascii_lowercase();
    find_in_folder(board_dir?, &stem)
}

/// Model files under a board's folder, by lower-case name without extension
/// (STEP preferred over VRML), listed once per folder.
fn find_in_folder(dir: &Path, stem: &str) -> Option<PathBuf> {
    use std::sync::{Mutex, OnceLock};
    static INDEX: OnceLock<Mutex<HashMap<PathBuf, HashMap<String, PathBuf>>>> = OnceLock::new();
    let mut all = INDEX.get_or_init(Default::default).lock().ok()?;
    let index = all.entry(dir.to_path_buf()).or_insert_with(|| {
        let mut found: HashMap<String, PathBuf> = HashMap::new();
        let mut stack = vec![(dir.to_path_buf(), 0)];
        let mut seen = 0;
        while let Some((d, depth)) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                seen += 1;
                if seen > 50_000 {
                    break;
                }
                let p = e.path();
                if p.is_dir() {
                    if depth < 6 {
                        stack.push((p, depth + 1));
                    }
                    continue;
                }
                let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                let rank = match ext.as_str() {
                    "step" | "stp" => 0,
                    "wrl" => 1,
                    _ => continue,
                };
                let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()) else { continue };
                let better = match found.get(&stem) {
                    Some(old) => {
                        let old_ext = old.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                        rank == 0 && old_ext == "wrl"
                    }
                    None => true,
                };
                if better {
                    found.insert(stem, p);
                }
            }
        }
        found
    });
    index.get(stem).cloned()
}
