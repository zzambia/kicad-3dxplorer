//! The board's layer stack and its nets, in 3D.
//!
//! `build` turns every layer of the stackup into flat 2D triangles once per
//! board: copper layers from their tracks, pads, vias and zone fills (each
//! triangle with its net), dielectrics and solder mask from the board
//! outline, silkscreen from its drawings, paste from the pads. `add_stack`
//! then lays the layers out in 3D at their depth in the board, pulled apart
//! by the "explode" factor, each with its own colour and object id (so each
//! can be hidden or made see-through like a component). `add_net_overlay`
//! draws one net over the ordinary board view.

use crate::pcb::{Board, LayerKind, Prim, P};
use crate::render::{v3, Tri, DECAL};
use std::f64::consts::TAU;

/// The flat shapes of one layer.
pub struct LayerGeo {
    pub tris: Vec<[P; 3]>,
    /// Net of each triangle (copper layers only; 0 = no net).
    pub nets: Vec<u32>,
}

/// The flat shapes of every layer of the stackup, in stackup order.
pub struct StackGeo {
    pub layers: Vec<LayerGeo>,
    /// Board outline loops (the largest first), for the dielectrics' edges.
    pub outline: Vec<Vec<P>>,
}

/// How a layer is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerLook {
    pub visible: bool,
    pub color: [f32; 3],
    pub opacity: f32,
}

/// The layer stack view: how far apart the layers are drawn (0..1), each
/// layer's look, the highlighted net, and the object id of the first layer.
#[derive(Clone, Debug, PartialEq)]
pub struct StackView {
    pub explode: f32,
    pub looks: Vec<LayerLook>,
    pub net: Option<u32>,
    pub obj_base: u32,
}

/// Colour a highlighted net is drawn in.
pub const NET_COLOR: [f32; 3] = [1.0, 0.86, 0.12];

fn area(l: &[P]) -> f64 {
    let n = l.len();
    (0..n).map(|i| l[i].0 * l[(i + 1) % n].1 - l[(i + 1) % n].0 * l[i].1).sum::<f64>() / 2.0
}

/// Fill a polygon (with holes) with triangles. Copper pours can have tens of
/// thousands of corners, so this uses the earcut algorithm.
fn fill(out: &mut Vec<[P; 3]>, outer: &[P], holes: &[Vec<P>]) {
    let mut data: Vec<[f64; 2]> = outer.iter().map(|p| [p.0, p.1]).collect();
    let mut starts: Vec<u32> = Vec::with_capacity(holes.len());
    for h in holes.iter().filter(|h| h.len() >= 3) {
        starts.push(data.len() as u32);
        data.extend(h.iter().map(|p| [p.0, p.1]));
    }
    if data.len() < 3 {
        return;
    }
    let mut idx: Vec<u32> = Vec::new();
    earcut::Earcut::new().earcut(data.iter().copied(), &starts, &mut idx);
    let at = |i: u32| (data[i as usize][0], data[i as usize][1]);
    for t in idx.chunks_exact(3) {
        out.push([at(t[0]), at(t[1]), at(t[2])]);
    }
}

fn disc(out: &mut Vec<[P; 3]>, c: P, r: f64) {
    let n = ((r * 60.0) as usize).clamp(10, 32);
    let pt = |k: usize| {
        let a = TAU * k as f64 / n as f64;
        (c.0 + r * a.cos(), c.1 + r * a.sin())
    };
    for k in 0..n {
        out.push([c, pt(k), pt(k + 1)]);
    }
}

/// A polyline `w` wide with round ends and joints.
fn stroke(out: &mut Vec<[P; 3]>, pts: &[P], w: f64, closed: bool) {
    let r = (w / 2.0).max(0.02);
    let n = pts.len();
    if n == 0 {
        return;
    }
    let segs = if closed && n > 2 { n } else { n.saturating_sub(1) };
    for i in 0..segs {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt();
        if l < 1e-9 {
            continue;
        }
        let (nx, ny) = (-dy / l * r, dx / l * r);
        let q = [(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)];
        out.push([q[0], q[1], q[2]]);
        out.push([q[0], q[2], q[3]]);
    }
    for p in pts {
        disc(out, *p, r);
    }
}

