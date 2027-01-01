//! A compact STEP (ISO 10303-21, AP203/AP214) reader for KiCad component
//! models: it reads the B-rep faces (planes, cylinders, cones, spheres, tori,
//! surfaces of revolution and of linear extrusion, B-spline patches), their edge loops (lines, circles, ellipses, B-splines)
//! and per-face colours, and turns them into coloured triangles in millimetres.

use crate::render::{v3, V3};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::path::Path;

#[derive(Clone, Debug)]
enum Arg {
    Ref(usize),
    Num(f64),
    Str,
    Enum(String),
    List(Vec<Arg>),
    Typed(#[allow(dead_code)] String, Vec<Arg>),
    Null,
}

impl Arg {
    fn r(&self) -> Option<usize> {
        match self {
            Arg::Ref(i) => Some(*i),
            _ => None,
        }
    }
    fn f(&self) -> Option<f64> {
        match self {
            Arg::Num(v) => Some(*v),
            Arg::Typed(_, a) => a.first().and_then(|x| x.f()),
            _ => None,
        }
    }
    fn list(&self) -> &[Arg] {
        match self {
            Arg::List(v) => v,
            _ => &[],
        }
    }
    fn is_true(&self) -> bool {
        matches!(self, Arg::Enum(e) if e == "T")
    }
}

struct Ent {
    name: String,
    args: Vec<Arg>,
    /// Sub-entities of a complex instance `( A(..) B(..) )`.
    parts: Vec<(String, Vec<Arg>)>,
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() {
            let c = self.b[self.i];
            if c.is_ascii_whitespace() {
                self.i += 1;
            } else if c == b'/' && self.b.get(self.i + 1) == Some(&b'*') {
                self.i += 2;
                while self.i + 1 < self.b.len() && !(self.b[self.i] == b'*' && self.b[self.i + 1] == b'/') {
                    self.i += 1;
                }
                self.i += 2;
            } else {
                break;
            }
        }
    }
    fn ident(&mut self) -> String {
        let s = self.i;
        while self.i < self.b.len() && (self.b[self.i].is_ascii_alphanumeric() || self.b[self.i] == b'_' || self.b[self.i] == b'-') {
            self.i += 1;
        }
        String::from_utf8_lossy(&self.b[s..self.i]).to_ascii_uppercase()
    }
    fn args(&mut self) -> Vec<Arg> {
        // Expects to be at '('.
        let mut out = Vec::new();
        self.ws();
        if self.b.get(self.i) != Some(&b'(') {
            return out;
        }
        self.i += 1;
        loop {
            self.ws();
            match self.b.get(self.i) {
                None => break,
                Some(b')') => {
                    self.i += 1;
                    break;
                }
                Some(b',') => {
                    self.i += 1;
                }
                Some(_) => out.push(self.arg()),
            }
        }
        out
    }
    fn arg(&mut self) -> Arg {
        self.ws();
        let Some(&c) = self.b.get(self.i) else { return Arg::Null };
        match c {
            b'#' => {
                self.i += 1;
                let s = self.i;
                while self.i < self.b.len() && self.b[self.i].is_ascii_digit() {
                    self.i += 1;
                }
                Arg::Ref(std::str::from_utf8(&self.b[s..self.i]).ok().and_then(|t| t.parse().ok()).unwrap_or(0))
            }
            b'\'' => {
                self.i += 1;
                while self.i < self.b.len() {
                    if self.b[self.i] == b'\'' {
                        if self.b.get(self.i + 1) == Some(&b'\'') {
                            self.i += 2;
                            continue;
                        }
                        self.i += 1;
                        break;
                    }
                    self.i += 1;
                }
                Arg::Str
            }
            b'.' => {
                self.i += 1;
                let s = self.i;
                while self.i < self.b.len() && self.b[self.i] != b'.' {
                    self.i += 1;
                }
                let e = String::from_utf8_lossy(&self.b[s..self.i]).to_string();
                self.i += 1;
                Arg::Enum(e)
            }
            b'(' => Arg::List(self.args()),
            b'$' | b'*' => {
                self.i += 1;
                Arg::Null
            }
            b'"' => {
                self.i += 1;
                while self.i < self.b.len() && self.b[self.i] != b'"' {
                    self.i += 1;
                }
                self.i += 1;
                Arg::Str
            }
            c if c == b'-' || c == b'+' || c.is_ascii_digit() => {
                let s = self.i;
                self.i += 1;
                while self.i < self.b.len() && matches!(self.b[self.i], b'0'..=b'9' | b'.' | b'E' | b'e' | b'-' | b'+') {
                    self.i += 1;
                }
                Arg::Num(std::str::from_utf8(&self.b[s..self.i]).ok().and_then(|t| t.parse().ok()).unwrap_or(0.0))
            }
            c if c.is_ascii_alphabetic() => {
                let name = self.ident();
                let a = self.args();
                Arg::Typed(name, a)
            }
            _ => {
                self.i += 1;
                Arg::Null
            }
        }
    }
}

