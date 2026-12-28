//! Finds the lines a technical drawing shows: open borders, sharp creases
//! and (decided per view) the outline of curved surfaces.

use crate::render::{Tri, V3, DECAL};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub a: V3,
    pub b: V3,
    pub n1: V3,
    pub n2: V3,
    /// true: always drawn (border or crease); false: drawn only where the
    /// surface turns away from the viewer (silhouette).
    pub hard: bool,
    /// 0 = board, n = footprint n-1 (for hiding or fading a component).
    pub obj: u32,
}

/// Faces meeting at more than this angle form a visible crease.
const CREASE_COS: f32 = 0.82; // about 35 degrees
/// Faces this close to parallel are one flat surface: no line at all.
const FLAT_COS: f32 = 0.9995;

pub fn extract(tris: &[Tri], normals: &[V3]) -> Vec<Edge> {
    // Each object (board, every component) is handled on its own, in parallel.
    let mut groups: HashMap<u32, Vec<u32>> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
        if t.tex >= 0 || t.shine == DECAL {
            continue;
        }
        groups.entry(t.obj).or_default().push(i as u32);
    }
    let mut groups: Vec<Vec<u32>> = groups.into_values().collect();
    groups.sort_by_key(|g| std::cmp::Reverse(g.len()));
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let parts: Vec<Vec<Edge>> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads)
            .map(|_| {
                let (groups, next) = (&groups, &next);
                s.spawn(move || {
                    let mut out = Vec::new();
                    loop {
                        let g = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if g >= groups.len() {
                            break;
                        }
                        group_edges(tris, normals, &groups[g], &mut out);
                    }
                    out
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    });
    parts.into_iter().flatten().collect()
}

fn group_edges(tris: &[Tri], normals: &[V3], idx: &[u32], out: &mut Vec<Edge>) {
    let q = |p: V3| -> [i32; 3] { [(p.x * 2000.0).round() as i32, (p.y * 2000.0).round() as i32, (p.z * 2000.0).round() as i32] };
    let mut verts: HashMap<[i32; 3], u32> = HashMap::with_capacity(idx.len());
    let mut pos: Vec<V3> = Vec::with_capacity(idx.len());
    // Edge (low vertex, high vertex) -> (first triangle, second triangle, count).
    let mut edges: HashMap<u64, (u32, u32, u8)> = HashMap::with_capacity(idx.len() * 2);
    for &ti in idx {
        let t = &tris[ti as usize];
        let ids = t.p.map(|p| {
            let n = pos.len() as u32;
            *verts.entry(q(p)).or_insert_with(|| {
                pos.push(p);
                n
            })
        });
        if ids[0] == ids[1] || ids[1] == ids[2] || ids[0] == ids[2] {
            continue;
        }
        for k in 0..3 {
            let (a, b) = (ids[k], ids[(k + 1) % 3]);
            let key = ((a.min(b) as u64) << 32) | a.max(b) as u64;
            let e = edges.entry(key).or_insert((ti, u32::MAX, 0));
            if e.2 == 1 {
                e.1 = ti;
            }
            e.2 = e.2.saturating_add(1);
        }
    }
    let obj = idx.first().map(|&i| tris[i as usize].obj).unwrap_or(0);
    for (key, (t1, t2, count)) in edges {
        let (a, b) = (pos[(key >> 32) as usize], pos[(key & 0xffff_ffff) as usize]);
        let n1 = normals.get(t1 as usize).copied().unwrap_or_default();
        if count != 2 || t2 == u32::MAX {
            out.push(Edge { a, b, n1, n2: n1, hard: true, obj });
            continue;
        }
        let n2 = normals.get(t2 as usize).copied().unwrap_or_default();
        // Models do not always wind their faces the same way, so a flipped
        // neighbour on the same plane must still count as flat.
        let c = n1.dot(n2).abs();
        if c > FLAT_COS {
            continue;
        }
        out.push(Edge { a, b, n1, n2, hard: c < CREASE_COS, obj });
    }
}