fn prim(out: &mut Vec<[P; 3]>, p: &Prim) {
    match p {
        Prim::Line { a, b, w } => stroke(out, &[*a, *b], *w, false),
        Prim::Path { pts, w } => stroke(out, pts, *w, false),
        Prim::Circle { c, r, w, filled } => {
            if *filled {
                disc(out, *c, r + w / 2.0);
            } else {
                stroke(out, &crate::pcb::circle_pts(*c, *r, ((r * 24.0) as usize).clamp(16, 96)), *w, true);
            }
        }
        Prim::Poly { pts, w, filled } => {
            if *filled {
                fill(out, pts, &[]);
            }
            if *w > 0.0 {
                stroke(out, pts, *w, true);
            }
        }
    }
}

/// Flat shapes of every layer of the board's stackup.
pub fn build(board: &Board) -> StackGeo {
    // The outline: the largest loop outside, the others (cut-outs) as holes.
    let mut loops = board.outline.clone();
    loops.sort_by(|a, b| area(b).abs().partial_cmp(&area(a).abs()).unwrap_or(std::cmp::Ordering::Equal));
    let mut slab = Vec::new();
    if let Some((outer, holes)) = loops.split_first() {
        fill(&mut slab, outer, holes);
    }
    use rayon::prelude::*;
    let layers = board
        .stackup
        .par_iter()
        .map(|l| {
            let mut tris = Vec::new();
            let mut nets = Vec::new();
            let add = |tris: &mut Vec<[P; 3]>, nets: &mut Vec<u32>, from: usize, net: u32| {
                nets.extend(std::iter::repeat(net).take(tris.len() - from));
            };
            match l.kind {
                LayerKind::Copper => {
                    let idx = board.copper_index(&l.name);
                    let inner = idx.map(|i| i > 0 && i + 1 < board.copper_names.len()).unwrap_or(false);
                    for z in board.zones.iter().zip(&board.zone_nets).filter(|((zl, _), _)| *zl == l.name) {
                        let ((_, pts), net) = z;
                        let from = tris.len();
                        fill(&mut tris, pts, &[]);
                        add(&mut tris, &mut nets, from, *net);
                    }
                    for t in board.tracks.iter().filter(|t| t.layer == l.name) {
                        let from = tris.len();
                        stroke(&mut tris, &t.pts, t.width, false);
                        add(&mut tris, &mut nets, from, t.net);
                    }
                    for fp in &board.footprints {
                        for pad in &fp.pads {
                            // Plated holes reach the inner layers too.
                            let here = pad.on(&l.name) || (inner && pad.plated && pad.drill.is_some());
                            if !here {
                                continue;
                            }
                            let from = tris.len();
                            for o in pad.outlines() {
                                fill(&mut tris, &o, &[]);
                            }
                            add(&mut tris, &mut nets, from, pad.net);
                        }
                    }
                    if let Some(i) = idx {
                        for v in &board.vias {
                            let (a, b) = (board.copper_index(&v.layers.0), board.copper_index(&v.layers.1));
                            let (lo, hi) = match (a, b) {
                                (Some(a), Some(b)) => (a.min(b), a.max(b)),
                                _ => (0, board.copper_names.len().saturating_sub(1)),
                            };
                            if i >= lo && i <= hi {
                                let from = tris.len();
                                disc(&mut tris, v.pos, v.size / 2.0);
                                add(&mut tris, &mut nets, from, v.net);
                            }
                        }
                    }
                }
                LayerKind::Dielectric | LayerKind::Mask => tris = slab.clone(),
                LayerKind::Silk => {
                    for d in board.drawings.iter().filter(|d| d.layer == l.name) {
                        prim(&mut tris, &d.prim);
                    }
                }
                LayerKind::Paste => {
                    for fp in &board.footprints {
                        for pad in fp.pads.iter().filter(|p| p.on(&l.name)) {
                            for o in pad.outlines() {
                                fill(&mut tris, &o, &[]);
                            }
                        }
                    }
                }
            }
            LayerGeo { tris, nets }
        })
        .collect();
    StackGeo { layers, outline: loops }
}