fn parse(src: &[u8]) -> HashMap<usize, Ent> {
    let mut map = HashMap::new();
    let mut p = Parser { b: src, i: 0 };
    // Skip to DATA section.
    if let Some(pos) = find(src, b"DATA;") {
        p.i = pos + 5;
    }
    loop {
        p.ws();
        if p.i >= src.len() {
            break;
        }
        if src[p.i] != b'#' {
            // ENDSEC or junk: skip to next ';'.
            if src[p.i..].starts_with(b"ENDSEC") {
                break;
            }
            while p.i < src.len() && src[p.i] != b';' {
                p.i += 1;
            }
            p.i += 1;
            continue;
        }
        p.i += 1;
        let s = p.i;
        while p.i < src.len() && src[p.i].is_ascii_digit() {
            p.i += 1;
        }
        let id: usize = std::str::from_utf8(&src[s..p.i]).ok().and_then(|t| t.parse().ok()).unwrap_or(0);
        p.ws();
        if src.get(p.i) == Some(&b'=') {
            p.i += 1;
        }
        p.ws();
        let ent = if src.get(p.i) == Some(&b'(') {
            // Complex entity.
            p.i += 1;
            let mut parts = Vec::new();
            loop {
                p.ws();
                match src.get(p.i) {
                    Some(b')') | None => {
                        p.i += 1;
                        break;
                    }
                    Some(_) => {
                        let name = p.ident();
                        if name.is_empty() {
                            p.i += 1;
                            continue;
                        }
                        let a = p.args();
                        parts.push((name, a));
                    }
                }
            }
            Ent { name: String::new(), args: Vec::new(), parts }
        } else {
            let name = p.ident();
            let args = p.args();
            Ent { name, args, parts: Vec::new() }
        };
        // Skip to ';'.
        while p.i < src.len() && src[p.i] != b';' {
            p.i += 1;
        }
        p.i += 1;
        map.insert(id, ent);
    }
    map
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

#[derive(Clone, Copy, Debug)]
struct D3 {
    x: f64,
    y: f64,
    z: f64,
}

fn d3(x: f64, y: f64, z: f64) -> D3 {
    D3 { x, y, z }
}

impl D3 {
    fn add(self, o: D3) -> D3 {
        d3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    fn sub(self, o: D3) -> D3 {
        d3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    fn mul(self, s: f64) -> D3 {
        d3(self.x * s, self.y * s, self.z * s)
    }
    fn dot(self, o: D3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    fn cross(self, o: D3) -> D3 {
        d3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    fn norm(self) -> D3 {
        let l = self.len();
        if l > 1e-15 {
            self.mul(1.0 / l)
        } else {
            d3(0.0, 0.0, 1.0)
        }
    }
}

#[derive(Clone, Copy)]
struct Frame {
    o: D3,
    x: D3,
    y: D3,
    z: D3,
}

struct Model<'a> {
    e: &'a HashMap<usize, Ent>,
}

impl<'a> Model<'a> {
    fn ent(&self, id: usize) -> Option<&'a Ent> {
        self.e.get(&id)
    }
    fn point(&self, id: usize) -> Option<D3> {
        let e = self.ent(id)?;
        match e.name.as_str() {
            "CARTESIAN_POINT" => {
                let c = e.args.get(1)?.list();
                Some(d3(c.first()?.f()?, c.get(1).and_then(|v| v.f()).unwrap_or(0.0), c.get(2).and_then(|v| v.f()).unwrap_or(0.0)))
            }
            "VERTEX_POINT" => self.point(e.args.get(1)?.r()?),
            _ => None,
        }
    }
    fn dir(&self, id: usize) -> Option<D3> {
        let e = self.ent(id)?;
        let c = e.args.get(1)?.list();
        Some(d3(c.first()?.f()?, c.get(1).and_then(|v| v.f()).unwrap_or(0.0), c.get(2).and_then(|v| v.f()).unwrap_or(0.0)).norm())
    }
    fn frame(&self, id: usize) -> Option<Frame> {
        let e = self.ent(id)?;
        let o = self.point(e.args.get(1)?.r()?)?;
        let z = e.args.get(2).and_then(|a| a.r()).and_then(|r| self.dir(r)).unwrap_or(d3(0.0, 0.0, 1.0));
        let mut x = e.args.get(3).and_then(|a| a.r()).and_then(|r| self.dir(r)).unwrap_or_else(|| {
            if z.x.abs() < 0.9 {
                d3(1.0, 0.0, 0.0)
            } else {
                d3(0.0, 1.0, 0.0)
            }
        });
        x = x.sub(z.mul(x.dot(z))).norm();
        let y = z.cross(x);
        Some(Frame { o, x, y, z })
    }

    /// Unwrap SURFACE_CURVE / SEAM_CURVE / TRIMMED_CURVE to the 3D curve.
    fn curve(&self, id: usize) -> Option<&'a Ent> {
        let e = self.ent(id)?;
        match e.name.as_str() {
            "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE" | "TRIMMED_CURVE" => self.curve(e.args.get(1)?.r()?),
            _ => Some(e),
        }
    }

    fn edge_points(&self, edge_id: usize) -> Option<Vec<D3>> {
        let e = self.ent(edge_id)?;
        if e.name != "EDGE_CURVE" {
            return None;
        }
        let p1 = self.point(e.args.get(1)?.r()?)?;
        let p2 = self.point(e.args.get(2)?.r()?)?;
        let sense = e.args.get(4).map(|a| a.is_true()).unwrap_or(true);
        let Some(c) = e.args.get(3).and_then(|a| a.r()).and_then(|r| self.curve(r)) else {
            return Some(vec![p1, p2]);
        };
        let pts = match c.name.as_str() {
            "CIRCLE" | "ELLIPSE" => {
                let f = self.frame(c.args.get(1)?.r()?)?;
                let r1 = c.args.get(2)?.f()?;
                let r2 = if c.name == "ELLIPSE" { c.args.get(3)?.f()? } else { r1 };
                let ang = |p: D3| {
                    let d = p.sub(f.o);
                    (d.dot(f.y) / r2).atan2(d.dot(f.x) / r1)
                };
                let a1 = ang(p1);
                let mut a2 = ang(p2);
                let same = p1.sub(p2).len() < 1e-7;
                if sense {
                    while a2 <= a1 + 1e-9 {
                        a2 += TAU;
                    }
                    if !same && a2 - a1 > TAU {
                        a2 -= TAU;
                    }
                } else {
                    while a2 >= a1 - 1e-9 {
                        a2 -= TAU;
                    }
                    if !same && a1 - a2 > TAU {
                        a2 += TAU;
                    }
                }
                let n = (((a2 - a1).abs() / (TAU / 28.0)).ceil() as usize).max(1);
                let mut v = Vec::with_capacity(n + 1);
                for i in 0..=n {
                    let a = a1 + (a2 - a1) * i as f64 / n as f64;
                    v.push(f.o.add(f.x.mul(r1 * a.cos())).add(f.y.mul(r2 * a.sin())));
                }
                v[0] = p1;
                v[n] = p2;
                v
            }
            "B_SPLINE_CURVE_WITH_KNOTS" => {
                let mut v = bspline_curve(self, &c.args).unwrap_or_else(|| vec![p1, p2]);
                if v.len() >= 2 {
                    let (f, l) = (v[0], v[v.len() - 1]);
                    let start = if sense { p1 } else { p2 };
                    if f.sub(start).len() > l.sub(start).len() {
                        v.reverse();
                    }
                    if !sense {
                        v.reverse();
                    }
                }
                v
            }
            _ if c.name.is_empty() => {
                // Complex (e.g. rational B-spline): find the knot part.
                complex_bspline(self, c).map(|mut v| {
                    if v.len() >= 2 && v[0].sub(p1).len() > v[v.len() - 1].sub(p1).len() {
                        v.reverse();
                    }
                    v
                }).unwrap_or_else(|| vec![p1, p2])
            }
            _ => vec![p1, p2],
        };
        Some(pts)
    }

    fn loop_points(&self, bound_id: usize) -> Option<Vec<D3>> {
        let b = self.ent(bound_id)?;
        let lp = self.ent(b.args.get(1)?.r()?)?;
        let orient = b.args.get(2).map(|a| a.is_true()).unwrap_or(true);
        let mut out: Vec<D3> = Vec::new();
        match lp.name.as_str() {
            "EDGE_LOOP" => {
                for oe in lp.args.get(1)?.list() {
                    let oe = self.ent(oe.r()?)?;
                    // ORIENTED_EDGE('', *, *, #edge, .T.)
                    let edge = oe.args.get(3)?.r()?;
                    let fwd = oe.args.get(4).map(|a| a.is_true()).unwrap_or(true);
                    let mut pts = self.edge_points(edge)?;
                    if !fwd {
                        pts.reverse();
                    }
                    for p in pts {
                        if out.last().map(|l| l.sub(p).len() < 1e-9).unwrap_or(false) {
                            continue;
                        }
                        out.push(p);
                    }
                }
            }
            "POLY_LOOP" => {
                for r in lp.args.get(1)?.list() {
                    out.push(self.point(r.r()?)?);
                }
            }
            _ => return None,
        }
        while out.len() > 1 && out[0].sub(out[out.len() - 1]).len() < 1e-9 {
            out.pop();
        }
        if !orient {
            out.reverse();
        }
        Some(out)
    }
}

fn expand_knots(mults: &[Arg], knots: &[Arg]) -> Vec<f64> {
    let mut k = Vec::new();
    for (m, v) in mults.iter().zip(knots) {
        let m = m.f().unwrap_or(1.0) as usize;
        let v = v.f().unwrap_or(0.0);
        for _ in 0..m {
            k.push(v);
        }
    }
    k
}

/// De Boor evaluation of a (non-rational or rational) B-spline.
fn de_boor(deg: usize, knots: &[f64], cps: &[[f64; 4]], t: f64) -> [f64; 4] {
    let n = cps.len();
    if n == 0 {
        return [0.0; 4];
    }
    let deg = deg.min(n - 1);
    let mut k = deg;
    while k + 1 < n && t >= knots[k + 1] {
        k += 1;
    }
    let mut d: Vec<[f64; 4]> = (0..=deg).map(|j| cps[(j + k).saturating_sub(deg).min(n - 1)]).collect();
    for r in 1..=deg {
        for j in (r..=deg).rev() {
            let i = j + k - deg;
            let denom = knots.get(i + deg + 1 - r).copied().unwrap_or(1.0) - knots.get(i).copied().unwrap_or(0.0);
            let a = if denom.abs() < 1e-15 { 0.0 } else { (t - knots[i]) / denom };
            for c in 0..4 {
                d[j][c] = (1.0 - a) * d[j - 1][c] + a * d[j][c];
            }
        }
    }
    d[deg]
}

fn bspline_samples(deg: usize, knots: &[f64], cps: &[[f64; 4]], n: usize) -> Vec<D3> {
    if knots.len() < cps.len() + deg + 1 || cps.is_empty() {
        return cps.iter().map(|c| d3(c[0] / c[3], c[1] / c[3], c[2] / c[3])).collect();
    }
    let t0 = knots[deg];
    let t1 = knots[cps.len()];
    (0..=n)
        .map(|i| {
            let t = t0 + (t1 - t0) * i as f64 / n as f64;
            let t = t.min(t1 - 1e-12 * (t1 - t0).abs().max(1e-12));
            let p = de_boor(deg, knots, cps, t);
            d3(p[0] / p[3], p[1] / p[3], p[2] / p[3])
        })
        .collect()
}

fn bspline_curve(m: &Model, a: &[Arg]) -> Option<Vec<D3>> {
    // (name, degree, (cps), form, closed, self_int, (mults), (knots), spec)
    let deg = a.get(1)?.f()? as usize;
    let cps: Vec<[f64; 4]> = a.get(2)?.list().iter().filter_map(|r| m.point(r.r()?)).map(|p| [p.x, p.y, p.z, 1.0]).collect();
    let knots = expand_knots(a.get(6)?.list(), a.get(7)?.list());
    let n = (cps.len() * 4).clamp(8, 48);
    Some(bspline_samples(deg, &knots, &cps, n))
}

fn complex_bspline(m: &Model, e: &Ent) -> Option<Vec<D3>> {
    let mut deg = None;
    let mut cps: Vec<[f64; 4]> = Vec::new();
    let mut knots = Vec::new();
    let mut weights: Vec<f64> = Vec::new();
    for (name, a) in &e.parts {
        match name.as_str() {
            "B_SPLINE_CURVE" => {
                deg = a.first()?.f().map(|d| d as usize);
                cps = a.get(1)?.list().iter().filter_map(|r| m.point(r.r()?)).map(|p| [p.x, p.y, p.z, 1.0]).collect();
            }
            "B_SPLINE_CURVE_WITH_KNOTS" => knots = expand_knots(a.first()?.list(), a.get(1)?.list()),
            "RATIONAL_B_SPLINE_CURVE" => weights = a.first()?.list().iter().filter_map(|w| w.f()).collect(),
            _ => {}
        }
    }
    if weights.len() == cps.len() {
        for (c, w) in cps.iter_mut().zip(&weights) {
            *c = [c[0] * w, c[1] * w, c[2] * w, *w];
        }
    }
    let n = (cps.len() * 4).clamp(8, 48);
    Some(bspline_samples(deg?, &knots, &cps, n))
}

// ---------------------------------------------------------------------------
// Polygon triangulation (ear clipping with hole bridging).

type P2 = [f64; 2];

fn area2(p: &[P2]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1]).sum::<f64>() / 2.0
}

fn cross(o: P2, a: P2, b: P2) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn seg_cross(a: P2, b: P2, c: P2, d: P2) -> bool {
    let d1 = cross(c, d, a);
    let d2 = cross(c, d, b);
    let d3 = cross(a, b, c);
    let d4 = cross(a, b, d);
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

fn dedup(mut p: Vec<P2>) -> Vec<P2> {
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-10 && (a[1] - b[1]).abs() < 1e-10);
    while p.len() > 1 && (p[0][0] - p[p.len() - 1][0]).abs() < 1e-10 && (p[0][1] - p[p.len() - 1][1]).abs() < 1e-10 {
        p.pop();
    }
    p
}

pub fn triangulate(outer: Vec<P2>, holes: Vec<Vec<P2>>) -> Vec<[P2; 3]> {
    match bridge(outer, holes) {
        Some(poly) => ear_clip(&poly),
        None => Vec::new(),
    }
}

/// One counter-clockwise polygon: the outline with its holes joined in
/// through narrow cuts.
fn bridge(outer: Vec<P2>, holes: Vec<Vec<P2>>) -> Option<Vec<P2>> {
    let mut poly = dedup(outer);
    if poly.len() < 3 {
        return None;
    }
    if area2(&poly) < 0.0 {
        poly.reverse();
    }
    let mut holes: Vec<Vec<P2>> = holes
        .into_iter()
        .map(dedup)
        .filter(|h| h.len() >= 3)
        .map(|mut h| {
            if area2(&h) > 0.0 {
                h.reverse();
            }
            h
        })
        .collect();
    holes.sort_by(|a, b| {
        let ma = a.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        let mb = b.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        mb.partial_cmp(&ma).unwrap_or(std::cmp::Ordering::Equal)
    });
    for hi in 0..holes.len() {
        let hole = &holes[hi];
        let (mi, m) = hole.iter().enumerate().max_by(|a, b| a.1[0].partial_cmp(&b.1[0]).unwrap_or(std::cmp::Ordering::Equal)).map(|(i, p)| (i, *p)).unwrap();
        let mut best: Option<(usize, f64)> = None;
        for (vi, v) in poly.iter().enumerate() {
            let d = (v[0] - m[0]).powi(2) + (v[1] - m[1]).powi(2);
            if best.map(|b| d >= b.1).unwrap_or(false) {
                continue;
            }
            let blocked = |pts: &[P2]| {
                let n = pts.len();
                (0..n).any(|k| {
                    let (a, b) = (pts[k], pts[(k + 1) % n]);
                    seg_cross(m, *v, a, b)
                })
            };
            if blocked(&poly) || holes[hi..].iter().any(|h| blocked(h)) {
                continue;
            }
            best = Some((vi, d));
        }
        let vi = best.map(|b| b.0).unwrap_or(0);
        let mut merged = Vec::with_capacity(poly.len() + hole.len() + 2);
        merged.extend_from_slice(&poly[..=vi]);
        for k in 0..=hole.len() {
            merged.push(hole[(mi + k) % hole.len()]);
        }
        merged.extend_from_slice(&poly[vi..]);
        poly = merged;
    }
    Some(poly)
}

