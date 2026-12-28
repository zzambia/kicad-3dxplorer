//! Groups of nearby triangles of one object, each with a bounding box, so the
//! renderer can skip a whole group that is off screen or covers no pixel
//! before touching its triangles; and simplified copies of the heavy groups
//! of component models, used for quick pictures when a group is so far away
//! that the simplification is smaller than half a pixel.

use crate::render::{tri_normal, Tri, V3, DECAL};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

/// At most this many triangles per group.
const MAX_TRIS: usize = 512;
/// Groups with fewer triangles get no simplified copy.
const LOD_MIN_TRIS: usize = 96;

pub struct Cluster {
    pub obj: u32,
    /// Range in `Clusters::order` (indices into the scene's triangles).
    pub start: u32,
    pub end: u32,
    pub min: V3,
    pub max: V3,
    /// Simplified copies, finest first: range in `lod_tris` and the grid cell
    /// size (scene units) the vertices were merged on.
    pub lods: Vec<(u32, u32, f32)>,
}

#[derive(Default)]
pub struct Clusters {
    pub list: Vec<Cluster>,
    /// Scene triangle indices, grouped: each cluster is a range of this.
    pub order: Vec<u32>,
    pub lod_tris: Vec<Tri>,
    pub lod_normals: Vec<V3>,
    /// Corner normals of the simplified triangles (from the triangles they
    /// came from), so simplified copies shade like the full ones.
    pub lod_corners: Vec<[V3; 3]>,
}

fn bounds(tris: &[Tri], idx: &[u32]) -> (V3, V3) {
    let mut lo = V3 { x: f32::MAX, y: f32::MAX, z: f32::MAX };
    let mut hi = V3 { x: f32::MIN, y: f32::MIN, z: f32::MIN };
    for &i in idx {
        for p in &tris[i as usize].p {
            lo = V3 { x: lo.x.min(p.x), y: lo.y.min(p.y), z: lo.z.min(p.z) };
            hi = V3 { x: hi.x.max(p.x), y: hi.y.max(p.y), z: hi.z.max(p.z) };
        }
    }
    (lo, hi)
}

fn centroid(t: &Tri) -> V3 {
    (t.p[0] + t.p[1] + t.p[2]) * (1.0 / 3.0)
}

/// Split a run of triangles into compact groups: halve along the longest
/// side of the centroids' box until each group is small enough.
fn split(tris: &[Tri], idx: &mut [u32], out: &mut Vec<(usize, usize)>, base: usize) {
    if idx.len() <= MAX_TRIS {
        out.push((base, base + idx.len()));
        return;
    }
    let mut lo = V3 { x: f32::MAX, y: f32::MAX, z: f32::MAX };
    let mut hi = V3 { x: f32::MIN, y: f32::MIN, z: f32::MIN };
    for &i in idx.iter() {
        let c = centroid(&tris[i as usize]);
        lo = V3 { x: lo.x.min(c.x), y: lo.y.min(c.y), z: lo.z.min(c.z) };
        hi = V3 { x: hi.x.max(c.x), y: hi.y.max(c.y), z: hi.z.max(c.z) };
    }
    let d = hi - lo;
    let axis = if d.x >= d.y && d.x >= d.z { 0 } else if d.y >= d.z { 1 } else { 2 };
    let key = |i: &u32| {
        let c = centroid(&tris[*i as usize]);
        [c.x, c.y, c.z][axis]
    };
    let mid = idx.len() / 2;
    idx.select_nth_unstable_by(mid, |a, b| key(a).total_cmp(&key(b)));
    let (a, b) = idx.split_at_mut(mid);
    split(tris, a, out, base);
    split(tris, b, out, base + mid);
}