/// Default look of each layer: copper, the stackup's own colours, the board's
/// solder mask colour, white silkscreen; the insulating layers and the mask
/// see-through, so the copper shows.
pub fn default_looks(board: &Board, mask: [f32; 3]) -> Vec<LayerLook> {
    board
        .stackup
        .iter()
        .map(|l| {
            let named = |c: &str| -> Option<[f32; 3]> {
                match c.to_ascii_lowercase().as_str() {
                    "green" => Some([0.10, 0.45, 0.20]),
                    "red" => Some([0.62, 0.10, 0.10]),
                    "blue" => Some([0.10, 0.22, 0.60]),
                    "black" => Some([0.08, 0.08, 0.09]),
                    "white" => Some([0.94, 0.94, 0.94]),
                    "purple" => Some([0.40, 0.16, 0.50]),
                    "yellow" => Some([0.85, 0.75, 0.15]),
                    _ => None,
                }
            };
            let (color, opacity) = match l.kind {
                LayerKind::Copper => ([0.83, 0.56, 0.30], 1.0),
                LayerKind::Dielectric => ([0.78, 0.72, 0.48], 0.45),
                LayerKind::Mask => (named(&l.color).unwrap_or(mask), 0.55),
                LayerKind::Silk => (named(&l.color).unwrap_or([0.95, 0.95, 0.95]), 1.0),
                LayerKind::Paste => ([0.72, 0.72, 0.75], 1.0),
            };
            LayerLook { visible: l.kind != LayerKind::Paste, color, opacity }
        })
        .collect()
}

/// Height of each layer in the board (the top of its material), in mm, with
/// the stack's copper and dielectrics scaled to the board thickness, and the
/// mask, paste and silkscreen just outside the outer copper.
pub fn depths(board: &Board) -> Vec<(f64, f64)> {
    let t = board.thickness;
    let core: f64 = board.stackup.iter().filter(|l| matches!(l.kind, LayerKind::Copper | LayerKind::Dielectric)).map(|l| l.thickness).sum();
    let k = if core > 1e-6 { t / core } else { 1.0 };
    let first_cu = board.stackup.iter().position(|l| l.kind == LayerKind::Copper).unwrap_or(0);
    let mut z = t;
    board
        .stackup
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let top_side = i < first_cu;
            let outside = |d: f64| if top_side { t + d } else { -d };
            match l.kind {
                LayerKind::Mask => (outside(0.01), 0.0),
                LayerKind::Paste => (outside(0.016), 0.0),
                LayerKind::Silk => (outside(0.022), 0.0),
                _ => {
                    let top = z;
                    z -= l.thickness * k;
                    (top, l.thickness * k)
                }
            }
        })
        .collect()
}

/// Vertical shift of layer `i` of `n` when exploded: the stack is pulled
/// apart about its middle, `gap` mm between neighbours at explode 1.
pub fn shift(i: usize, n: usize, explode: f32, gap: f64) -> f64 {
    let mid = (n.max(1) - 1) as f64 / 2.0;
    (mid - i as f64) * gap * explode as f64
}

/// Room between exploded layers, in mm, for a board of this size.
pub fn gap(board: &Board) -> f64 {
    (board.bbox.w().max(board.bbox.h()) * 0.035).clamp(1.2, 6.0)
}

fn tri3(t: &[P; 3], z: f64, color: [f32; 3], obj: u32, shine: f32) -> Tri {
    Tri::flat(t.map(|p| v3(p.0 as f32, -p.1 as f32, z as f32)), color, obj, shine)
}

