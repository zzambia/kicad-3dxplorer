//! Turns a parsed board into 3D triangles: the board slab with its textured
//! faces, the cut edges, drilled holes, and the components.

use crate::pcb::{Board, Footprint, Xf, P};
use crate::render::{v3, Scene, Tri, V3};
use crate::texture::Texture;
use crate::vrml;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneOptions {
    pub components: bool,
    pub smd: bool,
    pub tht: bool,
    pub models: bool,
    /// Silkscreen colour, or None when the silkscreen is hidden.
    pub silk: Option<[f32; 3]>,
    /// Solder joints on the pads of fitted components.
    pub solder: bool,
    /// Also show parts marked "do not populate" (with their solder), as if
    /// they were fitted. Off: they are left off the board, as built.
    pub dnp: bool,
}

/// The layer stack view and net highlight (see stack.rs).
#[derive(Default)]
pub struct Layers {
    /// Flat shapes of every layer, made once per board when first needed.
    pub geo: Option<Arc<crate::stack::StackGeo>>,
    /// Draw the board as its layer stack.
    pub stack: Option<crate::stack::StackView>,
    /// Net drawn highlighted over the ordinary board.
    pub net: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ModelStatus {
    Loaded(PathBuf),
    Missing,
    Box,
    None,
}

#[derive(Default)]
pub struct ModelCache {
    files: HashMap<PathBuf, Option<Arc<vrml::Mesh>>>,
}

impl ModelCache {
    fn get(&mut self, path: &PathBuf) -> Option<Arc<vrml::Mesh>> {
        self.files.entry(path.clone()).or_insert_with(|| vrml::load_any(path).map(Arc::new)).clone()
    }

    /// Load many model files at once, spread over the processor cores.
    fn preload(&mut self, paths: Vec<PathBuf>) {
        let todo: Vec<PathBuf> = paths.into_iter().filter(|p| !self.files.contains_key(p)).collect();
        if todo.is_empty() {
            return;
        }
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16);
        let next = std::sync::atomic::AtomicUsize::new(0);
        let results: Vec<(PathBuf, Option<Arc<vrml::Mesh>>)> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    s.spawn(|| {
                        let mut out = Vec::new();
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            let Some(p) = todo.get(i) else { break };
                            out.push((p.clone(), vrml::load_any(p).map(Arc::new)));
                        }
                        out
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
        });
        self.files.extend(results);
    }
}

pub struct BuildInfo {
    pub status: Vec<ModelStatus>,
    pub models_loaded: usize,
    pub triangles: usize,
}

#[inline]
fn w3(p: P, z: f64) -> V3 {
    v3(p.0 as f32, -p.1 as f32, z as f32)
}

fn quad(out: &mut Vec<Tri>, a: V3, b: V3, c: V3, d: V3, color: [f32; 3], obj: u32, shine: f32) {
    out.push(Tri::flat([a, b, c], color, obj, shine));
    out.push(Tri::flat([a, c, d], color, obj, shine));
}

/// A box given by a footprint-local rectangle, extruded between z0 and z1.
fn add_box(out: &mut Vec<Tri>, xf: &Xf, min: P, max: P, z0: f64, z1: f64, color: [f32; 3], obj: u32, shine: f32) {
    let c = [(min.0, min.1), (max.0, min.1), (max.0, max.1), (min.0, max.1)].map(|p| xf.apply(p));
    let lo: Vec<V3> = c.iter().map(|p| w3(*p, z0)).collect();
    let hi: Vec<V3> = c.iter().map(|p| w3(*p, z1)).collect();
    quad(out, hi[0], hi[1], hi[2], hi[3], color, obj, shine);
    quad(out, lo[0], lo[1], lo[2], lo[3], color, obj, shine);
    let side = [color[0] * 0.92, color[1] * 0.92, color[2] * 0.92];
    for i in 0..4 {
        let j = (i + 1) % 4;
        quad(out, lo[i], lo[j], hi[j], hi[i], side, obj, shine);
    }
}

/// A flat disc lying on a plane at height z.
fn add_disc(out: &mut Vec<Tri>, c: P, r: f64, z: f64, color: [f32; 3], obj: u32) {
    let n = 12;
    let pts = crate::pcb::circle_pts(c, r, n);
    for i in 0..n {
        out.push(Tri::flat([w3(c, z), w3(pts[i], z), w3(pts[(i + 1) % n], z)], color, obj, 0.0));
    }
}

/// Vertical walls along a closed loop.
fn add_walls(out: &mut Vec<Tri>, pts: &[P], z0: f64, z1: f64, color: [f32; 3], obj: u32, shine: f32) {
    let n = pts.len();
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        if (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9 {
            continue;
        }
        quad(out, w3(a, z0), w3(b, z0), w3(b, z1), w3(a, z1), color, obj, shine);
    }
}