/// One simplified copy of a group: vertices merged on a grid of `cell`,
/// triangles that collapse are dropped.
fn simplify(tris: &[Tri], corners: &[[V3; 3]], idx: &[u32], lo: V3, cell: f32) -> Vec<(Tri, [V3; 3])> {
    let key = |p: V3| (((p.x - lo.x) / cell).floor() as i32, ((p.y - lo.y) / cell).floor() as i32, ((p.z - lo.z) / cell).floor() as i32);
    let mut sums: HashMap<(i32, i32, i32), (V3, f32)> = HashMap::new();
    for &i in idx {
        for &p in &tris[i as usize].p {
            let e = sums.entry(key(p)).or_insert((V3::default(), 0.0));
            e.0 = e.0 + p;
            e.1 += 1.0;
        }
    }
    let mut seen: HashSet<[(i32, i32, i32); 3]> = HashSet::new();
    let mut out = Vec::new();
    for &i in idx {
        let t = &tris[i as usize];
        let k = t.p.map(key);
        if k[0] == k[1] || k[1] == k[2] || k[0] == k[2] {
            continue;
        }
        let mut s = k;
        s.sort();
        if !seen.insert(s) {
            continue;
        }
        let p = k.map(|k| {
            let (sum, n) = sums[&k];
            sum * (1.0 / n)
        });
        if (p[1] - p[0]).cross(p[2] - p[0]).len() < 1e-12 {
            continue;
        }
        let simple = Tri { p, ..t.clone() };
        let mut n = corners.get(i as usize).copied().unwrap_or_else(|| [tri_normal(t); 3]);
        // Keep the corner normals on the same side as the moved face.
        if tri_normal(&simple).dot(n[0] + n[1] + n[2]) < 0.0 {
            n = n.map(|v| -v);
        }
        out.push((simple, n));
    }
    out
}

pub fn build(tris: &[Tri], corners: &[[V3; 3]]) -> Clusters {
    // Runs of consecutive triangles of the same object and kind.
    let kind = |t: &Tri| (t.obj, t.tex, t.shine == DECAL);
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut s = 0;
    for i in 1..=tris.len() {
        if i == tris.len() || kind(&tris[i]) != kind(&tris[s]) {
            if i > s {
                runs.push((s, i));
            }
            s = i;
        }
    }
    // Split each run into compact groups, in parallel.
    let parts: Vec<(Vec<u32>, Vec<(usize, usize)>)> = runs
        .par_iter()
        .map(|&(a, b)| {
            let mut idx: Vec<u32> = (a as u32..b as u32).collect();
            let mut groups = Vec::new();
            split(tris, &mut idx, &mut groups, 0);
            (idx, groups)
        })
        .collect();
    let mut order: Vec<u32> = Vec::with_capacity(tris.len());
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for (idx, groups) in parts {
        let base = order.len();
        order.extend_from_slice(&idx);
        ranges.extend(groups.into_iter().map(|(a, b)| (base + a, base + b)));
    }
    // Bounds and simplified copies, in parallel.
    let built: Vec<(V3, V3, Vec<(Vec<(Tri, [V3; 3])>, f32)>)> = ranges
        .par_iter()
        .map(|&(a, b)| {
            let idx = &order[a..b];
            let (lo, hi) = bounds(tris, idx);
            let first = &tris[idx[0] as usize];
            let mut lods = Vec::new();
            // Only plain component surfaces: board faces keep their texture
            // mapping and printing stays exact.
            if idx.len() >= LOD_MIN_TRIS && first.obj > 0 && first.tex < 0 && first.shine != DECAL {
                let diag = (hi - lo).len();
                let mut last = idx.len();
                for div in [96.0f32, 40.0, 16.0] {
                    let cell = diag / div;
                    if cell <= 1e-6 {
                        continue;
                    }
                    let simple = simplify(tris, corners, idx, lo, cell);
                    // Only worth keeping when it really is lighter.
                    if simple.is_empty() || simple.len() * 10 > last * 7 {
                        continue;
                    }
                    last = simple.len();
                    lods.push((simple, cell));
                }
            }
            (lo, hi, lods)
        })
        .collect();
    let mut out = Clusters { order: Vec::new(), ..Default::default() };
    for (&(a, b), (lo, hi, lods)) in ranges.iter().zip(built) {
        let obj = tris[order[a] as usize].obj;
        let mut levels = Vec::new();
        for (simple, cell) in lods {
            let s = out.lod_tris.len() as u32;
            out.lod_normals.extend(simple.iter().map(|(t, _)| tri_normal(t)));
            out.lod_corners.extend(simple.iter().map(|(_, n)| *n));
            out.lod_tris.extend(simple.into_iter().map(|(t, _)| t));
            levels.push((s, out.lod_tris.len() as u32, cell));
        }
        out.list.push(Cluster { obj, start: a as u32, end: b as u32, min: lo, max: hi, lods: levels });
    }
    out.order = order;
    out
}