/// The layer stack in 3D. Returns how far the top and bottom of the board
/// moved (for the components that stand on them).
pub fn add_stack(out: &mut Vec<Tri>, board: &Board, geo: &StackGeo, view: &StackView) -> (f64, f64) {
    let n = board.stackup.len();
    let gap = gap(board);
    let depth = depths(board);
    for (i, (l, g)) in board.stackup.iter().zip(&geo.layers).enumerate() {
        let Some(look) = view.looks.get(i) else { continue };
        let (top, thick) = depth[i];
        let z = top + shift(i, n, view.explode, gap);
        let obj = view.obj_base + i as u32;
        match l.kind {
            LayerKind::Copper => {
                let dim = |c: [f32; 3]| c.map(|v| v * 0.45);
                for (t, net) in g.tris.iter().zip(&g.nets) {
                    let color = match view.net {
                        Some(h) if h == *net && h != 0 => NET_COLOR,
                        Some(_) => dim(look.color),
                        None => look.color,
                    };
                    out.push(tri3(t, z, color, obj, 0.6));
                }
            }
            LayerKind::Dielectric => {
                let zb = z - thick.max(0.02);
                for t in &g.tris {
                    out.push(tri3(t, z, look.color, obj, 0.15));
                    out.push(tri3(t, zb, look.color, obj, 0.15));
                }
                for lp in &geo.outline {
                    let m = lp.len();
                    for k in 0..m {
                        let (a, b) = (lp[k], lp[(k + 1) % m]);
                        let q = [v3(a.0 as f32, -a.1 as f32, z as f32), v3(b.0 as f32, -b.1 as f32, z as f32), v3(b.0 as f32, -b.1 as f32, zb as f32), v3(a.0 as f32, -a.1 as f32, zb as f32)];
                        out.push(Tri::flat([q[0], q[1], q[2]], look.color, obj, 0.15));
                        out.push(Tri::flat([q[0], q[2], q[3]], look.color, obj, 0.15));
                    }
                }
            }
            LayerKind::Silk => {
                for t in &g.tris {
                    out.push(tri3(t, z, look.color, obj, DECAL));
                }
            }
            LayerKind::Mask | LayerKind::Paste => {
                for t in &g.tris {
                    out.push(tri3(t, z, look.color, obj, if l.kind == LayerKind::Mask { 0.3 } else { 0.5 }));
                }
            }
        }
    }
    let first = 0;
    let last = n.saturating_sub(1);
    (shift(first, n, view.explode, gap), shift(last, n, view.explode, gap))
}

/// One net drawn over the ordinary board view: its copper on every layer, in
/// the highlight colour, just outside the outer copper (the inner layers at
/// their depth, seen where the board is see-through or cut).
pub fn add_net_overlay(out: &mut Vec<Tri>, board: &Board, geo: &StackGeo, net: u32) {
    let depth = depths(board);
    let t = board.thickness;
    let ncu = board.copper_names.len();
    for (i, (l, g)) in board.stackup.iter().zip(&geo.layers).enumerate() {
        if l.kind != LayerKind::Copper {
            continue;
        }
        let z = match board.copper_index(&l.name) {
            Some(0) => t + 0.03,
            Some(k) if k + 1 == ncu => -0.03,
            _ => depth[i].0,
        };
        for (tr, n) in g.tris.iter().zip(&g.nets) {
            if *n == net {
                out.push(tri3(tr, z, NET_COLOR, 0, 0.6));
            }
        }
    }
}

fn inside(t: &[P; 3], p: P) -> bool {
    let s = |a: P, b: P| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    let (d1, d2, d3) = (s(t[0], t[1]), s(t[1], t[2]), s(t[2], t[0]));
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

/// The net of the copper at point `p` (board mm, KiCad y down) on stack
/// layer `layer`; the last drawn shape wins (pads and vias over zones).
pub fn net_at(geo: &StackGeo, layer: usize, p: P) -> Option<u32> {
    let g = geo.layers.get(layer)?;
    g.tris.iter().zip(&g.nets).rev().find(|(t, n)| **n != 0 && inside(t, p)).map(|(_, n)| *n)
}

/// Facts about a net: pads, vias, track length (mm) and the copper layers it uses.
pub struct NetInfo {
    pub pads: usize,
    pub vias: usize,
    pub length: f64,
    pub layers: Vec<String>,
}

pub fn net_info(board: &Board, net: u32) -> NetInfo {
    let pads = board.footprints.iter().flat_map(|f| &f.pads).filter(|p| p.net == net).count();
    let vias = board.vias.iter().filter(|v| v.net == net).count();
    let mut length = 0.0;
    let mut layers: Vec<String> = Vec::new();
    for t in board.tracks.iter().filter(|t| t.net == net) {
        length += t.pts.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).sum::<f64>();
        if !layers.contains(&t.layer) {
            layers.push(t.layer.clone());
        }
    }
    for (l, _) in board.zones.iter().zip(&board.zone_nets).filter(|(_, n)| **n == net) {
        if !layers.contains(&l.0) {
            layers.push(l.0.clone());
        }
    }
    layers.sort_by_key(|l| board.copper_index(l).unwrap_or(usize::MAX));
    NetInfo { pads, vias, length, layers }
}
