//! Smooth shading: a normal for each triangle corner, averaged over the
//! neighbouring triangles of the same object that meet it at a shallow angle.
//! Curved surfaces (capacitor cans, rounded edges, holes) then shade evenly
//! instead of showing every facet, while real edges (box corners, the board
//! edge) stay sharp, like VRML's `creaseAngle`.

use crate::render::{tri_normal, Tri, V3, DECAL};
use rayon::prelude::*;
use std::collections::HashMap;

/// Faces meeting at less than this angle are shaded as one smooth surface.
const CREASE_DEG: f32 = 32.0;
/// Corners closer than this (scene units, millimetres) are the same vertex.
const WELD: f32 = 1e-3;

/// Corner normals for `tris`, given each triangle's face normal. The result
/// points to the same side as the face normal.
pub fn corner_normals(tris: &[Tri], normals: &[V3]) -> Vec<[V3; 3]> {
    let face = |i: usize| normals.get(i).copied().unwrap_or_else(|| tri_normal(&tris[i]));
    // Triangles of each object and kind, smoothed separately (in parallel).
    let mut groups: HashMap<(u32, i8, bool), Vec<u32>> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
        groups.entry((t.obj, t.tex, t.shine == DECAL)).or_default().push(i as u32);
    }
    let groups: Vec<Vec<u32>> = groups.into_values().collect();
    let results: Vec<Vec<(u32, [V3; 3])>> = groups
        .par_iter()
        .map(|idx| {
            let key = |p: V3| ((p.x / WELD).round() as i64, (p.y / WELD).round() as i64, (p.z / WELD).round() as i64);
            // Each welded vertex: the corners that meet there (triangle, corner).
            let mut at: HashMap<(i64, i64, i64), Vec<(u32, u8)>> = HashMap::new();
            for &ti in idx {
                for (c, &p) in tris[ti as usize].p.iter().enumerate() {
                    at.entry(key(p)).or_default().push((ti, c as u8));
                }
            }
            let cos_crease = CREASE_DEG.to_radians().cos();
            let mut out = Vec::with_capacity(idx.len());
            for &ti in idx {
                let t = &tris[ti as usize];
                let n0 = face(ti as usize);
                let mut ns = [n0; 3];
                for (c, &p) in t.p.iter().enumerate() {
                    let Some(list) = at.get(&key(p)) else { continue };
                    if list.len() < 2 {
                        continue;
                    }
                    let mut sum = V3::default();
                    for &(tj, cj) in list {
                        let nj = face(tj as usize);
                        let d = n0.dot(nj);
                        // Either winding counts: models are not always consistent.
                        if d.abs() < cos_crease {
                            continue;
                        }
                        // Weighted by the angle of that triangle at this corner,
                        // so long thin slivers count no more than they should.
                        let q = &tris[tj as usize].p;
                        let (a, b) = (q[(cj as usize + 1) % 3] - q[cj as usize], q[(cj as usize + 2) % 3] - q[cj as usize]);
                        let (la, lb) = (a.len(), b.len());
                        if la <= 1e-12 || lb <= 1e-12 {
                            continue;
                        }
                        let w = (a.dot(b) / (la * lb)).clamp(-1.0, 1.0).acos();
                        sum = sum + nj * if d < 0.0 { -w } else { w };
                    }
                    if sum.len() > 1e-9 {
                        ns[c] = sum.norm();
                    }
                }
                out.push((ti, ns));
            }
            out
        })
        .collect();
    let mut all = vec![[V3::default(); 3]; tris.len()];
    for part in results {
        for (i, ns) in part {
            all[i as usize] = ns;
        }
    }
    all
}