/// The part of a polygon on one side of the line `p[axis] = c`
/// (Sutherland–Hodgman): `keep_above` keeps the side with larger values.
fn clip_half(poly: &[P2], axis: usize, c: f64, keep_above: bool) -> Vec<P2> {
    let inside = |p: &P2| if keep_above { p[axis] >= c } else { p[axis] <= c };
    let mut out = Vec::with_capacity(poly.len() + 4);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (ia, ib) = (inside(&a), inside(&b));
        if ia {
            out.push(a);
        }
        if ia != ib {
            // Always measured from the lower end, so both neighbouring cells
            // get exactly the same point.
            let (lo, hi) = if a[axis] < b[axis] { (a, b) } else { (b, a) };
            let t = (c - lo[axis]) / (hi[axis] - lo[axis]);
            let mut q = [lo[0] + (hi[0] - lo[0]) * t, lo[1] + (hi[1] - lo[1]) * t];
            q[axis] = c;
            out.push(q);
        }
    }
    out
}

/// Triangles covering a polygon (with holes) cut into a grid of cells of
/// `cell` size, so no triangle is larger than a cell: on a curved surface
/// they then follow it closely, without long slivers.
fn triangulate_grid(outer: Vec<P2>, holes: Vec<Vec<P2>>, cell: [f64; 2]) -> Vec<[P2; 3]> {
    let Some(poly) = bridge(outer, holes) else { return Vec::new() };
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in &poly {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    let count = |a: usize| if cell[a] < f64::MAX { ((hi[a] - lo[a]) / cell[a]).ceil().clamp(1.0, 96.0) as usize } else { 1 };
    let (nx, ny) = (count(0), count(1));
    if nx * ny == 1 {
        return ear_clip(&poly);
    }
    let edge = |a: usize, n: usize, i: usize| if i == 0 { lo[a] } else if i == n { hi[a] } else { lo[a] + (hi[a] - lo[a]) * i as f64 / n as f64 };
    let mut out = Vec::new();
    for i in 0..nx {
        let mut col = poly.clone();
        if i > 0 {
            col = clip_half(&col, 0, edge(0, nx, i), true);
        }
        if i + 1 < nx {
            col = clip_half(&col, 0, edge(0, nx, i + 1), false);
        }
        if col.len() < 3 {
            continue;
        }
        for j in 0..ny {
            let mut piece = col.clone();
            if j > 0 {
                piece = clip_half(&piece, 1, edge(1, ny, j), true);
            }
            if j + 1 < ny {
                piece = clip_half(&piece, 1, edge(1, ny, j + 1), false);
            }
            let piece = dedup(piece);
            if piece.len() < 3 || area2(&piece).abs() < 1e-14 {
                continue;
            }
            out.extend(ear_clip(&piece));
        }
    }
    out
}

fn ear_clip(p: &[P2]) -> Vec<[P2; 3]> {
    let mut idx: Vec<usize> = (0..p.len()).collect();
    let mut out = Vec::with_capacity(p.len());
    let scale = {
        let (mut mn, mut mx) = ([f64::MAX; 2], [f64::MIN; 2]);
        for q in p {
            mn = [mn[0].min(q[0]), mn[1].min(q[1])];
            mx = [mx[0].max(q[0]), mx[1].max(q[1])];
        }
        ((mx[0] - mn[0]).max(mx[1] - mn[1])).max(1e-9)
    };
    let eps = scale * scale * 1e-12;
    let mut guard = 0;
    while idx.len() > 3 && guard < p.len() * p.len() + 10 {
        guard += 1;
        let n = idx.len();
        let mut found = None;
        for i in 0..n {
            let (a, b, c) = (p[idx[(i + n - 1) % n]], p[idx[i]], p[idx[(i + 1) % n]]);
            if cross(a, b, c) <= eps {
                continue;
            }
            let inside = idx.iter().any(|&k| {
                let q = p[k];
                if (q[0] == a[0] && q[1] == a[1]) || (q[0] == b[0] && q[1] == b[1]) || (q[0] == c[0] && q[1] == c[1]) {
                    return false;
                }
                cross(a, b, q) >= 0.0 && cross(b, c, q) >= 0.0 && cross(c, a, q) >= 0.0
            });
            if !inside {
                found = Some(i);
                break;
            }
        }
        match found {
            Some(i) => {
                let n = idx.len();
                out.push([p[idx[(i + n - 1) % n]], p[idx[i]], p[idx[(i + 1) % n]]]);
                idx.remove(i);
            }
            None => {
                // Degenerate: drop the flattest vertex and carry on.
                let n = idx.len();
                let (i, _) = (0..n)
                    .map(|i| (i, cross(p[idx[(i + n - 1) % n]], p[idx[i]], p[idx[(i + 1) % n]]).abs()))
                    .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                    .unwrap();
                let t = [p[idx[(i + n - 1) % n]], p[idx[i]], p[idx[(i + 1) % n]]];
                if cross(t[0], t[1], t[2]) > 0.0 {
                    out.push(t);
                }
                idx.remove(i);
            }
        }
    }
    if idx.len() == 3 {
        out.push([p[idx[0]], p[idx[1]], p[idx[2]]]);
    }
    out
}

// ---------------------------------------------------------------------------
// Surfaces.

/// A curve turned around an axis, as a polyline in (distance from the axis,
/// height along it), with the length along it at each point.
#[derive(Clone)]
struct Profile {
    pts: Vec<[f64; 3]>,
    /// The curve closes on itself: v is then an angle (0..2π over its length).
    closed: bool,
}

impl Profile {
    fn len(&self) -> f64 {
        self.pts.last().map(|p| p[2]).unwrap_or(0.0).max(1e-9)
    }
    /// Position along the curve (v) nearest to a point (r, h).
    fn locate(&self, r: f64, h: f64) -> f64 {
        let mut best = (f64::MAX, 0.0);
        for w in self.pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (dr, dh) = (b[0] - a[0], b[1] - a[1]);
            let l2 = dr * dr + dh * dh;
            let t = if l2 > 1e-18 { (((r - a[0]) * dr + (h - a[1]) * dh) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let (er, eh) = (a[0] + dr * t - r, a[1] + dh * t - h);
            let d = er * er + eh * eh;
            if d < best.0 {
                best = (d, a[2] + (b[2] - a[2]) * t);
            }
        }
        if self.closed {
            best.1 / self.len() * TAU
        } else {
            best.1
        }
    }
    /// The point (r, h) at position v.
    fn at(&self, v: f64) -> (f64, f64) {
        let s = if self.closed { v.rem_euclid(TAU) / TAU * self.len() } else { v };
        let i = self.pts.partition_point(|p| p[2] < s).clamp(1, self.pts.len().max(2) - 1);
        let (a, b) = (self.pts[i - 1], self.pts[i]);
        let t = if b[2] - a[2] > 1e-18 { ((s - a[2]) / (b[2] - a[2])).clamp(0.0, 1.0) } else { 0.0 };
        (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
    }
}

/// A B-spline surface patch (control points with weights, knots), for
/// faces trimmed by their edge loops.
#[derive(Clone)]
struct Spline {
    du: usize,
    dv: usize,
    rows: Vec<Vec<[f64; 4]>>,
    uk: Vec<f64>,
    vk: Vec<f64>,
    /// Parameter ranges.
    u0: f64,
    u1: f64,
    v0: f64,
    v1: f64,
    /// The patch closes on itself along u / v (first and last rows meet):
    /// that parameter then runs over 0..2π, like an angle.
    closed: (bool, bool),
    /// Points on a grid of parameters, for a first guess when inverting.
    samples: Vec<(P2, D3)>,
    /// Size of the patch, for tolerances.
    size: f64,
    /// Unused (surfaces with a frame need one).
    frame: Frame,
}

const SPLINE_SAMPLES: usize = 24;

impl Spline {
    fn new(du: usize, dv: usize, rows: Vec<Vec<[f64; 4]>>, uk: Vec<f64>, vk: Vec<f64>) -> Option<Spline> {
        let nu = rows.len();
        let nv = rows.first()?.len();
        if nu < 2 || nv < 2 || rows.iter().any(|r| r.len() != nv) || uk.len() < nu + du + 1 || vk.len() < nv + dv + 1 {
            return None;
        }
        let (u0, u1, v0, v1) = (uk[du], uk[nu], vk[dv], vk[nv]);
        if !(u1 > u0 && v1 > v0) {
            return None;
        }
        let pt = |c: &[f64; 4]| d3(c[0] / c[3], c[1] / c[3], c[2] / c[3]);
        let (mut lo, mut hi) = (d3(f64::MAX, f64::MAX, f64::MAX), d3(f64::MIN, f64::MIN, f64::MIN));
        for c in rows.iter().flatten() {
            let p = pt(c);
            lo = d3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = d3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        let size = hi.sub(lo).len().max(1e-9);
        let tol = size * 1e-7;
        let closed_u = (0..nv).all(|j| pt(&rows[0][j]).sub(pt(&rows[nu - 1][j])).len() < tol);
        let closed_v = rows.iter().all(|r| pt(&r[0]).sub(pt(&r[nv - 1])).len() < tol);
        let frame = Frame { o: lo, x: d3(1.0, 0.0, 0.0), y: d3(0.0, 1.0, 0.0), z: d3(0.0, 0.0, 1.0) };
        let mut sp = Spline { du, dv, rows, uk, vk, u0, u1, v0, v1, closed: (closed_u, closed_v), samples: Vec::new(), size, frame };
        let n = SPLINE_SAMPLES;
        let (su, sv) = sp.scale();
        for i in 0..=n {
            for j in 0..=n {
                let uv = [su * i as f64 / n as f64, sv * j as f64 / n as f64];
                sp.samples.push((uv, sp.eval(uv)));
            }
        }
        Some(sp)
    }
    /// The range of the (normalised) parameters: 2π when closed, else 1.
    fn scale(&self) -> (f64, f64) {
        (if self.closed.0 { TAU } else { 1.0 }, if self.closed.1 { TAU } else { 1.0 })
    }
    /// Point at normalised parameters.
    fn eval(&self, uv: P2) -> D3 {
        let (su, sv) = self.scale();
        let norm = |t: f64, s: f64, closed: bool| if closed { t.rem_euclid(s) / s } else { (t / s).clamp(0.0, 1.0) };
        let u = self.u0 + (self.u1 - self.u0) * norm(uv[0], su, self.closed.0);
        let v = self.v0 + (self.v1 - self.v0) * norm(uv[1], sv, self.closed.1);
        let u = u.min(self.u1 - 1e-12 * (self.u1 - self.u0));
        let v = v.min(self.v1 - 1e-12 * (self.v1 - self.v0));
        let nv = self.rows[0].len();
        let col: Vec<[f64; 4]> = (0..nv)
            .map(|j| {
                let column: Vec<[f64; 4]> = self.rows.iter().map(|r| r[j]).collect();
                de_boor(self.du, &self.uk, &column, u)
            })
            .collect();
        let p = de_boor(self.dv, &self.vk, &col, v);
        d3(p[0] / p[3], p[1] / p[3], p[2] / p[3])
    }
    /// Normalised parameters of the point of the patch nearest to `p`:
    /// the nearest sample, refined by Gauss-Newton steps.
    fn invert(&self, p: D3) -> (P2, f64) {
        let (su, sv) = self.scale();
        let mut uv = self
            .samples
            .iter()
            .min_by(|a, b| a.1.sub(p).len().total_cmp(&b.1.sub(p).len()))
            .map(|s| s.0)
            .unwrap_or([0.0, 0.0]);
        let h = [su * 1e-5, sv * 1e-5];
        for _ in 0..12 {
            let s0 = self.eval(uv);
            let r = p.sub(s0);
            let du = self.eval([uv[0] + h[0], uv[1]]).sub(self.eval([uv[0] - h[0], uv[1]])).mul(0.5 / h[0]);
            let dv = self.eval([uv[0], uv[1] + h[1]]).sub(self.eval([uv[0], uv[1] - h[1]])).mul(0.5 / h[1]);
            let (a, b, c) = (du.dot(du), du.dot(dv), dv.dot(dv));
            let det = a * c - b * b;
            if det.abs() < 1e-30 {
                break;
            }
            let (e, f) = (du.dot(r), dv.dot(r));
            let step = [(c * e - b * f) / det, (a * f - b * e) / det];
            uv = [uv[0] + step[0], uv[1] + step[1]];
            if !self.closed.0 {
                uv[0] = uv[0].clamp(0.0, su);
            }
            if !self.closed.1 {
                uv[1] = uv[1].clamp(0.0, sv);
            }
            if step[0].abs() < su * 1e-10 && step[1].abs() < sv * 1e-10 {
                break;
            }
        }
        let d = self.eval(uv).sub(p).len();
        (uv, d)
    }
    /// True size of one unit of each normalised parameter (average over the
    /// sample grid), so the triangulation works on nearly true shapes.
    fn metric(&self) -> (f64, f64) {
        let n = SPLINE_SAMPLES + 1;
        let at = |i: usize, j: usize| self.samples[i * n + j].1;
        let (su, sv) = self.scale();
        let (mut lu, mut lv) = (0.0, 0.0);
        for k in 0..n {
            for m in 1..n {
                lu += at(m, k).sub(at(m - 1, k)).len();
                lv += at(k, m).sub(at(k, m - 1)).len();
            }
        }
        ((lu / n as f64 / su).max(1e-9), (lv / n as f64 / sv).max(1e-9))
    }
    /// Grid steps: about two cells per control point each way (4 to 16).
    fn steps(&self) -> (f64, f64) {
        let (su, sv) = self.scale();
        let gu = (self.rows.len() * 2).clamp(4, 16) as f64;
        let gv = (self.rows[0].len() * 2).clamp(4, 16) as f64;
        (su / gu, sv / gv)
    }
}

#[derive(Clone)]
enum Surf {
    Plane(Frame),
    Cyl(Frame, f64),
    Cone(Frame, f64, f64),
    Sphere(Frame, f64),
    Torus(Frame, f64, f64),
    /// SURFACE_OF_REVOLUTION: the frame's z is the axis.
    Revolve(Frame, Profile),
    /// SURFACE_OF_LINEAR_EXTRUSION: the curve in the frame's x-y plane,
    /// pushed along its z. u runs along the curve, v along z.
    Extrude(Frame, Profile),
    /// A B-spline patch trimmed by the face's edges.
    Spline(Box<Spline>),
}

impl Surf {
    fn frame(&self) -> &Frame {
        match self {
            Surf::Plane(f) | Surf::Cyl(f, _) | Surf::Cone(f, _, _) | Surf::Sphere(f, _) | Surf::Torus(f, _, _) | Surf::Revolve(f, _) | Surf::Extrude(f, _) => f,
            Surf::Spline(sp) => &sp.frame,
        }
    }
    fn periodic(&self) -> (bool, bool) {
        match self {
            Surf::Plane(_) => (false, false),
            Surf::Cyl(..) | Surf::Cone(..) | Surf::Sphere(..) => (true, false),
            Surf::Torus(..) => (true, true),
            Surf::Revolve(_, p) => (true, p.closed),
            Surf::Extrude(_, p) => (p.closed, false),
            Surf::Spline(sp) => sp.closed,
        }
    }
    fn to_uv(&self, p: D3) -> P2 {
        if let Surf::Spline(sp) = self {
            return sp.invert(p).0;
        }
        let f = self.frame();
        let d = p.sub(f.o);
        let (lx, ly, lz) = (d.dot(f.x), d.dot(f.y), d.dot(f.z));
        match self {
            Surf::Plane(_) => [lx, ly],
            Surf::Cyl(..) | Surf::Cone(..) => [ly.atan2(lx), lz],
            Surf::Sphere(_, r) => [ly.atan2(lx), (lz / r).clamp(-1.0, 1.0).asin()],
            Surf::Torus(_, big, _) => {
                let u = ly.atan2(lx);
                let rad = (lx * lx + ly * ly).sqrt() - big;
                [u, lz.atan2(rad)]
            }
            Surf::Revolve(_, prof) => [ly.atan2(lx), prof.locate((lx * lx + ly * ly).sqrt(), lz)],
            Surf::Extrude(_, prof) => [prof.locate(lx, ly), lz],
            Surf::Spline(_) => unreachable!(),
        }
    }
    fn from_uv(&self, uv: P2) -> D3 {
        if let Surf::Spline(sp) = self {
            return sp.eval(uv);
        }
        let f = self.frame();
        let (u, v) = (uv[0], uv[1]);
        let ring = |r: f64| f.x.mul(r * u.cos()).add(f.y.mul(r * u.sin()));
        match self {
            Surf::Plane(_) => f.o.add(f.x.mul(u)).add(f.y.mul(v)),
            Surf::Cyl(_, r) => f.o.add(ring(*r)).add(f.z.mul(v)),
            Surf::Cone(_, r, semi) => f.o.add(ring(r + v * semi.tan())).add(f.z.mul(v)),
            Surf::Sphere(_, r) => f.o.add(ring(r * v.cos())).add(f.z.mul(r * v.sin())),
            Surf::Torus(_, big, small) => f.o.add(ring(big + small * v.cos())).add(f.z.mul(small * v.sin())),
            Surf::Revolve(_, prof) => {
                let (r, h) = prof.at(v);
                f.o.add(ring(r)).add(f.z.mul(h))
            }
            Surf::Extrude(_, prof) => {
                let (a, b) = prof.at(u);
                f.o.add(f.x.mul(a)).add(f.y.mul(b)).add(f.z.mul(v))
            }
            Surf::Spline(_) => unreachable!(),
        }
    }
    /// Metric scale of (u, v) so the triangulation works on nearly true shapes.
    fn metric(&self) -> (f64, f64) {
        match self {
            Surf::Plane(_) => (1.0, 1.0),
            Surf::Cyl(_, r) => (r.max(1e-6), 1.0),
            Surf::Cone(_, r, _) => (r.max(0.05), 1.0),
            Surf::Sphere(_, r) => (*r, *r),
            Surf::Torus(_, big, small) => (big.max(1e-6), small.max(1e-6)),
            Surf::Revolve(_, prof) => {
                let r = prof.pts.iter().map(|p| p[0]).sum::<f64>() / prof.pts.len().max(1) as f64;
                (r.max(0.05), if prof.closed { prof.len() / TAU } else { 1.0 })
            }
            Surf::Extrude(_, prof) => (if prof.closed { prof.len() / TAU } else { 1.0 }, 1.0),
            Surf::Spline(sp) => sp.metric(),
        }
    }
    /// Largest step in u and in v between the points of a curved face's
    /// triangles, so they follow the surface closely.
    fn steps(&self) -> (f64, f64) {
        match self {
            Surf::Plane(_) => (f64::MAX, f64::MAX),
            Surf::Cyl(..) | Surf::Cone(..) => (0.24, f64::MAX),
            Surf::Sphere(..) | Surf::Torus(..) => (0.24, 0.3),
            Surf::Revolve(_, prof) => (0.24, if prof.closed { 0.3 } else { (prof.len() / 12.0).max(1e-4) }),
            // One column per piece of the sampled curve; straight along v.
            Surf::Extrude(_, prof) => {
                let pieces = prof.pts.len().saturating_sub(1).max(1) as f64;
                (if prof.closed { TAU / pieces } else { (prof.len() / pieces).max(1e-4) }, f64::MAX)
            }
            Surf::Spline(sp) => sp.steps(),
        }
    }
}

fn unwrap_loop(uv: &mut [P2], pu: bool, pv: bool) {
    for i in 1..uv.len() {
        for (c, per) in [(0usize, pu), (1usize, pv)] {
            if !per {
                continue;
            }
            let prev = uv[i - 1][c];
            while uv[i][c] - prev > PI {
                uv[i][c] -= TAU;
            }
            while uv[i][c] - prev < -PI {
                uv[i][c] += TAU;
            }
        }
    }
}

fn newell(pts: &[D3]) -> D3 {
    let mut n = d3(0.0, 0.0, 0.0);
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        n.x += (a.y - b.y) * (a.z + b.z);
        n.y += (a.z - b.z) * (a.x + b.x);
        n.z += (a.x - b.x) * (a.y + b.y);
    }
    n.norm()
}

fn flat_fallback(loops: &[Vec<D3>], out: &mut Vec<[D3; 3]>) {
    let Some(outer) = loops.first() else { return };
    let n = newell(outer);
    let x = if n.x.abs() < 0.9 { d3(1.0, 0.0, 0.0) } else { d3(0.0, 1.0, 0.0) };
    let x = x.sub(n.mul(x.dot(n))).norm();
    let y = n.cross(x);
    let o = outer[0];
    let to2 = |p: &D3| [p.sub(o).dot(x), p.sub(o).dot(y)];
    // Keep each 2D point's 3D original so curved faces keep their shape.
    let mut map: Vec<(P2, D3)> = Vec::new();
    let outer2: Vec<P2> = outer.iter().map(|p| {
        let q = to2(p);
        map.push((q, *p));
        q
    }).collect();
    let holes2: Vec<Vec<P2>> = loops[1..].iter().map(|l| l.iter().map(|p| {
        let q = to2(p);
        map.push((q, *p));
        q
    }).collect()).collect();
    let find = |q: P2| {
        map.iter()
            .find(|(k, _)| (k[0] - q[0]).abs() < 1e-12 && (k[1] - q[1]).abs() < 1e-12)
            .map(|(_, p)| *p)
            .unwrap_or_else(|| o.add(x.mul(q[0])).add(y.mul(q[1])))
    };
    for t in triangulate(outer2, holes2) {
        out.push([find(t[0]), find(t[1]), find(t[2])]);
    }
}

/// Triangles joining two paths that both run from u0 to u0 + 2π (u
/// increasing), using only their own points: each step advances along
/// whichever path has the nearer next point.
fn zipper(a: &[P2], b: &[P2]) -> Vec<[P2; 3]> {
    let (mut i, mut j) = (0usize, 0usize);
    let mut out = Vec::with_capacity(a.len() + b.len());
    while i + 1 < a.len() || j + 1 < b.len() {
        let take_a = j + 1 >= b.len() || (i + 1 < a.len() && a[i + 1][0] <= b[j + 1][0]);
        if take_a {
            out.push([a[i], a[i + 1], b[j]]);
            i += 1;
        } else {
            out.push([a[i], b[j + 1], b[j]]);
            j += 1;
        }
    }
    out
}

/// A loop that goes once round a periodic u, as a path from u0 to u0 + 2π
/// (u increasing), with points added exactly at both ends.
fn open_band(l: &[P2], u0: f64) -> Option<Vec<P2>> {
    if l.len() < 3 {
        return None;
    }
    let mut pts: Vec<P2> = l.to_vec();
    // Make u increase along it.
    let total: f64 = pts.windows(2).map(|w| w[1][0] - w[0][0]).sum();
    if total < 0.0 {
        pts.reverse();
    }
    // Start at the point just past u0, and unwrap from there.
    let w = |u: f64| (u - u0).rem_euclid(TAU);
    let first = (0..pts.len()).min_by(|&i, &j| w(pts[i][0]).total_cmp(&w(pts[j][0])))?;
    pts.rotate_left(first);
    let mut out: Vec<P2> = Vec::with_capacity(pts.len() + 2);
    let mut prev = w(pts[0][0]);
    out.push([u0 + prev, pts[0][1]]);
    for p in &pts[1..] {
        let mut x = w(p[0]);
        while x < prev - PI {
            x += TAU;
        }
        prev = x;
        out.push([u0 + x, p[1]]);
    }
    // The points at exactly u0 and u0 + 2π, between the last and first point.
    let (last, firstp) = (out[out.len() - 1], out[0]);
    let gap = firstp[0] + TAU - last[0];
    let t = if gap.abs() > 1e-12 { (u0 + TAU - last[0]) / gap } else { 0.0 };
    let v = last[1] + (firstp[1] - last[1]) * t.clamp(0.0, 1.0);
    if firstp[0] - u0 > 1e-9 {
        out.insert(0, [u0, v]);
    }
    if u0 + TAU - last[0] > 1e-9 {
        out.push([u0 + TAU, v]);
    }
    // Sanity: it must go once round, forwards.
    let span = out[out.len() - 1][0] - out[0][0];
    ((span - TAU).abs() < 1e-6 && out.windows(2).all(|w| w[1][0] >= w[0][0] - 1e-9)).then_some(out)
}

fn param_face(s: &Surf, loops: &[Vec<D3>], out: &mut Vec<[D3; 3]>) {
    let (pu, pv) = s.periodic();
    let (mu, mv) = s.metric();
    let mut uvs: Vec<Vec<P2>> = loops
        .iter()
        .map(|l| {
            let mut v: Vec<P2> = l.iter().map(|p| s.to_uv(*p)).collect();
            unwrap_loop(&mut v, pu, pv);
            v
        })
        .collect();
    // Loops that go all the way round a periodic surface without a seam.
    let wraps = |l: &[P2], c: usize| l.len() > 2 && {
        let (f, last) = (l[0][c], l[l.len() - 1][c]);
        let step = l.windows(2).map(|w| w[1][c] - w[0][c]).sum::<f64>() + 0.0;
        (step.abs() > PI * 1.5) && (f - last).abs() > PI
    };
    if pu && uvs.iter().any(|l| wraps(l, 0)) {
        let band: Vec<&Vec<P2>> = uvs.iter().filter(|l| wraps(l, 0)).collect();
        if band.len() == 2 && !(pv && uvs.iter().any(|l| wraps(l, 1))) {
            // A full band between two circles (a cylinder or cone wall, or a
            // rounded edge on a torus): cut it open at one angle and fill it
            // like any face, keeping the circles' own points so that the
            // neighbouring faces meet it exactly.
            let u0 = band[0][0][0];
            let (Some(a), Some(mut b)) = (open_band(band[0], u0), open_band(band[1], u0)) else {
                flat_fallback(loops, out);
                return;
            };
            if pv {
                // An angle: take the shorter way between the two circles
                // (a rounded edge is at most a half turn).
                let k = ((b[0][1] - a[0][1]) / TAU).round();
                b.iter_mut().for_each(|p| p[1] -= k * TAU);
            }
            // Rows between the two circles where the surface bends along v
            // (rounded edges); a cylinder or cone wall needs none.
            let sv = s.steps().1;
            let dv = (a.iter().map(|p| p[1]).sum::<f64>() / a.len() as f64 - b.iter().map(|p| p[1]).sum::<f64>() / b.len() as f64).abs();
            let rows = if sv < f64::MAX { (dv / sv).ceil().clamp(1.0, 64.0) as usize } else { 1 };
            let mut us: Vec<f64> = a.iter().chain(b.iter()).map(|p| p[0]).collect();
            us.sort_by(f64::total_cmp);
            us.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
            let v_at = |l: &[P2], u: f64| {
                let i = l.partition_point(|p| p[0] < u).clamp(1, l.len() - 1);
                let (p, q) = (l[i - 1], l[i]);
                let t = if q[0] - p[0] > 1e-15 { ((u - p[0]) / (q[0] - p[0])).clamp(0.0, 1.0) } else { 0.0 };
                p[1] + (q[1] - p[1]) * t
            };
            let mut prev = a.clone();
            for k in 1..=rows {
                let row: Vec<P2> = if k == rows {
                    b.clone()
                } else {
                    let f = k as f64 / rows as f64;
                    us.iter().map(|&u| [u, v_at(&a, u) + (v_at(&b, u) - v_at(&a, u)) * f]).collect()
                };
                for t in zipper(&prev, &row) {
                    out.push(t.map(|p| s.from_uv(p)));
                }
                prev = row;
            }
            return;
        }
        flat_fallback(loops, out);
        return;
    }
    if pv && uvs.iter().any(|l| wraps(l, 1)) {
        flat_fallback(loops, out);
        return;
    }
    // Bring holes into the same period as the outer loop.
    if pu && uvs.len() > 1 {
        let mean = |l: &Vec<P2>| l.iter().map(|p| p[0]).sum::<f64>() / l.len() as f64;
        let m0 = mean(&uvs[0]);
        for l in uvs.iter_mut().skip(1) {
            let k = ((m0 - mean(l)) / TAU).round();
            l.iter_mut().for_each(|p| p[0] += k * TAU);
        }
    }
    let scaled: Vec<Vec<P2>> = uvs.iter().map(|l| l.iter().map(|p| [p[0] * mu, p[1] * mv]).collect()).collect();
    let tris = if matches!(s, Surf::Plane(_)) {
        triangulate(scaled[0].clone(), scaled[1..].to_vec())
    } else {
        // Cells (in true size) small enough to follow the curve: a step of
        // `steps()` each way; cylinders and cones are straight along v, so
        // whole columns are enough there.
        let (su, sv) = s.steps();
        let cu = su * mu;
        let cv = if sv < f64::MAX { sv * mv } else { f64::MAX };
        triangulate_grid(scaled[0].clone(), scaled[1..].to_vec(), [cu, cv])
    };
    // Points on the face's edges must sit where the neighbouring faces have
    // them: the edge's own points exactly, and points the grid added between
    // two of them on the straight line joining those two (the neighbour has
    // only that line), not on the curved surface.
    let mut exact: HashMap<(u64, u64), D3> = HashMap::new();
    let mut segs: Vec<(P2, P2, D3, D3)> = Vec::new();
    for (l, l3) in scaled.iter().zip(loops) {
        if l.len() != l3.len() {
            continue;
        }
        for k in 0..l.len() {
            exact.insert((l[k][0].to_bits(), l[k][1].to_bits()), l3[k]);
            let k2 = (k + 1) % l.len();
            segs.push((l[k], l[k2], l3[k], l3[k2]));
        }
    }
    let curved = !matches!(s, Surf::Plane(_));
    let place = |p: P2| -> D3 {
        if let Some(q) = exact.get(&(p[0].to_bits(), p[1].to_bits())) {
            return *q;
        }
        if curved {
            for (a, b, a3, b3) in &segs {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let l2 = dx * dx + dy * dy;
                if l2 < 1e-24 {
                    continue;
                }
                let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2;
                if !(0.0..=1.0).contains(&t) {
                    continue;
                }
                let (ex, ey) = (a[0] + dx * t - p[0], a[1] + dy * t - p[1]);
                if ex * ex + ey * ey <= l2 * 1e-18 + 1e-24 {
                    return a3.add(b3.sub(*a3).mul(t));
                }
            }
        }
        s.from_uv([p[0] / mu, p[1] / mv])
    };
    for t in tris {
        out.push(t.map(place));
    }
}

fn bspline_surface(m: &Model, a: &[Arg], weights: Option<Vec<Vec<f64>>>, loops: &[Vec<D3>], out: &mut Vec<[D3; 3]>) -> Option<()> {
    // (name, du, dv, ((cps)), form, uclosed, vclosed, self, (umults), (vmults), (uknots), (vknots), spec)
    let du = a.get(1)?.f()? as usize;
    let dv = a.get(2)?.f()? as usize;
    let rows: Vec<Vec<[f64; 4]>> = a
        .get(3)?
        .list()
        .iter()
        .enumerate()
        .map(|(i, row)| {
            row.list()
                .iter()
                .enumerate()
                .filter_map(|(j, r)| {
                    let p = m.point(r.r()?)?;
                    let w = weights.as_ref().and_then(|w| w.get(i)?.get(j).copied()).unwrap_or(1.0);
                    Some([p.x * w, p.y * w, p.z * w, w])
                })
                .collect()
        })
        .collect();
    let uk = expand_knots(a.get(8)?.list(), a.get(10)?.list());
    let vk = expand_knots(a.get(9)?.list(), a.get(11)?.list());
    spline_face(du, dv, rows, uk, vk, loops, out)
}

/// A B-spline face: trimmed by its edge loops when their points can be
/// placed on the patch, else the whole patch.
fn spline_face(du: usize, dv: usize, rows: Vec<Vec<[f64; 4]>>, uk: Vec<f64>, vk: Vec<f64>, loops: &[Vec<D3>], out: &mut Vec<[D3; 3]>) -> Option<()> {
    if let Some(sp) = Spline::new(du, dv, rows.clone(), uk.clone(), vk.clone()) {
        let tol = sp.size * 1e-3 + 1e-4;
        let on_patch = !loops.is_empty() && loops.iter().flatten().all(|p| sp.invert(*p).1 <= tol);
        if on_patch {
            let before = out.len();
            param_face(&Surf::Spline(Box::new(sp)), loops, out);
            if out.len() > before {
                return Some(());
            }
        }
    }
    grid_bspline(du, dv, &rows, &uk, &vk, out)
}

fn grid_bspline(du: usize, dv: usize, rows: &[Vec<[f64; 4]>], uk: &[f64], vk: &[f64], out: &mut Vec<[D3; 3]>) -> Option<()> {
    let nu = rows.len();
    let nv = rows.first()?.len();
    if nu < 2 || nv < 2 || uk.len() < nu + du + 1 || vk.len() < nv + dv + 1 {
        return None;
    }
    let (u0, u1) = (uk[du], uk[nu]);
    let (v0, v1) = (vk[dv], vk[nv]);
    let (gu, gv) = ((nu * 2).clamp(4, 16), (nv * 2).clamp(4, 16));
    let mut grid = vec![vec![d3(0.0, 0.0, 0.0); gv + 1]; gu + 1];
    for (i, grow) in grid.iter_mut().enumerate() {
        let u = (u0 + (u1 - u0) * i as f64 / gu as f64).min(u1 - 1e-12 * (u1 - u0).abs().max(1e-12));
        let col: Vec<[f64; 4]> = (0..nv).map(|j| {
            let column: Vec<[f64; 4]> = rows.iter().map(|r| r[j]).collect();
            de_boor(du, uk, &column, u)
        }).collect();
        for (j, cell) in grow.iter_mut().enumerate() {
            let v = (v0 + (v1 - v0) * j as f64 / gv as f64).min(v1 - 1e-12 * (v1 - v0).abs().max(1e-12));
            let p = de_boor(dv, vk, &col, v);
            *cell = d3(p[0] / p[3], p[1] / p[3], p[2] / p[3]);
        }
    }
    for i in 0..gu {
        for j in 0..gv {
            let (a, b, c, d) = (grid[i][j], grid[i + 1][j], grid[i + 1][j + 1], grid[i][j + 1]);
            out.push([a, b, c]);
            out.push([a, c, d]);
        }
    }
    Some(())
}

fn complex_surface(m: &Model, e: &Ent, loops: &[Vec<D3>], out: &mut Vec<[D3; 3]>) -> Option<()> {
    let mut du = 0;
    let mut dv = 0;
    let mut rows: Vec<Vec<[f64; 4]>> = Vec::new();
    let mut uk = Vec::new();
    let mut vk = Vec::new();
    let mut weights: Vec<Vec<f64>> = Vec::new();
    for (name, a) in &e.parts {
        match name.as_str() {
            "B_SPLINE_SURFACE" => {
                du = a.first()?.f()? as usize;
                dv = a.get(1)?.f()? as usize;
                rows = a.get(2)?.list().iter().map(|row| row.list().iter().filter_map(|r| m.point(r.r()?)).map(|p| [p.x, p.y, p.z, 1.0]).collect()).collect();
            }
            "B_SPLINE_SURFACE_WITH_KNOTS" => {
                uk = expand_knots(a.first()?.list(), a.get(2)?.list());
                vk = expand_knots(a.get(1)?.list(), a.get(3)?.list());
            }
            "RATIONAL_B_SPLINE_SURFACE" => {
                weights = a.first()?.list().iter().map(|r| r.list().iter().filter_map(|w| w.f()).collect()).collect();
            }
            _ => {}
        }
    }
    for (i, row) in rows.iter_mut().enumerate() {
        for (j, c) in row.iter_mut().enumerate() {
            if let Some(w) = weights.get(i).and_then(|r| r.get(j)) {
                *c = [c[0] * w, c[1] * w, c[2] * w, *w];
            }
        }
    }
    spline_face(du, dv, rows, uk, vk, loops, out)
}

/// Find the colour reachable from a styling entity.
fn find_colour(m: &Model, id: usize, depth: u32) -> Option<[f32; 3]> {
    if depth > 12 {
        return None;
    }
    let e = m.ent(id)?;
    match e.name.as_str() {
        "COLOUR_RGB" => Some([e.args.get(1)?.f()? as f32, e.args.get(2)?.f()? as f32, e.args.get(3)?.f()? as f32]),
        "DRAUGHTING_PRE_DEFINED_COLOUR" => Some([0.1, 0.1, 0.1]),
        "CURVE_STYLE" => None,
        _ => {
            fn refs(a: &Arg, out: &mut Vec<usize>) {
                match a {
                    Arg::Ref(r) => out.push(*r),
                    Arg::List(l) | Arg::Typed(_, l) => l.iter().for_each(|x| refs(x, out)),
                    _ => {}
                }
            }
            let mut rs = Vec::new();
            for a in &e.args {
                refs(a, &mut rs);
            }
            rs.into_iter().find_map(|r| find_colour(m, r, depth + 1))
        }
    }
}

pub struct StepMesh {
    pub tris: Vec<([V3; 3], [f32; 3])>,
}

/// A curve of a swept surface as 3D points: circles and ellipses whole, lines
/// over the stretch the face's edges reach, B-splines sampled.
fn curve_points(m: &Model, curve: &Ent, loops: &[Vec<D3>]) -> Option<Vec<D3>> {
    Some(match curve.name.as_str() {
        "CIRCLE" | "ELLIPSE" => {
            let f = m.frame(curve.args.get(1)?.r()?)?;
            let r1 = curve.args.get(2)?.f()?;
            let r2 = if curve.name == "ELLIPSE" { curve.args.get(3)?.f()? } else { r1 };
            (0..=96).map(|i| {
                let a = TAU * i as f64 / 96.0;
                f.o.add(f.x.mul(r1 * a.cos())).add(f.y.mul(r2 * a.sin()))
            }).collect()
        }
        "LINE" => {
            let p0 = m.point(curve.args.get(1)?.r()?)?;
            let vec = m.ent(curve.args.get(2)?.r()?)?;
            let dir = m.dir(vec.args.get(1)?.r()?)?;
            // Only the stretch the face's edges reach (plus a margin).
            let ts = loops.iter().flatten().map(|p| p.sub(p0).dot(dir));
            let (t0, t1) = ts.fold((f64::MAX, f64::MIN), |(a, b), t| (a.min(t), b.max(t)));
            if t0 > t1 {
                return None;
            }
            let pad = (t1 - t0) * 0.05 + 1e-3;
            vec![p0.add(dir.mul(t0 - pad)), p0.add(dir.mul(t1 + pad))]
        }
        "B_SPLINE_CURVE_WITH_KNOTS" => bspline_curve(m, &curve.args)?,
        "" => complex_bspline(m, curve)?,
        _ => return None,
    })
}

/// SURFACE_OF_LINEAR_EXTRUSION('', curve, VECTOR('', direction, length)):
/// the curve pushed along a direction (the walls of raised lettering, for
/// example), as the curve in the plane across that direction.
fn extrusion(m: &Model, s: &Ent, loops: &[Vec<D3>]) -> Option<Surf> {
    let curve = m.curve(s.args.get(1)?.r()?)?;
    let vec = m.ent(s.args.get(2)?.r()?)?;
    let z = m.dir(vec.args.get(1)?.r()?)?;
    let pts = curve_points(m, curve, loops)?;
    if pts.len() < 2 {
        return None;
    }
    let o = pts[0];
    let x = if z.x.abs() < 0.9 { d3(1.0, 0.0, 0.0) } else { d3(0.0, 1.0, 0.0) };
    let x = x.sub(z.mul(x.dot(z))).norm();
    let y = z.cross(x);
    let closed = pts[0].sub(pts[pts.len() - 1]).len() < 1e-7;
    let mut prof: Vec<[f64; 3]> = Vec::with_capacity(pts.len());
    let mut len = 0.0;
    for p in &pts {
        let d = p.sub(o);
        let (a, b) = (d.dot(x), d.dot(y));
        if let Some(q) = prof.last() {
            len += ((a - q[0]).powi(2) + (b - q[1]).powi(2)).sqrt();
        }
        prof.push([a, b, len]);
    }
    if len <= 1e-9 {
        return None;
    }
    Some(Surf::Extrude(Frame { o, x, y, z }, Profile { pts: prof, closed }))
}

/// SURFACE_OF_REVOLUTION('', curve, AXIS1_PLACEMENT('', point, direction)):
/// its profile curve as distance from the axis and height along it.
fn revolution(m: &Model, s: &Ent, loops: &[Vec<D3>]) -> Option<Surf> {
    let curve = m.curve(s.args.get(1)?.r()?)?;
    let axis = m.ent(s.args.get(2)?.r()?)?;
    let o = m.point(axis.args.get(1)?.r()?)?;
    let z = axis.args.get(2).and_then(|a| a.r()).and_then(|r| m.dir(r)).unwrap_or(d3(0.0, 0.0, 1.0));
    let x = if z.x.abs() < 0.9 { d3(1.0, 0.0, 0.0) } else { d3(0.0, 1.0, 0.0) };
    let x = x.sub(z.mul(x.dot(z))).norm();
    let frame = Frame { o, x, y: z.cross(x), z };
    let pts = curve_points(m, curve, loops)?;
    if pts.len() < 2 {
        return None;
    }
    let closed = pts[0].sub(pts[pts.len() - 1]).len() < 1e-7;
    let mut prof = Vec::with_capacity(pts.len());
    let mut len = 0.0;
    for (i, p) in pts.iter().enumerate() {
        let d = p.sub(o);
        let h = d.dot(z);
        let r = d.sub(z.mul(h)).len();
        if i > 0 {
            let q: &[f64; 3] = &prof[i - 1];
            len += ((r - q[0]).powi(2) + (h - q[1]).powi(2)).sqrt();
        }
        prof.push([r, h, len]);
    }
    if len <= 1e-9 {
        return None;
    }
    Some(Surf::Revolve(frame, Profile { pts: prof, closed }))
}

pub fn load(path: &Path) -> Option<StepMesh> {
    let bytes = std::fs::read(path).ok()?;
    if !bytes.starts_with(b"ISO-10303-21") && find(&bytes[..bytes.len().min(200)], b"ISO-10303-21").is_none() {
        return None;
    }
    let ents = parse(&bytes);
    let m = Model { e: &ents };

    // Colours: per face, or per solid/shell for all its faces.
    let mut face_colour: HashMap<usize, [f32; 3]> = HashMap::new();
    let mut body_colour: Vec<(usize, [f32; 3])> = Vec::new();
    for e in ents.values() {
        if e.name != "STYLED_ITEM" && e.name != "OVER_RIDING_STYLED_ITEM" {
            continue;
        }
        let Some(item) = e.args.get(2).and_then(|a| a.r()) else { continue };
        let Some(col) = e.args.get(1).and_then(|a| {
            let mut c = None;
            for r in a.list() {
                if let Some(r) = r.r() {
                    c = find_colour(&m, r, 0);
                    if c.is_some() {
                        break;
                    }
                }
            }
            c
        }) else {
            continue;
        };
        match ents.get(&item).map(|x| x.name.as_str()) {
            Some("ADVANCED_FACE") | Some("FACE_SURFACE") => {
                face_colour.insert(item, col);
            }
            _ => body_colour.push((item, col)),
        }
    }
    let shell_faces = |id: usize| -> Vec<usize> {
        let mut v = Vec::new();
        let mut stack = vec![id];
        let mut seen = 0;
        while let Some(i) = stack.pop() {
            seen += 1;
            if seen > 10000 {
                break;
            }
            let Some(e) = ents.get(&i) else { continue };
            match e.name.as_str() {
                "ADVANCED_FACE" | "FACE_SURFACE" => v.push(i),
                "MANIFOLD_SOLID_BREP" | "BREP_WITH_VOIDS" => stack.extend(e.args.get(1).and_then(|a| a.r())),
                "CLOSED_SHELL" | "OPEN_SHELL" => stack.extend(e.args.get(1).map(|l| l.list().iter().filter_map(|a| a.r()).collect::<Vec<_>>()).unwrap_or_default()),
                "SHELL_BASED_SURFACE_MODEL" => stack.extend(e.args.get(1).map(|l| l.list().iter().filter_map(|a| a.r()).collect::<Vec<_>>()).unwrap_or_default()),
                _ => {}
            }
        }
        v
    };
    for (body, col) in body_colour {
        for f in shell_faces(body) {
            face_colour.entry(f).or_insert(col);
        }
    }

    // Assembly placement: which solid each face belongs to, and where each
    // solid's representation sits in the top-level assembly.
    let mut face_solid: HashMap<usize, usize> = HashMap::new();
    for (id, e) in ents.iter() {
        if matches!(e.name.as_str(), "MANIFOLD_SOLID_BREP" | "BREP_WITH_VOIDS" | "SHELL_BASED_SURFACE_MODEL") {
            for f in shell_faces(*id) {
                face_solid.insert(f, *id);
            }
        }
    }
    let placer = Placer::new(&m);
    let mut solid_xf: HashMap<usize, Vec<Xf>> = HashMap::new();
    let mm = length_unit_mm(&m, &placer, face_solid.values().copied());

    let mut tris = Vec::new();
    let mut face_ids: Vec<usize> = ents.iter().filter(|(_, e)| e.name == "ADVANCED_FACE" || e.name == "FACE_SURFACE").map(|(i, _)| *i).collect();
    face_ids.sort_unstable();
    for fid in face_ids {
        let f = &ents[&fid];
        let colour = face_colour.get(&fid).copied().unwrap_or([0.62, 0.62, 0.64]);
        let Some(bounds) = f.args.get(1) else { continue };
        let mut outer: Option<Vec<D3>> = None;
        let mut holes: Vec<Vec<D3>> = Vec::new();
        for b in bounds.list() {
            let Some(bid) = b.r() else { continue };
            let is_outer = ents.get(&bid).map(|e| e.name == "FACE_OUTER_BOUND").unwrap_or(false);
            let Some(pts) = m.loop_points(bid) else { continue };
            if pts.len() < 3 {
                continue;
            }
            if is_outer && outer.is_none() {
                outer = Some(pts);
            } else {
                holes.push(pts);
            }
        }
        // Without an explicit outer bound, take the largest loop.
        if outer.is_none() && !holes.is_empty() {
            let i = (0..holes.len())
                .max_by(|a, b| {
                    let ext = |l: &Vec<D3>| {
                        let mut mn = d3(f64::MAX, f64::MAX, f64::MAX);
                        let mut mx = d3(f64::MIN, f64::MIN, f64::MIN);
                        for p in l {
                            mn = d3(mn.x.min(p.x), mn.y.min(p.y), mn.z.min(p.z));
                            mx = d3(mx.x.max(p.x), mx.y.max(p.y), mx.z.max(p.z));
                        }
                        mx.sub(mn).len()
                    };
                    ext(&holes[*a]).partial_cmp(&ext(&holes[*b])).unwrap_or(std::cmp::Ordering::Equal)
                })
                .unwrap();
            outer = Some(holes.remove(i));
        }
        let mut loops = Vec::new();
        if let Some(o) = outer {
            loops.push(o);
        }
        loops.extend(holes);
        if loops.is_empty() {
            continue;
        }
        let mut out: Vec<[D3; 3]> = Vec::new();
        let surf = f.args.get(2).and_then(|a| a.r()).and_then(|r| ents.get(&r));
        let surf_kind = surf.and_then(|s| {
            let fr = s.args.get(1).and_then(|a| a.r()).and_then(|r| m.frame(r));
            match s.name.as_str() {
                "PLANE" => Some(Surf::Plane(fr?)),
                "CYLINDRICAL_SURFACE" => Some(Surf::Cyl(fr?, s.args.get(2)?.f()?)),
                "CONICAL_SURFACE" => Some(Surf::Cone(fr?, s.args.get(2)?.f()?, s.args.get(3)?.f()?)),
                "SPHERICAL_SURFACE" => Some(Surf::Sphere(fr?, s.args.get(2)?.f()?)),
                "TOROIDAL_SURFACE" => Some(Surf::Torus(fr?, s.args.get(2)?.f()?, s.args.get(3)?.f()?)),
                "SURFACE_OF_REVOLUTION" => revolution(&m, s, &loops),
                "SURFACE_OF_LINEAR_EXTRUSION" => extrusion(&m, s, &loops),
                _ => None,
            }
        });
        // Cone angles may be stored in degrees by some exporters.
        let surf_kind = surf_kind.map(|s| match s {
            Surf::Cone(f, r, a) if a.abs() > PI / 2.0 => Surf::Cone(f, r, a.to_radians()),
            other => other,
        });
        match (surf_kind, surf) {
            (Some(s), _) => param_face(&s, &loops, &mut out),
            (None, Some(s)) if s.name == "B_SPLINE_SURFACE_WITH_KNOTS" => {
                if bspline_surface(&m, &s.args, None, &loops, &mut out).is_none() {
                    flat_fallback(&loops, &mut out);
                }
            }
            (None, Some(s)) if s.name.is_empty() => {
                if complex_surface(&m, s, &loops, &mut out).is_none() {
                    flat_fallback(&loops, &mut out);
                }
            }
            _ => flat_fallback(&loops, &mut out),
        }
        let xfs = match face_solid.get(&fid) {
            Some(solid) => solid_xf.entry(*solid).or_insert_with(|| placer.placements(*solid)).clone(),
            None => vec![Xf::IDENTITY],
        };
        for xf in &xfs {
            for t in &out {
                tris.push((t.map(|p| {
                    let q = xf.apply(p).mul(mm);
                    v3(q.x as f32, q.y as f32, q.z as f32)
                }), colour));
            }
        }
    }
    (!tris.is_empty()).then_some(StepMesh { tris })
}

/// Millimetres per unit of a length unit entity: an SI unit (metre with a
/// prefix) or a unit based on another (an inch is 0.0254 metre).
fn unit_mm(m: &Model, id: usize, depth: u32) -> Option<f64> {
    if depth > 4 {
        return None;
    }
    let e = m.ent(id)?;
    let simple = [(e.name.clone(), e.args.clone())];
    let parts: &[(String, Vec<Arg>)] = if e.name.is_empty() { &e.parts } else { &simple };
    for (n, a) in parts {
        if n == "SI_UNIT" {
            let word = |x: Option<&Arg>| match x {
                Some(Arg::Enum(w)) => w.trim_matches('.').to_ascii_uppercase(),
                _ => String::new(),
            };
            if word(a.get(1)) != "METRE" {
                return None;
            }
            return Some(match word(a.first()).as_str() {
                "MILLI" => 1.0,
                "CENTI" => 10.0,
                "DECI" => 100.0,
                "MICRO" => 1e-3,
                "NANO" => 1e-6,
                "KILO" => 1e6,
                _ => 1000.0,
            });
        }
        if n == "CONVERSION_BASED_UNIT" {
            let mwu = m.ent(a.get(1)?.r()?)?;
            let v = mwu.args.first()?.f()?;
            return Some(v * unit_mm(m, mwu.args.get(1)?.r()?, depth + 1)?);
        }
    }
    None
}

/// Millimetres per length unit of a representation context, from its
/// GLOBAL_UNIT_ASSIGNED_CONTEXT.
fn context_mm(m: &Model, ctx: usize) -> Option<f64> {
    let e = m.ent(ctx)?;
    let units = e.parts.iter().find(|(n, _)| n == "GLOBAL_UNIT_ASSIGNED_CONTEXT").map(|(_, a)| a)?;
    for u in units.first()?.list() {
        let Some(id) = u.r() else { continue };
        let is_length = m.ent(id).map(|x| x.parts.iter().any(|(n, _)| n == "LENGTH_UNIT") || x.name == "LENGTH_UNIT").unwrap_or(false);
        if is_length {
            return unit_mm(m, id, 0);
        }
    }
    None
}

/// The length unit the model's solids are drawn in, in millimetres (1 when
/// it cannot be told). Most files use millimetres; some use inches or metres.
fn length_unit_mm(m: &Model, placer: &Placer, solids: impl Iterator<Item = usize>) -> f64 {
    let mut votes: Vec<(f64, usize)> = Vec::new();
    fn vote(votes: &mut Vec<(f64, usize)>, f: f64) {
        if f.is_finite() && f > 1e-7 && f < 1e7 {
            match votes.iter_mut().find(|(v, _)| (*v / f - 1.0).abs() < 1e-6) {
                Some((_, n)) => *n += 1,
                None => votes.push((f, 1)),
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    for solid in solids {
        for rep in placer.rep_of_item.get(&solid).map(|v| v.as_slice()).unwrap_or(&[]) {
            if seen.insert(*rep) {
                if let Some(f) = m.ent(*rep).and_then(|r| r.args.get(2)).and_then(|x| x.r()).and_then(|c| context_mm(m, c)) {
                    vote(&mut votes, f);
                }
            }
        }
    }
    if votes.is_empty() {
        // No solid says: any context with units.
        for (id, e) in m.e.iter() {
            if e.parts.iter().any(|(n, _)| n == "GLOBAL_UNIT_ASSIGNED_CONTEXT") {
                if let Some(f) = context_mm(m, *id) {
                    vote(&mut votes, f);
                }
            }
        }
    }
    votes.into_iter().max_by_key(|(_, n)| *n).map(|(f, _)| f).unwrap_or(1.0)
}

/// Rigid transform: columns are the rotated axes, plus a translation.
#[derive(Clone, Copy)]
struct Xf {
    r: [D3; 3],
    t: D3,
}

impl Xf {
    const IDENTITY: Xf = Xf { r: [D3 { x: 1.0, y: 0.0, z: 0.0 }, D3 { x: 0.0, y: 1.0, z: 0.0 }, D3 { x: 0.0, y: 0.0, z: 1.0 }], t: D3 { x: 0.0, y: 0.0, z: 0.0 } };
    fn from_frame(f: &Frame) -> Xf {
        Xf { r: [f.x, f.y, f.z], t: f.o }
    }
    fn rot(&self, p: D3) -> D3 {
        self.r[0].mul(p.x).add(self.r[1].mul(p.y)).add(self.r[2].mul(p.z))
    }
    fn apply(&self, p: D3) -> D3 {
        self.rot(p).add(self.t)
    }
    fn inverse(&self) -> Xf {
        // Transpose of the rotation.
        let r = [
            d3(self.r[0].x, self.r[1].x, self.r[2].x),
            d3(self.r[0].y, self.r[1].y, self.r[2].y),
            d3(self.r[0].z, self.r[1].z, self.r[2].z),
        ];
        let inv = Xf { r, t: d3(0.0, 0.0, 0.0) };
        Xf { r, t: inv.rot(self.t).mul(-1.0) }
    }
    /// self after other: p -> self(other(p)).
    fn then_after(&self, other: &Xf) -> Xf {
        Xf { r: [self.rot(other.r[0]), self.rot(other.r[1]), self.rot(other.r[2])], t: self.apply(other.t) }
    }
}

struct Placer {
    /// Representation that lists each item.
    rep_of_item: HashMap<usize, Vec<usize>>,
    /// Representations that share one coordinate space.
    same: HashMap<usize, Vec<usize>>,
    /// child representation -> (parent representation, child-to-parent transform)
    up: HashMap<usize, Vec<(usize, Xf)>>,
}

impl Placer {
    fn new(m: &Model) -> Placer {
        let mut rep_of_item: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut same: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut up: HashMap<usize, Vec<(usize, Xf)>> = HashMap::new();
        // Which representation is the component's (the child's) in each
        // placement, from the assembly structure: a context-dependent shape
        // representation names the placement and the assembly usage
        // (parent and child product definitions); each product definition's
        // shape has its representation. Exporters do not agree on which side
        // of the placement is the child (SolidWorks writes it second).
        // Entities in file order, so the result never depends on hashing.
        let mut ids: Vec<usize> = m.e.keys().copied().collect();
        ids.sort_unstable();
        let mut reps_of_pd: HashMap<usize, Vec<usize>> = HashMap::new();
        for id in &ids {
            let e = &m.e[id];
            if e.name == "SHAPE_DEFINITION_REPRESENTATION" {
                let pds = e.args.first().and_then(|x| x.r()).and_then(|r| m.ent(r));
                let pd = pds.and_then(|p| p.args.get(2)).and_then(|x| x.r());
                if let (Some(pd), Some(rep)) = (pd, e.args.get(1).and_then(|x| x.r())) {
                    reps_of_pd.entry(pd).or_default().push(rep);
                }
            }
        }
        let mut child_of_rel: HashMap<usize, Vec<usize>> = HashMap::new();
        for id in &ids {
            let e = &m.e[id];
            if e.name == "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION" {
                let rel = e.args.first().and_then(|x| x.r());
                let nauo = e.args.get(1).and_then(|x| x.r()).and_then(|r| m.ent(r)).and_then(|p| p.args.get(2)).and_then(|x| x.r()).and_then(|r| m.ent(r));
                let child_pd = nauo.filter(|n| n.name.ends_with("ASSEMBLY_USAGE_OCCURRENCE")).and_then(|n| n.args.get(4)).and_then(|x| x.r());
                if let (Some(rel), Some(reps)) = (rel, child_pd.and_then(|pd| reps_of_pd.get(&pd))) {
                    child_of_rel.insert(rel, reps.clone());
                }
            }
        }
        for id in &ids {
            let (id, e) = (id, &m.e[id]);
            if e.name.ends_with("SHAPE_REPRESENTATION") && e.name != "SHAPE_DEFINITION_REPRESENTATION" {
                for it in e.args.get(1).map(|a| a.list()).unwrap_or(&[]) {
                    if let Some(r) = it.r() {
                        rep_of_item.entry(r).or_default().push(*id);
                    }
                }
            }
            if e.name == "SHAPE_REPRESENTATION_RELATIONSHIP" || e.name == "REPRESENTATION_RELATIONSHIP" {
                if let (Some(a), Some(b)) = (e.args.get(2).and_then(|x| x.r()), e.args.get(3).and_then(|x| x.r())) {
                    same.entry(a).or_default().push(b);
                    same.entry(b).or_default().push(a);
                }
            }
        }
        // Whether representation `a` shares its space with `b`.
        let linked = |a: usize, b: usize| -> bool {
            let (mut seen, mut todo) = (vec![a], vec![a]);
            while let Some(r) = todo.pop() {
                if r == b {
                    return true;
                }
                for n in same.get(&r).map(|v| v.as_slice()).unwrap_or(&[]) {
                    if !seen.contains(n) && seen.len() < 64 {
                        seen.push(*n);
                        todo.push(*n);
                    }
                }
            }
            false
        };
        for id in &ids {
            let (id, e) = (id, &m.e[id]);
            if e.name.is_empty() {
                let rel = e.parts.iter().find(|(n, _)| n == "REPRESENTATION_RELATIONSHIP");
                let wt = e.parts.iter().find(|(n, _)| n == "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION");
                if let (Some((_, ra)), Some((_, ta))) = (rel, wt) {
                    let child = ra.get(2).and_then(|x| x.r());
                    let parent = ra.get(3).and_then(|x| x.r());
                    let idt = ta.first().and_then(|x| x.r()).and_then(|r| m.ent(r));
                    if let (Some(c), Some(p), Some(idt)) = (child, parent, idt) {
                        // Usually the child is the first representation and the
                        // first transformation item sits in it; swapped when the
                        // assembly says the second one is the child.
                        let swapped = child_of_rel.get(id).map(|ks| !ks.iter().any(|&k| linked(k, c)) && ks.iter().any(|&k| linked(k, p))).unwrap_or(false);
                        let (c, p) = if swapped { (p, c) } else { (c, p) };
                        let f1 = idt.args.get(2).and_then(|x| x.r()).and_then(|r| m.frame(r));
                        let f2 = idt.args.get(3).and_then(|x| x.r()).and_then(|r| m.frame(r));
                        let t1 = f1.map(|f| Xf::from_frame(&f)).unwrap_or(Xf::IDENTITY);
                        let t2 = f2.map(|f| Xf::from_frame(&f)).unwrap_or(Xf::IDENTITY);
                        let (in_child, in_parent) = if swapped { (t2, t1) } else { (t1, t2) };
                        up.entry(c).or_default().push((p, in_parent.then_after(&in_child.inverse())));
                    }
                }
            }
        }
        Placer { rep_of_item, same, up }
    }

    /// Where representation `rep` sits in the top-level assembly: one
    /// transform per instance; None when it is not placed in any assembly.
    fn placed(&self, rep: usize, depth: u32) -> Option<Vec<Xf>> {
        if depth > 16 {
            return None;
        }
        // All representations in the same space as `rep`.
        let mut class = vec![rep];
        let mut i = 0;
        while i < class.len() {
            if let Some(v) = self.same.get(&class[i]) {
                for r in v {
                    if !class.contains(r) {
                        class.push(*r);
                    }
                }
            }
            i += 1;
            if class.len() > 64 {
                break;
            }
        }
        let mut out = Vec::new();
        for r in &class {
            for (parent, t) in self.up.get(r).map(|v| v.as_slice()).unwrap_or(&[]) {
                let above = self.placed(*parent, depth + 1).unwrap_or_else(|| vec![Xf::IDENTITY]);
                for p in above {
                    out.push(p.then_after(t));
                    if out.len() > 256 {
                        return Some(out);
                    }
                }
            }
        }
        (!out.is_empty()).then_some(out)
    }

    /// Where a solid is drawn. A solid can be listed in several
    /// representations (its part's shape, and also, say, a "shape aspect"
    /// used only for properties); the one placed in the assembly counts.
    fn placements(&self, solid: usize) -> Vec<Xf> {
        let mut reps = self.rep_of_item.get(&solid).cloned().unwrap_or_default();
        reps.sort_unstable();
        reps.iter().find_map(|&r| self.placed(r, 0)).unwrap_or_else(|| vec![Xf::IDENTITY])
    }
}