fn capsule_loop(a: P, b: P, r: f64) -> Vec<P> {
    // Enough sides that holes stay round when seen up close.
    let n = ((16.0 + r * 24.0) as usize).clamp(16, 48);
    if (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9 {
        return crate::pcb::circle_pts(a, r, n);
    }
    let dir = (b.1 - a.1).atan2(b.0 - a.0);
    let half = n / 2;
    let mut v = Vec::new();
    use std::f64::consts::{FRAC_PI_2, PI};
    for i in 0..=half {
        let t = dir - FRAC_PI_2 + PI * i as f64 / half as f64;
        v.push((b.0 + r * t.cos(), b.1 + r * t.sin()));
    }
    for i in 0..=half {
        let t = dir + FRAC_PI_2 + PI * i as f64 / half as f64;
        v.push((a.0 + r * t.cos(), a.1 + r * t.sin()));
    }
    v
}

fn prefix(reference: &str) -> String {
    reference.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_ascii_uppercase()
}

const BLACK: [f32; 3] = [0.09, 0.09, 0.10];
const TIN: [f32; 3] = [0.80, 0.80, 0.82];
const GOLD: [f32; 3] = [0.86, 0.70, 0.34];

fn led_color(fp: &Footprint) -> [f32; 3] {
    let v = format!("{} {}", fp.value, fp.lib).to_ascii_lowercase();
    if v.contains("green") || v.contains("verde") {
        [0.35, 0.90, 0.40]
    } else if v.contains("blue") || v.contains("blu") {
        [0.35, 0.55, 1.0]
    } else if v.contains("yellow") || v.contains("giall") || v.contains("amber") {
        [1.0, 0.85, 0.25]
    } else if v.contains("white") || v.contains("bianc") {
        [0.95, 0.95, 0.90]
    } else {
        [0.95, 0.25, 0.22]
    }
}

/// Simple stand-in body for a component without a 3D model.
fn add_component_box(out: &mut Vec<Tri>, fp: &Footprint, obj: u32, thickness: f64) {
    let Some((min, max)) = fp.body else { return };
    // The designer hid its model and gave it no visible one: show nothing,
    // as KiCad does.
    if fp.hidden_models > 0 && fp.models.is_empty() {
        return;
    }
    let lib = fp.lib.to_ascii_lowercase();
    let pre = prefix(&fp.reference);
    if fp.board_only
        || ["mountinghole", "testpoint", "fiducial", "logo", "nettie", "symbol", "jumper:solderjumper"].iter().any(|k| lib.contains(k))
        || matches!(pre.as_str(), "TP" | "H" | "MH" | "FID" | "LOGO" | "NT" | "G" | "REF")
    {
        return;
    }
    let xf = fp.xf();
    let (bw, bl) = (max.0 - min.0, max.1 - min.1);
    let small = bw.max(bl) < 3.6;
    let up = if fp.back { -1.0 } else { 1.0 };
    let z0 = if fp.back { 0.0 } else { thickness };
    let zh = |h: f64| z0 + up * h;

    // Two-terminal parts: body with metal end caps along the long axis.
    let passive = |out: &mut Vec<Tri>, h: f64, body: [f32; 3], caps: [f32; 3]| {
        let along_x = bw >= bl;
        let len = if along_x { bw } else { bl };
        let cap = len * 0.2;
        if along_x {
            add_box(out, &xf, (min.0, min.1), (min.0 + cap, max.1), z0, zh(h), caps, obj, 0.5);
            add_box(out, &xf, (min.0 + cap, min.1), (max.0 - cap, max.1), z0, zh(h), body, obj, 0.05);
            add_box(out, &xf, (max.0 - cap, min.1), (max.0, max.1), z0, zh(h), caps, obj, 0.5);
        } else {
            add_box(out, &xf, (min.0, min.1), (max.0, min.1 + cap), z0, zh(h), caps, obj, 0.5);
            add_box(out, &xf, (min.0, min.1 + cap), (max.0, max.1 - cap), z0, zh(h), body, obj, 0.05);
            add_box(out, &xf, (min.0, max.1 - cap), (max.0, max.1), z0, zh(h), caps, obj, 0.5);
        }
    };
    let pins = |out: &mut Vec<Tri>, top: f64, bottom: f64| {
        let inv = Xf { pos: (0.0, 0.0), angle: -fp.angle };
        for pad in &fp.pads {
            if pad.drill.is_none() || !pad.plated {
                continue;
            }
            let l = inv.apply((pad.pos.0 - fp.pos.0, pad.pos.1 - fp.pos.1));
            let s = 0.32;
            add_box(out, &xf, (l.0 - s, l.1 - s), (l.0 + s, l.1 + s), zh(bottom), zh(top), GOLD, obj, 0.6);
        }
    };

    match pre.as_str() {
        "R" | "RN" | "F" if small => passive(out, (bw.min(bl) * 0.5).clamp(0.3, 0.6), [0.10, 0.10, 0.11], TIN),
        "C" if small => passive(out, (bw.min(bl) * 0.75).clamp(0.4, 1.2), [0.66, 0.50, 0.32], TIN),
        "L" | "FB" if small => passive(out, (bw.min(bl) * 0.75).clamp(0.4, 1.2), [0.24, 0.24, 0.26], TIN),
        "D" | "LED" if small => {
            if lib.contains("led") || pre == "LED" || fp.value.to_ascii_lowercase().contains("led") {
                passive(out, 0.8, led_color(fp), TIN)
            } else {
                passive(out, 0.9, BLACK, TIN)
            }
        }
        "Y" | "X" | "XTAL" if !lib.contains("conn") => {
            let h = if fp.through_hole { 3.5 } else { 0.9 };
            add_box(out, &xf, min, max, z0, zh(h), TIN, obj, 0.6);
        }
        "J" | "P" | "CN" | "CON" | "X" | "USB" => {
            if lib.contains("usb") || lib.contains("rj45") || lib.contains("barrel") {
                add_box(out, &xf, min, max, z0, zh(3.2), [0.74, 0.74, 0.78], obj, 0.6);
            } else if fp.through_hole && lib.contains("pinheader") {
                add_box(out, &xf, min, max, z0, zh(2.5), BLACK, obj, 0.1);
                pins(out, 8.5, -3.0);
            } else if fp.through_hole && lib.contains("pinsocket") {
                add_box(out, &xf, min, max, z0, zh(8.5), BLACK, obj, 0.1);
                pins(out, 0.0, -3.0);
            } else if fp.through_hole {
                add_box(out, &xf, min, max, z0, zh(6.0), [0.93, 0.92, 0.86], obj, 0.1);
                pins(out, 0.0, -3.0);
            } else {
                add_box(out, &xf, min, max, z0, zh(2.5), [0.93, 0.92, 0.86], obj, 0.1);
            }
        }
        "SW" | "S" | "BTN" | "K" => {
            let h = if fp.through_hole { 3.5 } else { 1.8 };
            add_box(out, &xf, min, max, z0, zh(h), [0.72, 0.72, 0.75], obj, 0.4);
            let (cx, cy) = ((min.0 + max.0) / 2.0, (min.1 + max.1) / 2.0);
            let r = bw.min(bl) * 0.28;
            add_box(out, &xf, (cx - r, cy - r), (cx + r, cy + r), zh(h), zh(h + 1.5), [0.12, 0.12, 0.13], obj, 0.1);
            if fp.through_hole {
                pins(out, 0.0, -2.5);
            }
        }
        "BT" => add_box(out, &xf, min, max, z0, zh(3.0), TIN, obj, 0.6),
        _ => {
            // Integrated circuits and everything else: a dark package.
            let h = if lib.contains("dip") || fp.through_hole {
                3.3
            } else if lib.contains("qfn") || lib.contains("dfn") || lib.contains("lga") {
                0.85
            } else if lib.contains("bga") {
                1.2
            } else if lib.contains("sot") || lib.contains("tssop") || lib.contains("msop") {
                1.0
            } else if lib.contains("soic") || lib.contains("so-") {
                1.5
            } else if lib.contains("qfp") {
                1.4
            } else if pre == "C" {
                4.5
            } else {
                1.2
            };
            let body = if pre == "C" && !small { [0.16, 0.24, 0.55] } else { BLACK };
            let lift = if fp.through_hole && lib.contains("dip") { 0.5 } else { 0.0 };
            add_box(out, &xf, min, max, zh(lift), zh(h + lift), body, obj, 0.12);
            if fp.through_hole {
                pins(out, lift + 0.6, -2.5);
            }
            // Pin-1 marker for multi-pin packages.
            if fp.pads.len() >= 4 && body == BLACK {
                if let Some(p1) = fp.pads.iter().find(|p| p.number == "1" || p.number == "A1") {
                    let inv = Xf { pos: (0.0, 0.0), angle: -fp.angle };
                    let l = inv.apply((p1.pos.0 - fp.pos.0, p1.pos.1 - fp.pos.1));
                    let (cx, cy) = ((min.0 + max.0) / 2.0, (min.1 + max.1) / 2.0);
                    let r = (bw.min(bl) * 0.08).clamp(0.2, 0.6);
                    let mx = if l.0 < cx { min.0 + r * 2.2 } else { max.0 - r * 2.2 };
                    let my = if l.1 < cy { min.1 + r * 2.2 } else { max.1 - r * 2.2 };
                    add_disc(out, xf.apply((mx, my)), r, zh(h + lift + 0.01), [0.40, 0.40, 0.42], obj);
                }
            }
        }
    }
}

fn rot(v: V3, axis: usize, deg: f64) -> V3 {
    let (s, c) = (deg.to_radians() as f32).sin_cos();
    match axis {
        0 => v3(v.x, v.y * c - v.z * s, v.y * s + v.z * c),
        1 => v3(v.x * c + v.z * s, v.y, -v.x * s + v.z * c),
        _ => v3(v.x * c - v.y * s, v.x * s + v.y * c, v.z),
    }
}


/// Solder colour: bright tin, shiny.
const SOLDER: [f32; 3] = [0.84, 0.85, 0.87];
const SOLDER_SHINE: f32 = 0.7;

/// Rings from a pad's outline towards a target, as solder surfaces:
/// `ring(a)` gives the outline point i moved a fraction a of the way, and
/// `height(a)` the height there. The last ring is closed with a cap.
fn solder_rings(out: &mut Vec<Tri>, outline: &[P], target: &dyn Fn(usize, f64) -> P, height: &dyn Fn(usize, f64) -> f64, rings: usize, z0: f64, up: f64, obj: u32) {
    let n = outline.len();
    if n < 3 {
        return;
    }
    let at = |i: usize, a: f64| w3(target(i, a), z0 + up * height(i, a));
    for k in 0..rings {
        let (a0, a1) = (k as f64 / rings as f64, (k + 1) as f64 / rings as f64);
        for i in 0..n {
            let j = (i + 1) % n;
            let (p, q, r, s) = (at(i, a0), at(j, a0), at(j, a1), at(i, a1));
            out.push(Tri::flat([p, q, r], SOLDER, obj, SOLDER_SHINE));
            out.push(Tri::flat([p, r, s], SOLDER, obj, SOLDER_SHINE));
        }
    }
    // Cap: a fan round the centre of the last ring.
    let last: Vec<V3> = (0..n).map(|i| at(i, 1.0)).collect();
    let c = last.iter().fold(V3::default(), |acc, p| acc + *p) * (1.0 / n as f32);
    for i in 0..n {
        out.push(Tri::flat([c, last[i], last[(i + 1) % n]], SOLDER, obj, SOLDER_SHINE));
    }
}

/// A pad's outline for its solder, coarser than the copper's: 16 sides for
/// round pads and 5 points per rounded corner are plenty under solder.
fn solder_outline(pad: &crate::pcb::Pad) -> Option<Vec<P>> {
    use crate::pcb::PadShape;
    use std::f64::consts::{FRAC_PI_2, TAU};
    let (w, h) = pad.size;
    let rounded = |r: f64| -> Vec<P> {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let (x, y) = (w / 2.0 - r, h / 2.0 - r);
        let mut v = Vec::with_capacity(20);
        for (k, c) in [(x, y), (-x, y), (-x, -y), (x, -y)].into_iter().enumerate() {
            for i in 0..5 {
                let a = FRAC_PI_2 * (k as f64 + i as f64 / 4.0);
                v.push((c.0 + r * a.cos(), c.1 + r * a.sin()));
            }
        }
        v
    };
    let local: Vec<P> = match &pad.shape {
        PadShape::Circle => (0..16).map(|i| {
            let a = TAU * i as f64 / 16.0;
            (w / 2.0 * a.cos(), w / 2.0 * a.sin())
        }).collect(),
        PadShape::Oval => rounded(w.min(h) / 2.0),
        PadShape::RoundRect(ratio) if ratio * w.min(h) > 1e-6 => rounded(ratio * w.min(h)),
        PadShape::Rect | PadShape::RoundRect(_) => vec![(-w / 2.0, -h / 2.0), (w / 2.0, -h / 2.0), (w / 2.0, h / 2.0), (-w / 2.0, h / 2.0)],
        PadShape::Custom(_) => return pad.outlines().pop().filter(|o| o.len() >= 3),
    };
    let xf = Xf { pos: pad.pos, angle: pad.angle };
    // Long straight sides get points every so often, so the solder's
    // surface along them is made of narrow pieces that shade smoothly
    // (one long thin strip per side smears the lighting).
    let perimeter: f64 = (0..local.len()).map(|i| {
        let (a, b) = (local[i], local[(i + 1) % local.len()]);
        ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
    }).sum();
    if matches!(pad.shape, PadShape::Circle) {
        return Some(local.into_iter().map(|p| xf.apply(p)).collect());
    }
    let step = (perimeter / 24.0).max(0.15);
    let mut dense = Vec::with_capacity(local.len() * 2);
    for i in 0..local.len() {
        let (a, b) = (local[i], local[(i + 1) % local.len()]);
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let n = ((len / step).ceil() as usize).clamp(1, 16);
        for k in 0..n {
            let t = k as f64 / n as f64;
            dense.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }
    Some(dense.into_iter().map(|p| xf.apply(p)).collect())
}

/// Where a part's terminal (lead foot, end cap) sits over a pad, from the
/// low triangles of its 3D model: a rectangle in the pad's own axes and the
/// terminal's height above the board on a small grid.
struct Terminal {
    min: P,
    max: P,
    /// Grid over the pad: (x0, y0, cell size x, cell size y, columns, heights).
    x0: f64,
    y0: f64,
    cx: f64,
    cy: f64,
    n: usize,
    h: Vec<f64>,
    /// Height of the terminal's foot (the flat part resting on the pad).
    foot: f64,
}

impl Terminal {
    fn height_at(&self, q: P) -> f64 {
        let i = (((q.0 - self.x0) / self.cx) as isize).clamp(0, self.n as isize - 1) as usize;
        let j = (((q.1 - self.y0) / self.cy) as isize).clamp(0, self.n as isize - 1) as usize;
        let v = self.h[j * self.n + i];
        if v > 0.0 {
            return v;
        }
        // Not right there: the nearest covered cell.
        let mut best = (f64::MAX, 0.0);
        for jj in 0..self.n {
            for ii in 0..self.n {
                let v = self.h[jj * self.n + ii];
                if v > 0.0 {
                    let d = (ii as f64 - i as f64).powi(2) + (jj as f64 - j as f64).powi(2);
                    if d < best.0 {
                        best = (d, v);
                    }
                }
            }
        }
        best.1
    }
}

const TERMINAL_GRID: usize = 10;

/// Colours of metal in component models: tin, silver, nickel or gold.
fn is_metal(c: [f32; 3]) -> bool {
    let lum = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    let sat = c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
    let grey = lum > 0.45 && sat < 0.2;
    let gold = c[0] > 0.6 && c[1] > 0.45 && c[2] < 0.5 && c[0] > c[2] + 0.2;
    grey || gold
}

fn terminal_over(pad: &crate::pcb::Pad, model: &[[V3; 3]], surface: f64, up: f64) -> Option<Terminal> {
    if model.is_empty() {
        return None;
    }
    let (w, h) = pad.size;
    let (hw, hh) = (w / 2.0, h / 2.0);
    let c = pad.pos;
    let (s, co) = pad.angle.to_radians().sin_cos();
    // Pad-local coordinates and height above the board's surface.
    let local = |v: V3| {
        let (dx, dy) = (v.x as f64 - c.0, -(v.y as f64) - c.1);
        (dx * co - dy * s, dx * s + dy * co, up * (v.z as f64 - surface))
    };
    let n = TERMINAL_GRID;
    let (cx, cy) = (w / n as f64, h / n as f64);
    let mut grid = vec![0.0f64; n * n];
    // Terminals are made of faces about as small as the pad; a body's faces
    // span far beyond it.
    let span = w.max(h) * 2.5 + 0.3;
    for t in model {
        let p = t.map(local);
        // Only the low parts (leads, end caps, the underside of bodies).
        if p.iter().any(|q| q.2 > 1.5 || q.2 < -0.05) {
            continue;
        }
        let (x0, x1) = (p[0].0.min(p[1].0).min(p[2].0), p[0].0.max(p[1].0).max(p[2].0));
        let (y0, y1) = (p[0].1.min(p[1].1).min(p[2].1), p[0].1.max(p[1].1).max(p[2].1));
        if x1 < -hw || x0 > hw || y1 < -hh || y0 > hh || x1 - x0 > span || y1 - y0 > span {
            continue;
        }
        let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
        if area.abs() < 1e-12 {
            continue;
        }
        let i0 = (((x0 + hw) / cx).floor().max(0.0) as usize).min(n - 1);
        let i1 = (((x1 + hw) / cx).ceil().max(0.0) as usize).min(n);
        let j0 = (((y0 + hh) / cy).floor().max(0.0) as usize).min(n - 1);
        let j1 = (((y1 + hh) / cy).ceil().max(0.0) as usize).min(n);
        for j in j0..j1 {
            for i in i0..i1 {
                let (x, y) = (-hw + (i as f64 + 0.5) * cx, -hh + (j as f64 + 0.5) * cy);
                let b1 = ((x - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (y - p[0].1)) / area;
                let b2 = ((p[1].0 - p[0].0) * (y - p[0].1) - (x - p[0].0) * (p[1].1 - p[0].1)) / area;
                if b1 < -1e-9 || b2 < -1e-9 || b1 + b2 > 1.0 + 1e-9 {
                    continue;
                }
                let z = p[0].2 + b1 * (p[1].2 - p[0].2) + b2 * (p[2].2 - p[0].2);
                let cell = &mut grid[j * n + i];
                *cell = cell.max(z.max(0.0) + 1e-6);
            }
        }
    }
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for j in 0..n {
        for i in 0..n {
            if grid[j * n + i] > 0.0 {
                lo = (lo.0.min(-hw + i as f64 * cx), lo.1.min(-hh + j as f64 * cy));
                hi = (hi.0.max(-hw + (i + 1) as f64 * cx), hi.1.max(-hh + (j + 1) as f64 * cy));
            }
        }
    }
    if lo.0 > hi.0 {
        return None;
    }
    // The foot: a low share of the covered heights (a gull-wing lead rises
    // towards the body over the pad's inner end; that is not where solder goes).
    let mut hs: Vec<f64> = grid.iter().copied().filter(|v| *v > 0.0).collect();
    hs.sort_by(f64::total_cmp);
    let foot = hs[(hs.len() * 3 / 10).min(hs.len() - 1)];
    Some(Terminal { min: lo, max: hi, x0: -hw, y0: -hh, cx, cy, n, h: grid, foot })
}

/// Solder on a footprint's pads: a low rounded mound on surface-mount pads
/// that have solder paste, and on through-hole pads a fillet rising to the
/// pin on the soldered side, plus a thin one on the component side.
fn add_solder(out: &mut Vec<Tri>, fp: &Footprint, obj: u32, thickness: f64, model: &[[V3; 3]]) {
    let lib = fp.lib.to_ascii_lowercase();
    if fp.board_only || ["mountinghole", "fiducial", "nettie", "logo"].iter().any(|k| lib.contains(k)) {
        return;
    }
    // Just off the copper, so the rim does not flicker against the board.
    const LIFT: f64 = 0.004;
    for pad in &fp.pads {
        let Some(outline) = solder_outline(pad) else { continue };
        let c = pad.pos;
        let (w, h) = pad.size;
        let small = w.min(h);
        match pad.drill {
            None => {
                let top = pad.on("F.Cu") && (pad.on("F.Paste") || pad.on("*.Paste"));
                let bottom = pad.on("B.Cu") && (pad.on("B.Paste") || pad.on("*.Paste"));
                if !top && !bottom {
                    continue;
                }
                let (z0, up) = if top { (thickness + LIFT, 1.0) } else { (-LIFT, -1.0) };
                // Reflowed paste: about a tenth of a millimetre, less on tiny pads.
                let hmax = (small * 0.3).clamp(0.03, 0.12);
                let target = |i: usize, a: f64| {
                    let p = outline[i];
                    let s = 1.0 - 0.45 * a * a;
                    (c.0 + (p.0 - c.0) * s, c.1 + (p.1 - c.1) * s)
                };
                // A part's terminal over the pad: a concave fillet from the
                // pad's edge up the side of the terminal, as reflowed solder
                // wets a lead or an end cap.
                if let Some(term) = terminal_over(pad, model, if top { thickness } else { 0.0 }, up) {
                    let (s, co) = pad.angle.to_radians().sin_cos();
                    let to_local = |p: P| {
                        let (dx, dy) = (p.0 - c.0, p.1 - c.1);
                        (dx * co - dy * s, dx * s + dy * co)
                    };
                    let to_board = |l: P| (l.0 * co + l.1 * s + c.0, -l.0 * s + l.1 * co + c.1);
                    let ends: Vec<(P, P, f64)> = outline
                        .iter()
                        .map(|&p| {
                            let l = to_local(p);
                            let q = (l.0.clamp(term.min.0, term.max.0), l.1.clamp(term.min.1, term.max.1));
                            // Up most of the terminal's height there, as a wetted fillet does.
                            let h = (term.height_at(q) * 0.7).min(term.foot * 1.2).clamp(0.03, 0.45);
                            (l, q, h)
                        })
                        .collect();
                    let target = |i: usize, a: f64| {
                        let (l, q, _) = ends[i];
                        to_board((l.0 + (q.0 - l.0) * a, l.1 + (q.1 - l.1) * a))
                    };
                    // Concave: flat where it wets the pad, steep against the terminal.
                    let height = |i: usize, a: f64| ends[i].2 * a.powf(1.8) + 0.012 * (1.0 - a);
                    solder_rings(out, &outline, &target, &height, 5, z0, up, obj);
                    continue;
                }
                let height = |_: usize, a: f64| hmax * (a * std::f64::consts::FRAC_PI_2).sin();
                solder_rings(out, &outline, &target, &height, 4, z0, up, obj);
            }
            Some((dw, dh)) => {
                if !pad.plated || dw <= 0.0 {
                    continue;
                }
                // The pin: a little narrower than the hole.
                let pin = dw.min(dh) * 0.5 * 0.7;
                let toward_pin = |i: usize, a: f64| {
                    let p = outline[i];
                    let (dx, dy) = (p.0 - c.0, p.1 - c.1);
                    let d = (dx * dx + dy * dy).sqrt().max(1e-9);
                    let q = (c.0 + dx / d * pin, c.1 + dy / d * pin);
                    (p.0 + (q.0 - p.0) * a, p.1 + (q.1 - p.1) * a)
                };
                // Soldered side (opposite the component): a concave fillet up the pin.
                let hs = (dw.min(dh) * 0.9).clamp(0.3, 0.9);
                let (z_sold, up_sold) = if fp.back { (thickness + LIFT, 1.0) } else { (-LIFT, -1.0) };
                solder_rings(out, &outline, &toward_pin, &|_, a: f64| hs * a.powf(2.2), 4, z_sold, up_sold, obj);
                // Component side: a thin ring of solder drawn up through the hole.
                let hc = (small * 0.08).clamp(0.03, 0.12);
                let (z_comp, up_comp) = if fp.back { (-LIFT, -1.0) } else { (thickness + LIFT, 1.0) };
                solder_rings(out, &outline, &toward_pin, &|_, a: f64| hc * a.powf(1.5), 2, z_comp, up_comp, obj);
            }
        }
    }
}

fn add_model(out: &mut Vec<Tri>, fp: &Footprint, m: &crate::pcb::Model3d, mesh: &vrml::Mesh, obj: u32, thickness: f64) {
    let unit = mesh.unit;
    for (tri, color) in &mesh.tris {
        let p = tri.map(|v| {
            let mut q = v3(v.x * unit * m.scale[0] as f32, v.y * unit * m.scale[1] as f32, v.z * unit * m.scale[2] as f32);
            q = rot(q, 0, -m.rotate[0]);
            q = rot(q, 1, -m.rotate[1]);
            q = rot(q, 2, -m.rotate[2]);
            q = q + v3(m.offset[0] as f32, m.offset[1] as f32, m.offset[2] as f32);
            if fp.back {
                // KiCad flips bottom parts with a half turn around Y then Z.
                q = v3(q.x, -q.y, -q.z);
            }
            q = rot(q, 2, fp.angle);
            q + v3(fp.pos.0 as f32, -fp.pos.1 as f32, if fp.back { 0.0 } else { thickness as f32 })
        });
        let lum = color[0] * 0.3 + color[1] * 0.59 + color[2] * 0.11;
        let shine = if lum > 0.6 && (color[0] - color[2]).abs() < 0.25 { 0.5 } else { 0.1 };
        out.push(Tri::flat(p, *color, obj, shine));
    }
}

pub fn build(
    board: &Board,
    masks: &crate::texture::LayerMasks,
    top: Arc<Texture>,
    bottom: Arc<Texture>,
    opts: &SceneOptions,
    cache: &mut ModelCache,
    layers: &Layers,
) -> (Scene, BuildInfo) {
    let t = board.thickness;
    let cv = &masks.cv;
    let mut tris: Vec<Tri> = Vec::new();
    // The layer stack instead of the textured board: each layer at its depth,
    // maybe pulled apart; components move with the outer layers.
    let mut shifts = (0.0, 0.0);
    if let (Some(view), Some(geo)) = (&layers.stack, &layers.geo) {
        shifts = crate::stack::add_stack(&mut tris, board, geo, view);
    }
    let slab = layers.stack.is_none();

    // Board faces, textured; pixels outside the outline or in holes are transparent.
    let (ox, oy) = cv.origin;
    let (wmm, hmm) = (cv.w as f64 / cv.scale, cv.h as f64 / cv.scale);
    // The faces are cut into small tiles: huge triangles lose depth precision up
    // close, which made silkscreen and hole walls flicker through the surface.
    let tile = (wmm.max(hmm) / 96.0).clamp(0.5, 2.0);
    let (nx, ny) = ((wmm / tile).ceil().max(1.0) as usize, (hmm / tile).ceil().max(1.0) as usize);
    for (z, tex) in [(t, 0i8), (0.0, 1i8)].into_iter().filter(|_| slab) {
        for j in 0..ny {
            for i in 0..nx {
                let (u0, u1) = (i as f64 / nx as f64, (i + 1) as f64 / nx as f64);
                let (v0, v1) = (j as f64 / ny as f64, (j + 1) as f64 / ny as f64);
                let corners = [(u0, v0), (u1, v0), (u1, v1), (u0, v1)];
                for idx in [[0usize, 1, 2], [0, 2, 3]] {
                    tris.push(Tri {
                        p: idx.map(|k| w3((ox + corners[k].0 * wmm, oy + corners[k].1 * hmm), z)),
                        uv: idx.map(|k| [corners[k].0 as f32, corners[k].1 as f32]),
                        color: [1.0; 3],
                        tex,
                        obj: 0,
                        shine: 0.06,
                    });
                }
            }
        }
    }
    // Silkscreen as real geometry just above / below the board faces.
    if let Some(col) = opts.silk.filter(|_| slab) {
        for d in &board.drawings {
            let z = match d.layer.as_str() {
                "F.SilkS" => t + 0.012,
                "B.SilkS" => -0.012,
                _ => continue,
            };
            if crate::texture::is_vector_silk(&d.prim) {
                let side = if d.layer.starts_with('B') { 1 } else { 0 };
                let keep = |p: P| masks.silk_allowed(p, side);
                add_silk(&mut tris, &d.prim, z, col, &keep);
            }
        }
    }
    // A highlighted net over the ordinary board.
    if let (true, Some(geo), Some(net)) = (slab, &layers.geo, layers.net) {
        crate::stack::add_net_overlay(&mut tris, board, geo, net);
    }
    // Cut edges.
    for lp in board.outline.iter().filter(|_| slab) {
        add_walls(&mut tris, lp, 0.0, t, [0.62, 0.56, 0.36], 0, 0.0);
    }
    // Hole walls, stopping just short of the faces so their rims never touch the surface.
    let plated = [0.82, 0.66, 0.34];
    let bare = [0.42, 0.38, 0.26];
    let (hz0, hz1) = (0.01, t - 0.01);
    let exploded = layers.stack.as_ref().map(|v| v.explode > 0.001).unwrap_or(false);
    for v in board.vias.iter().filter(|_| !exploded) {
        add_walls(&mut tris, &capsule_loop(v.pos, v.pos, v.drill / 2.0), hz0, hz1, plated, 0, 0.3);
    }
    for fp in board.footprints.iter().filter(|_| !exploded) {
        for pad in &fp.pads {
            if let Some((a, b, r)) = pad.hole() {
                add_walls(&mut tris, &capsule_loop(a, b, r), hz0, hz1, if pad.plated { plated } else { bare }, 0, 0.3);
            }
        }
    }

    let mut status = Vec::with_capacity(board.footprints.len());
    let mut loaded = 0;
    let board_dir = board.path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let resolved: Vec<Vec<Option<PathBuf>>> = board
        .footprints
        .iter()
        .map(|fp| fp.models.iter().map(|m| vrml::resolve(&m.path, board_dir.as_deref())).collect())
        .collect();
    if opts.models {
        cache.preload(resolved.iter().flatten().flatten().cloned().collect());
    }
    for (i, fp) in board.footprints.iter().enumerate() {
        let obj = i as u32 + 1;
        // "Do not populate": not on the board unless asked for.
        let fitted = !fp.dnp || opts.dnp;
        let kind_on = fitted && if fp.through_hole { opts.tht } else { opts.smd };
        let mut st = ModelStatus::None;
        let mut drawn = false;
        let model_start = tris.len();
        if !fp.models.is_empty() {
            st = ModelStatus::Missing;
            // One file found for two model entries (a library model that is
            // not installed, found by name as the project's own copy): draw it
            // once, with the entry that names that very file.
            let names_file = |m: &crate::pcb::Model3d, path: &std::path::Path| {
                let stem = |p: &str| p.rsplit(['/', '\\']).next().unwrap_or(p).to_ascii_lowercase();
                path.file_name().map(|n| stem(&n.to_string_lossy()) == stem(&m.path)).unwrap_or(false)
            };
            let skip: Vec<bool> = fp
                .models
                .iter()
                .zip(&resolved[i])
                .enumerate()
                .map(|(k, (m, path))| {
                    let Some(path) = path else { return false };
                    let twin = fp.models.iter().zip(&resolved[i]).enumerate().any(|(j, (mj, pj))| j != k && pj.as_ref() == Some(path) && (names_file(mj, path) && !names_file(m, path) || (names_file(mj, path) == names_file(m, path) && j < k)));
                    twin
                })
                .collect();
            for ((m, path), skip) in fp.models.iter().zip(&resolved[i]).zip(skip) {
                if skip {
                    continue;
                }
                if let Some(path) = path.clone() {
                    if let Some(mesh) = cache.get(&path) {
                        if opts.components && kind_on && opts.models {
                            add_model(&mut tris, fp, m, &mesh, obj, t);
                            drawn = true;
                        }
                        st = ModelStatus::Loaded(path);
                    }
                }
            }
            if matches!(st, ModelStatus::Loaded(_)) {
                loaded += 1;
            }
        }
        if opts.solder && fitted {
            // Solder wets metal only: the part's terminals, not its body.
            let model: Vec<[V3; 3]> = tris[model_start..].iter().filter(|tr| is_metal(tr.color)).map(|tr| tr.p).collect();
            add_solder(&mut tris, fp, obj, t, &model);
        }
        if !drawn && opts.components && kind_on {
            let before = tris.len();
            add_component_box(&mut tris, fp, obj, t);
            if tris.len() > before && st != ModelStatus::Missing && !matches!(st, ModelStatus::Loaded(_)) {
                st = ModelStatus::Box;
            }
        }
        status.push(st);
        // Exploded stack: the part rides on its side's outer layer.
        let dz = if fp.back { shifts.1 } else { shifts.0 } as f32;
        if dz != 0.0 {
            for tr in &mut tris[model_start..] {
                for p in &mut tr.p {
                    p.z += dz;
                }
            }
        }
    }

    // Frame the board plus whatever stands on it.
    let c = board.bbox.center();
    let (mut zmin, mut zmax) = (0.0f32, t as f32);
    let (bx0, bx1) = (board.bbox.min.0 as f32 - 5.0, board.bbox.max.0 as f32 + 5.0);
    let (by0, by1) = (-board.bbox.max.1 as f32 - 5.0, -board.bbox.min.1 as f32 + 5.0);
    for tri in &tris {
        for p in &tri.p {
            if p.x >= bx0 && p.x <= bx1 && p.y >= by0 && p.y <= by1 {
                zmin = zmin.min(p.z);
                zmax = zmax.max(p.z);
            }
        }
    }
    let center = v3(c.0 as f32, -c.1 as f32, (zmin + zmax) / 2.0);
    let (w, h, d) = (board.bbox.w() as f32, board.bbox.h() as f32, zmax - zmin);
    let radius = ((w * w + h * h + d * d).sqrt() / 2.0).max(5.0);
    let triangles = tris.len();
    (
        {
            let normals: Vec<V3> = tris.iter().map(crate::render::tri_normal).collect();
            let corners = crate::smooth::corner_normals(&tris, &normals);
            Scene { normals, corners, tris, textures: vec![top, bottom], center, radius, edges: Default::default(), clusters: Default::default() }
        },
        BuildInfo { status, models_loaded: loaded, triangles },
    )
}


/// Number of segments for a full circle of radius r (mm).
fn cap_segments(r: f64) -> usize {
    ((r * 120.0) as usize).clamp(24, 64)
}

fn silk_disc(out: &mut Vec<Tri>, c: P, r: f64, z: f64, col: [f32; 3], keep: &dyn Fn(P) -> bool) {
    if !keep(c) {
        return;
    }
    let n = cap_segments(r);
    let pts = crate::pcb::circle_pts(c, r, n);
    for i in 0..n {
        out.push(Tri::flat([w3(c, z), w3(pts[i], z), w3(pts[(i + 1) % n], z)], col, 0, crate::render::DECAL));
    }
}

/// A pie slice around c, from angle a0 turning by `sweep` radians.
fn silk_fan(out: &mut Vec<Tri>, c: P, r: f64, a0: f64, sweep: f64, z: f64, col: [f32; 3]) {
    let step = std::f64::consts::TAU / cap_segments(r) as f64;
    let n = ((sweep.abs() / step).ceil() as usize).max(1);
    let at = |k: usize| {
        let a = a0 + sweep * k as f64 / n as f64;
        (c.0 + r * a.cos(), c.1 + r * a.sin())
    };
    for k in 0..n {
        out.push(Tri::flat([w3(c, z), w3(at(k), z), w3(at(k + 1), z)], col, 0, crate::render::DECAL));
    }
}

/// A stroked polyline with round joints and ends.
fn silk_stroke(out: &mut Vec<Tri>, pts: &[P], w: f64, closed: bool, z: f64, col: [f32; 3], keep: &dyn Fn(P) -> bool) {
    use std::f64::consts::{FRAC_PI_2, PI};
    let r = (w / 2.0).max(0.03);
    let n = pts.len();
    if n == 0 {
        return;
    }
    let segs = if closed && n > 2 { n } else { n - 1 };
    let mut any = false;
    for i in 0..segs {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt();
        if l < 1e-9 {
            continue;
        }
        any = true;
        let (nx, ny) = (-dy / l * r, dx / l * r);
        // Short pieces, so the stroke can be cut at the board edge and pads.
        let pieces = ((l / 0.25).ceil() as usize).max(1);
        for k in 0..pieces {
            let (t0, t1) = (k as f64 / pieces as f64, (k + 1) as f64 / pieces as f64);
            let pa = (a.0 + dx * t0, a.1 + dy * t0);
            let pb = (a.0 + dx * t1, a.1 + dy * t1);
            if !keep(((pa.0 + pb.0) / 2.0, (pa.1 + pb.1) / 2.0)) {
                continue;
            }
            let q = [(pa.0 + nx, pa.1 + ny), (pb.0 + nx, pb.1 + ny), (pb.0 - nx, pb.1 - ny), (pa.0 - nx, pa.1 - ny)].map(|p| w3(p, z));
            out.push(Tri::flat([q[0], q[1], q[2]], col, 0, crate::render::DECAL));
            out.push(Tri::flat([q[0], q[2], q[3]], col, 0, crate::render::DECAL));
        }
    }
    if !any {
        silk_disc(out, pts[0], r, z, col, keep);
        return;
    }
    // Direction of the nearest real segment before / after point i.
    let dir = |from: usize, to: usize| -> Option<f64> {
        let (a, b) = (pts[from], pts[to]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        (dx * dx + dy * dy > 1e-18).then(|| dy.atan2(dx))
    };
    for i in 0..n {
        let c = pts[i];
        if !keep(c) {
            continue;
        }
        let joint = closed && n > 2 || (i > 0 && i + 1 < n);
        let din = if i > 0 || closed { dir((i + n - 1) % n, i) } else { None };
        let dout = if i + 1 < n || closed { dir(i, (i + 1) % n) } else { None };
        match (joint, din, dout) {
            (true, Some(ai), Some(ao)) => {
                // Fill the wedge between the two segments on both sides.
                let mut turn = ao - ai;
                while turn > PI {
                    turn -= 2.0 * PI;
                }
                while turn < -PI {
                    turn += 2.0 * PI;
                }
                if turn.abs() < 1e-6 {
                    continue;
                }
                silk_fan(out, c, r, ai + FRAC_PI_2, turn, z, col);
                silk_fan(out, c, r, ai - FRAC_PI_2, turn, z, col);
            }
            // End caps: a half circle facing away from the line.
            (_, None, Some(ao)) => silk_fan(out, c, r, ao + FRAC_PI_2, PI, z, col),
            (_, Some(ai), None) => silk_fan(out, c, r, ai - FRAC_PI_2, PI, z, col),
            _ => silk_disc(out, c, r, z, col, keep),
        }
    }
}

fn add_silk(out: &mut Vec<Tri>, prim: &crate::pcb::Prim, z: f64, col: [f32; 3], keep: &dyn Fn(P) -> bool) {
    use crate::pcb::Prim;
    match prim {
        Prim::Line { a, b, w } => silk_stroke(out, &[*a, *b], *w, false, z, col, keep),
        Prim::Path { pts, w } => silk_stroke(out, pts, *w, false, z, col, keep),
        Prim::Circle { c, r, w, filled } => {
            if *filled {
                silk_disc(out, *c, r + w / 2.0, z, col, keep);
            } else {
                let n = ((r * 24.0) as usize).clamp(16, 96);
                silk_stroke(out, &crate::pcb::circle_pts(*c, *r, n), *w, true, z, col, keep);
            }
        }
        Prim::Poly { pts, w, filled } => {
            if *filled {
                let outer: Vec<[f64; 2]> = pts.iter().map(|p| [p.0, p.1]).collect();
                for t in crate::step::triangulate(outer, Vec::new()) {
                    if !keep(((t[0][0] + t[1][0] + t[2][0]) / 3.0, (t[0][1] + t[1][1] + t[2][1]) / 3.0)) {
                        continue;
                    }
                    out.push(Tri::flat(t.map(|p| w3((p[0], p[1]), z)), col, 0, crate::render::DECAL));
                }
            }
            if *w > 0.0 {
                silk_stroke(out, pts, *w, true, z, col, keep);
            }
        }
    }
}
