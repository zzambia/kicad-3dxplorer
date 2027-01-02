//! KiCad board model (.kicad_pcb, KiCad 5 to 9) and its parser.
//! Coordinates are millimetres in KiCad's convention: x right, y down.

use crate::font;
use crate::sexpr::{self, Sx};

pub type P = (f64, f64);

#[derive(Clone, Debug)]
pub enum Prim {
    Line { a: P, b: P, w: f64 },
    Path { pts: Vec<P>, w: f64 },
    Circle { c: P, r: f64, w: f64, filled: bool },
    Poly { pts: Vec<P>, w: f64, filled: bool },
}

impl Prim {
    fn map(&self, f: &impl Fn(P) -> P) -> Prim {
        match self {
            Prim::Line { a, b, w } => Prim::Line { a: f(*a), b: f(*b), w: *w },
            Prim::Path { pts, w } => Prim::Path { pts: pts.iter().map(|p| f(*p)).collect(), w: *w },
            Prim::Circle { c, r, w, filled } => Prim::Circle { c: f(*c), r: *r, w: *w, filled: *filled },
            Prim::Poly { pts, w, filled } => Prim::Poly { pts: pts.iter().map(|p| f(*p)).collect(), w: *w, filled: *filled },
        }
    }

    fn extend_bbox(&self, bb: &mut BBox) {
        match self {
            Prim::Line { a, b, .. } => {
                bb.add(*a);
                bb.add(*b);
            }
            Prim::Path { pts, .. } | Prim::Poly { pts, .. } => pts.iter().for_each(|p| bb.add(*p)),
            Prim::Circle { c, r, .. } => {
                bb.add((c.0 - r, c.1 - r));
                bb.add((c.0 + r, c.1 + r));
            }
        }
    }

    /// The prim as one polyline (closed shapes are closed loops).
    fn polyline(&self) -> (Vec<P>, bool) {
        match self {
            Prim::Line { a, b, .. } => (vec![*a, *b], false),
            Prim::Path { pts, .. } => (pts.clone(), false),
            Prim::Poly { pts, .. } => (pts.clone(), true),
            Prim::Circle { c, r, .. } => (circle_pts(*c, *r, 64), true),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Drawing {
    pub layer: String,
    pub prim: Prim,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BBox {
    pub min: P,
    pub max: P,
    pub valid: bool,
}

impl BBox {
    pub fn add(&mut self, p: P) {
        if !self.valid {
            self.min = p;
            self.max = p;
            self.valid = true;
        } else {
            self.min = (self.min.0.min(p.0), self.min.1.min(p.1));
            self.max = (self.max.0.max(p.0), self.max.1.max(p.1));
        }
    }
    pub fn w(&self) -> f64 {
        self.max.0 - self.min.0
    }
    pub fn h(&self) -> f64 {
        self.max.1 - self.min.1
    }
    pub fn center(&self) -> P {
        ((self.min.0 + self.max.0) / 2.0, (self.min.1 + self.max.1) / 2.0)
    }
}

#[derive(Clone, Debug)]
pub enum PadShape {
    Rect,
    RoundRect(f64),
    Circle,
    Oval,
    Custom(Vec<Vec<P>>),
}

#[derive(Clone, Debug)]
pub struct Pad {
    pub number: String,
    pub pos: P,
    pub angle: f64,
    pub size: (f64, f64),
    pub shape: PadShape,
    pub layers: Vec<String>,
    /// Drill size (w, h); equal for round holes.
    pub drill: Option<(f64, f64)>,
    pub plated: bool,
    /// Net (index into `Board::nets`; 0 = no net).
    pub net: u32,
}

impl Pad {
    pub fn on(&self, layer: &str) -> bool {
        self.layers.iter().any(|l| l == layer)
    }

    /// Copper outline(s) in board coordinates.
    pub fn outlines(&self) -> Vec<Vec<P>> {
        let (w, h) = self.size;
        let local: Vec<Vec<P>> = match &self.shape {
            PadShape::Rect => vec![rect_pts(w, h)],
            PadShape::Circle => vec![circle_pts((0.0, 0.0), w / 2.0, 32)],
            PadShape::Oval => vec![stadium_pts(w, h)],
            PadShape::RoundRect(ratio) => vec![roundrect_pts(w, h, ratio * w.min(h))],
            PadShape::Custom(polys) => {
                let mut v = polys.clone();
                v.push(rect_pts(w, h));
                v
            }
        };
        let xf = Xf { pos: self.pos, angle: self.angle };
        local.into_iter().map(|p| p.into_iter().map(|q| xf.apply(q)).collect()).collect()
    }

    /// Hole as a capsule (a, b, radius) in board coordinates.
    pub fn hole(&self) -> Option<(P, P, f64)> {
        let (dw, dh) = self.drill?;
        if dw <= 0.0 {
            return None;
        }
        let xf = Xf { pos: self.pos, angle: self.angle };
        if (dw - dh).abs() < 1e-6 {
            return Some((self.pos, self.pos, dw / 2.0));
        }
        let (a, b, r) = if dw > dh {
            let d = (dw - dh) / 2.0;
            ((-d, 0.0), (d, 0.0), dh / 2.0)
        } else {
            let d = (dh - dw) / 2.0;
            ((0.0, -d), (0.0, d), dw / 2.0)
        };
        Some((xf.apply(a), xf.apply(b), r))
    }
}

#[derive(Clone, Debug)]
pub struct Model3d {
    pub path: String,
    pub offset: [f64; 3],
    pub scale: [f64; 3],
    pub rotate: [f64; 3],
}

#[derive(Clone, Debug)]
pub struct Footprint {
    pub lib: String,
    pub reference: String,
    pub value: String,
    pub pos: P,
    pub angle: f64,
    pub back: bool,
    pub pads: Vec<Pad>,
    pub models: Vec<Model3d>,
    /// 3D models the designer hid: the part is meant to show no body.
    pub hidden_models: usize,
    /// Body rectangle in footprint-local coordinates (min, max).
    pub body: Option<(P, P)>,
    pub through_hole: bool,
    pub board_only: bool,
    /// Marked "do not populate": not fitted, so not soldered either.
    pub dnp: bool,
}

impl Footprint {
    pub fn xf(&self) -> Xf {
        Xf { pos: self.pos, angle: self.angle }
    }
    pub fn side_name(&self) -> String {
        crate::t!(if self.back { "side-bottom" } else { "side-top" })
    }
}

#[derive(Clone, Debug)]
pub struct Via {
    pub pos: P,
    pub size: f64,
    pub drill: f64,
    pub net: u32,
    /// First and last copper layer it joins (both outer layers for a through via).
    pub layers: (String, String),
}

/// A copper track: a straight segment or an arc (as a polyline).
#[derive(Clone, Debug)]
pub struct Track {
    pub layer: String,
    pub pts: Vec<P>,
    pub width: f64,
    pub net: u32,
}

/// What a layer of the stackup is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerKind {
    Silk,
    Paste,
    Mask,
    Copper,
    Dielectric,
}

/// One layer of the board's stackup, top to bottom.
#[derive(Clone, Debug)]
pub struct StackLayer {
    /// KiCad name: "F.Cu", "In1.Cu", "dielectric 1", "F.Mask"…
    pub name: String,
    pub kind: LayerKind,
    /// Millimetres (0 when the stackup does not say).
    pub thickness: f64,
    /// "FR4", "prepreg", "core"… (empty when unknown).
    pub material: String,
    /// The colour name in the stackup ("Green", "FR4 natural"…), if any.
    pub color: String,
    /// The name the designer gave the layer ("GND1"), if any.
    pub label: String,
}

#[derive(Clone, Debug, Default)]
pub struct Board {
    pub name: String,
    pub path: Option<std::path::PathBuf>,
    pub title: String,
    /// Title block fields from the board file.
    pub rev: String,
    pub date: String,
    pub company: String,
    pub comments: Vec<String>,
    pub thickness: f64,
    pub copper_layers: usize,
    pub drawings: Vec<Drawing>,
    pub outline: Vec<Vec<P>>,
    pub footprints: Vec<Footprint>,
    pub vias: Vec<Via>,
    pub zones: Vec<(String, Vec<P>)>,
    /// Net of each zone fill in `zones`.
    pub zone_nets: Vec<u32>,
    pub track_count: usize,
    /// Copper tracks with their nets.
    pub tracks: Vec<Track>,
    /// Net names; index 0 is "no net".
    pub nets: Vec<String>,
    /// Copper layers, top to bottom.
    pub copper_names: Vec<String>,
    /// The layer stack, top to bottom (from the board's stackup, or a plain
    /// one made from its copper layers and thickness).
    pub stackup: Vec<StackLayer>,
    net_ids: std::collections::HashMap<String, u32>,
    net_nums: std::collections::HashMap<i64, u32>,
    pub bbox: BBox,
    pub outline_estimated: bool,
}

impl Board {
    fn intern_net(&mut self, name: &str) -> u32 {
        if name.is_empty() {
            return 0;
        }
        if self.nets.is_empty() {
            self.nets.push(String::new());
        }
        if let Some(&i) = self.net_ids.get(name) {
            return i;
        }
        let i = self.nets.len() as u32;
        self.nets.push(name.to_string());
        self.net_ids.insert(name.to_string(), i);
        i
    }

    /// The net of an item: `(net 3)` and `(net 3 "GND")` (KiCad 5 to 9, with
    /// the board's net table) or `(net "GND")` (KiCad 10).
    fn net_of(&mut self, n: &Sx) -> u32 {
        let Some(net) = n.child("net") else { return 0 };
        let (a0, a1) = (net.arg(0), net.arg(1));
        match (a0.and_then(|v| v.parse::<i64>().ok()), a1) {
            (Some(num), Some(name)) => {
                let i = self.intern_net(name);
                self.net_nums.entry(num).or_insert(i);
                i
            }
            (Some(num), None) => self.net_nums.get(&num).copied().unwrap_or(0),
            (None, _) => a0.map(|name| self.intern_net(name)).unwrap_or(0),
        }
    }

    /// Index of a copper layer in `copper_names` (top = 0).
    pub fn copper_index(&self, layer: &str) -> Option<usize> {
        self.copper_names.iter().position(|l| l == layer)
    }
}

/// A 2D placement: rotation in degrees (counter-clockwise as seen on screen)
/// followed by a translation, in KiCad's y-down coordinates.
#[derive(Clone, Copy, Debug)]
pub struct Xf {
    pub pos: P,
    pub angle: f64,
}

impl Xf {
    pub const IDENTITY: Xf = Xf { pos: (0.0, 0.0), angle: 0.0 };
    pub fn apply(&self, p: P) -> P {
        let (s, c) = self.angle.to_radians().sin_cos();
        (p.0 * c + p.1 * s + self.pos.0, -p.0 * s + p.1 * c + self.pos.1)
    }
}

pub fn rect_pts(w: f64, h: f64) -> Vec<P> {
    let (x, y) = (w / 2.0, h / 2.0);
    vec![(-x, -y), (x, -y), (x, y), (-x, y)]
}

pub fn circle_pts(c: P, r: f64, n: usize) -> Vec<P> {
    (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            (c.0 + r * a.cos(), c.1 + r * a.sin())
        })
        .collect()
}

fn arc_around(c: P, r: f64, a0: f64, a1: f64, out: &mut Vec<P>) {
    let n = (((a1 - a0).abs() / 0.2).ceil() as usize).max(2);
    for i in 0..=n {
        let a = a0 + (a1 - a0) * i as f64 / n as f64;
        out.push((c.0 + r * a.cos(), c.1 + r * a.sin()));
    }
}

pub fn roundrect_pts(w: f64, h: f64, r: f64) -> Vec<P> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r < 1e-6 {
        return rect_pts(w, h);
    }
    let (x, y) = (w / 2.0 - r, h / 2.0 - r);
    use std::f64::consts::{FRAC_PI_2, PI};
    let mut v = Vec::new();
    arc_around((x, y), r, 0.0, FRAC_PI_2, &mut v);
    arc_around((-x, y), r, FRAC_PI_2, PI, &mut v);
    arc_around((-x, -y), r, PI, PI + FRAC_PI_2, &mut v);
    arc_around((x, -y), r, PI + FRAC_PI_2, 2.0 * PI, &mut v);
    v
}

pub fn stadium_pts(w: f64, h: f64) -> Vec<P> {
    roundrect_pts(w, h, w.min(h) / 2.0)
}

/// Points of an arc through three points.
pub fn arc3(s: P, m: P, e: P) -> Vec<P> {
    let (ax, ay, bx, by, cx, cy) = (s.0, s.1, m.0, m.1, e.0, e.1);
    let d = 2.0 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by));
    if d.abs() < 1e-12 {
        return vec![s, e];
    }
    let ux = ((ax * ax + ay * ay) * (by - cy) + (bx * bx + by * by) * (cy - ay) + (cx * cx + cy * cy) * (ay - by)) / d;
    let uy = ((ax * ax + ay * ay) * (cx - bx) + (bx * bx + by * by) * (ax - cx) + (cx * cx + cy * cy) * (bx - ax)) / d;
    let r = ((ax - ux).powi(2) + (ay - uy).powi(2)).sqrt();
    let tau = std::f64::consts::TAU;
    let a0 = (ay - uy).atan2(ax - ux);
    let mut am = (by - uy).atan2(bx - ux);
    let mut a1 = (cy - uy).atan2(cx - ux);
    // Unwrap so that a0 -> am -> a1 is monotonic.
    while am < a0 {
        am += tau;
    }
    while a1 < a0 {
        a1 += tau;
    }
    if a1 < am {
        // Goes the other way.
        a1 -= tau;
    }
    let mut out = Vec::new();
    arc_around((ux, uy), r, a0, a1, &mut out);
    if let Some(f) = out.first_mut() {
        *f = s;
    }
    if let Some(l) = out.last_mut() {
        *l = e;
    }
    out
}

/// Old-style arc: center, start point and sweep angle in degrees.
fn arc_center(c: P, start: P, angle: f64) -> Vec<P> {
    let r = ((start.0 - c.0).powi(2) + (start.1 - c.1).powi(2)).sqrt();
    let a0 = (start.1 - c.1).atan2(start.0 - c.0);
    let mut out = Vec::new();
    arc_around(c, r, a0, a0 + angle.to_radians(), &mut out);
    out
}

fn normalize_layer(l: &str) -> String {
    match l {
        "F.Silkscreen" => "F.SilkS".into(),
        "B.Silkscreen" => "B.SilkS".into(),
        "F.Courtyard" => "F.CrtYd".into(),
        "B.Courtyard" => "B.CrtYd".into(),
        other => other.to_string(),
    }
}

fn expand_layers(names: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for n in names {
        match *n {
            "*.Cu" | "F&B.Cu" => {
                out.push("F.Cu".to_string());
                out.push("B.Cu".to_string());
            }
            "*.Mask" | "F&B.Mask" => {
                out.push("F.Mask".to_string());
                out.push("B.Mask".to_string());
            }
            "*.Paste" => {
                out.push("F.Paste".to_string());
                out.push("B.Paste".to_string());
            }
            "*.SilkS" => {
                out.push("F.SilkS".to_string());
                out.push("B.SilkS".to_string());
            }
            other => out.push(normalize_layer(other)),
        }
    }
    out
}

fn stroke_width(n: &Sx) -> f64 {
    n.child_f("width")
        .or_else(|| n.child("stroke").and_then(|s| s.child_f("width")))
        .unwrap_or(0.12)
}

fn fill_of(n: &Sx, default: bool) -> bool {
    match n.child("fill") {
        Some(f) => match f.arg(0) {
            Some("none") | Some("no") => false,
            Some(_) => true,
            None => f.child("type").and_then(|t| t.arg(0)).map(|t| t != "none").unwrap_or(default),
        },
        None => default,
    }
}

fn parse_pts(n: &Sx) -> Vec<P> {
    let mut out = Vec::new();
    if let Some(pts) = n.child("pts") {
        for c in pts.items().iter().skip(1) {
            if c.is("xy") {
                if let (Some(x), Some(y)) = (c.f(0), c.f(1)) {
                    out.push((x, y));
                }
            } else if c.is("arc") {
                if let (Some(s), Some(m), Some(e)) = (c.child_xy("start"), c.child_xy("mid"), c.child_xy("end")) {
                    out.extend(arc3(s, m, e));
                }
            }
        }
    }
    out
}

fn layer_of(n: &Sx) -> String {
    normalize_layer(n.child_str("layer").unwrap_or(""))
}

/// Parse a graphic item (gr_* or fp_*) in its own coordinates.
fn parse_graphic(n: &Sx) -> Option<Prim> {
    let kind = n.name()?;
    let kind = kind.trim_start_matches("gr_").trim_start_matches("fp_");
    let w = stroke_width(n);
    Some(match kind {
        "line" => Prim::Line { a: n.child_xy("start")?, b: n.child_xy("end")?, w },
        "rect" => {
            let (a, b) = (n.child_xy("start")?, n.child_xy("end")?);
            Prim::Poly { pts: vec![a, (b.0, a.1), b, (a.0, b.1)], w, filled: fill_of(n, false) }
        }
        "circle" => {
            let c = n.child_xy("center")?;
            let e = n.child_xy("end")?;
            let r = ((e.0 - c.0).powi(2) + (e.1 - c.1).powi(2)).sqrt();
            Prim::Circle { c, r, w, filled: fill_of(n, false) }
        }
        "arc" => {
            let s = n.child_xy("start")?;
            let e = n.child_xy("end")?;
            let pts = if let Some(m) = n.child_xy("mid") {
                arc3(s, m, e)
            } else {
                arc_center(s, e, n.child_f("angle").unwrap_or(90.0))
            };
            Prim::Path { pts, w }
        }
        "poly" => {
            let pts = parse_pts(n);
            if pts.len() < 2 {
                return None;
            }
            Prim::Poly { pts, w, filled: fill_of(n, true) }
        }
        "curve" => {
            let pts = parse_pts(n);
            if pts.len() < 2 {
                return None;
            }
            Prim::Path { pts: bezier(&pts), w }
        }
        _ => return None,
    })
}

fn bezier(c: &[P]) -> Vec<P> {
    if c.len() != 4 {
        return c.to_vec();
    }
    (0..=16)
        .map(|i| {
            let t = i as f64 / 16.0;
            let u = 1.0 - t;
            let b = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            (
                b[0] * c[0].0 + b[1] * c[1].0 + b[2] * c[2].0 + b[3] * c[3].0,
                b[0] * c[0].1 + b[1] * c[1].1 + b[2] * c[2].1 + b[3] * c[3].1,
            )
        })
        .collect()
}

fn is_hidden(n: &Sx) -> bool {
    if n.has_atom("hide") {
        return true;
    }
    if let Some(h) = n.child("hide") {
        return h.arg(0) != Some("no");
    }
    if let Some(e) = n.child("effects") {
        if e.has_atom("hide") {
            return true;
        }
        if let Some(h) = e.child("hide") {
            return h.arg(0) != Some("no");
        }
    }
    false
}

/// Turn a text item into stroked paths in board coordinates.
fn text_drawings(text: &str, n: &Sx, place: Xf, layer: &str, out: &mut Vec<Drawing>) {
    if text.trim().is_empty() || is_hidden(n) {
        return;
    }
    let at = n.child("at");
    let local = at.and_then(|a| Some((a.f(0)?, a.f(1)?))).unwrap_or((0.0, 0.0));
    let mut angle = at.and_then(|a| a.f(2)).unwrap_or(0.0);
    let pos = place.apply(local);
    let effects = n.child("effects");
    let font = effects.and_then(|e| e.child("font"));
    let size = font.and_then(|f| f.child("size"));
    let (h, w) = size.and_then(|s| Some((s.f(0)?, s.f(1)?))).unwrap_or((1.0, 1.0));
    let thick = font.and_then(|f| f.child_f("thickness")).unwrap_or(h * 0.15);
    let justify = effects.and_then(|e| e.child("justify"));
    let has = |k: &str| justify.map(|j| j.has_atom(k)).unwrap_or(false);
    let st = font::TextStyle {
        height: h,
        width: w,
        halign: if has("left") { -1 } else if has("right") { 1 } else { 0 },
        valign: if has("top") { -1 } else if has("bottom") { 1 } else { 0 },
        mirror: has("mirror"),
    };
    // Keep text readable, as KiCad does.
    while angle > 90.0 + 1e-6 {
        angle -= 180.0;
    }
    while angle <= -90.0 + 1e-6 {
        angle += 180.0;
    }
    let xf = Xf { pos, angle };
    for pl in font::layout(text, &st) {
        out.push(Drawing {
            layer: layer.to_string(),
            prim: Prim::Path { pts: pl.into_iter().map(|p| xf.apply(p)).collect(), w: thick },
        });
    }
}

fn xyz(n: Option<&Sx>, default: f64) -> [f64; 3] {
    let Some(x) = n.and_then(|n| n.child("xyz")) else {
        return [default; 3];
    };
    [x.f(0).unwrap_or(default), x.f(1).unwrap_or(default), x.f(2).unwrap_or(default)]
}

fn parse_pad(n: &Sx, place: Xf, board: &mut Board) -> Option<Pad> {
    let number = n.arg(0).unwrap_or("").to_string();
    let kind = n.arg(1).unwrap_or("smd");
    let shape_name = n.arg(2).unwrap_or("rect");
    let at = n.child("at")?;
    let local = (at.f(0)?, at.f(1)?);
    let angle = at.f(2).unwrap_or(0.0);
    let size = n.child("size").and_then(|s| Some((s.f(0)?, s.f(1).unwrap_or(s.f(0)?)))).unwrap_or((1.0, 1.0));
    let layers: Vec<&str> = n
        .child("layers")
        .map(|l| l.items().iter().skip(1).filter_map(|a| a.atom()).collect())
        .unwrap_or_default();
    let drill = n.child("drill").and_then(|d| {
        if d.arg(0) == Some("oval") {
            Some((d.f(1)?, d.f(2).or(d.f(1))?))
        } else {
            let v = d.f(0)?;
            Some((v, d.f(1).unwrap_or(v)))
        }
    });
    let shape = match shape_name {
        "circle" => PadShape::Circle,
        "oval" => PadShape::Oval,
        "roundrect" => PadShape::RoundRect(n.child_f("roundrect_rratio").unwrap_or(0.25)),
        "custom" => {
            let mut polys = Vec::new();
            if let Some(prims) = n.child("primitives") {
                for p in prims.items().iter().skip(1) {
                    match parse_graphic(p) {
                        Some(Prim::Poly { pts, .. }) => polys.push(pts),
                        Some(Prim::Circle { c, r, w, .. }) => polys.push(circle_pts(c, r + w / 2.0, 24)),
                        _ => {}
                    }
                }
            }
            let anchor = n.child("options").and_then(|o| o.child_str("anchor")).unwrap_or("rect");
            if anchor == "circle" {
                polys.push(circle_pts((0.0, 0.0), size.0 / 2.0, 24));
            }
            PadShape::Custom(polys)
        }
        _ => PadShape::Rect,
    };
    Some(Pad {
        number,
        pos: place.apply(local),
        angle,
        size,
        shape,
        layers: expand_layers(&layers),
        drill: if kind == "smd" || kind == "connect" { None } else { drill },
        plated: kind == "thru_hole",
        net: board.net_of(n),
    })
}

fn parse_footprint(n: &Sx, board: &mut Board) {
    let lib = n.arg(0).unwrap_or("").to_string();
    let at = n.child("at");
    let pos = at.and_then(|a| Some((a.f(0)?, a.f(1)?))).unwrap_or((0.0, 0.0));
    let angle = at.and_then(|a| a.f(2)).unwrap_or(0.0);
    let back = layer_of(n).starts_with("B.");
    let place = Xf { pos, angle };
    let mut fp = Footprint {
        lib,
        reference: String::new(),
        value: String::new(),
        pos,
        angle,
        back,
        pads: Vec::new(),
        models: Vec::new(),
        hidden_models: 0,
        body: None,
        through_hole: false,
        board_only: false,
        dnp: false,
    };
    let mut fab = BBox::default();
    let mut crt = BBox::default();
    let mut texts: Vec<(String, &Sx)> = Vec::new();
    for c in n.items().iter().skip(1) {
        let Some(name) = c.name() else { continue };
        match name {
            "fp_line" | "fp_rect" | "fp_circle" | "fp_arc" | "fp_poly" | "fp_curve" => {
                if let Some(prim) = parse_graphic(c) {
                    let layer = layer_of(c);
                    if layer.ends_with(".Fab") {
                        prim.extend_bbox(&mut fab);
                    } else if layer.ends_with(".CrtYd") {
                        prim.extend_bbox(&mut crt);
                    }
                    board.drawings.push(Drawing { layer, prim: prim.map(&|p| place.apply(p)) });
                }
            }
            "fp_text" => {
                let kind = c.arg(0).unwrap_or("");
                let text = c.arg(1).unwrap_or("").to_string();
                match kind {
                    "reference" => fp.reference = text.clone(),
                    "value" => fp.value = text.clone(),
                    _ => {}
                }
                texts.push((text, c));
            }
            "property" => {
                let key = c.arg(0).unwrap_or("");
                let text = c.arg(1).unwrap_or("").to_string();
                match key {
                    "Reference" => fp.reference = text.clone(),
                    "Value" => fp.value = text.clone(),
                    _ => {}
                }
                if key == "Reference" || key == "Value" || c.child("layer").is_some() {
                    texts.push((text, c));
                }
            }
            "pad" => {
                if let Some(p) = parse_pad(c, place, board) {
                    fp.pads.push(p);
                }
            }
            "model" => {
                if is_hidden(c) {
                    fp.hidden_models += 1;
                    continue;
                }
                let mut offset = xyz(c.child("offset"), 0.0);
                if c.child("offset").is_none() {
                    // KiCad 5 stored the offset in inches under `at`.
                    let o = xyz(c.child("at"), 0.0);
                    offset = [o[0] * 25.4, o[1] * 25.4, o[2] * 25.4];
                }
                fp.models.push(Model3d {
                    path: c.arg(0).unwrap_or("").to_string(),
                    offset,
                    scale: xyz(c.child("scale"), 1.0),
                    rotate: xyz(c.child("rotate"), 0.0),
                });
            }
            "attr" => {
                fp.through_hole |= c.has_atom("through_hole");
                fp.board_only |= c.has_atom("board_only") || c.has_atom("virtual");
                fp.dnp |= c.has_atom("dnp");
            }
            _ => {}
        }
    }
    for (text, node) in texts {
        let layer = layer_of(node);
        if !layer.ends_with(".SilkS") {
            continue;
        }
        let t = text.replace("${REFERENCE}", &fp.reference).replace("${VALUE}", &fp.value);
        text_drawings(&t, node, place, &layer, &mut board.drawings);
    }
    if !fp.through_hole {
        fp.through_hole = fp.pads.iter().any(|p| p.drill.is_some() && p.plated);
    }
    // The fabrication outline, if it really is one: some libraries only put a
    // pin-1 dot there, which would make a needle-thin stand-in body.
    fp.body = if fab.valid && fab.w() > 0.25 && fab.h() > 0.25 {
        Some((fab.min, fab.max))
    } else if crt.valid && crt.w() > 0.6 && crt.h() > 0.6 {
        Some(((crt.min.0 + 0.25, crt.min.1 + 0.25), (crt.max.0 - 0.25, crt.max.1 - 0.25)))
    } else {
        let mut bb = BBox::default();
        let inv = Xf { pos: (0.0, 0.0), angle: -angle };
        for p in &fp.pads {
            let l = inv.apply((p.pos.0 - pos.0, p.pos.1 - pos.1));
            bb.add((l.0 - p.size.0 / 2.0, l.1 - p.size.1 / 2.0));
            bb.add((l.0 + p.size.0 / 2.0, l.1 + p.size.1 / 2.0));
        }
        bb.valid.then(|| (bb.min, bb.max))
    };
    board.footprints.push(fp);
}

/// Chain the Edge.Cuts pieces into closed loops.
fn build_outline(edges: &[Prim]) -> Vec<Vec<P>> {
    let mut loops = Vec::new();
    let mut open: Vec<Vec<P>> = Vec::new();
    for e in edges {
        let (pts, closed) = e.polyline();
        if pts.len() < 2 {
            continue;
        }
        if closed {
            loops.push(pts);
        } else {
            open.push(pts);
        }
    }
    let close = |a: P, b: P| (a.0 - b.0).abs() < 0.02 && (a.1 - b.1).abs() < 0.02;
    while let Some(mut chain) = open.pop() {
        loop {
            let end = *chain.last().unwrap();
            let start = chain[0];
            if chain.len() > 2 && close(start, end) {
                break;
            }
            let mut found = None;
            for (i, seg) in open.iter().enumerate() {
                if close(seg[0], end) {
                    found = Some((i, false));
                    break;
                }
                if close(*seg.last().unwrap(), end) {
                    found = Some((i, true));
                    break;
                }
            }
            match found {
                Some((i, rev)) => {
                    let mut seg = open.remove(i);
                    if rev {
                        seg.reverse();
                    }
                    chain.extend(seg.into_iter().skip(1));
                }
                None => break,
            }
        }
        if chain.len() >= 3 {
            loops.push(chain);
        }
    }
    loops
}

/// The board's layer stack, top to bottom: the stackup in the board's setup
/// when there is one, else silkscreen, mask, copper layers with equal
/// dielectrics between them (the board thickness shared out), mask, silkscreen.
fn read_stackup(root: &Sx, labels: &std::collections::HashMap<String, String>, board: &Board) -> Vec<StackLayer> {
    let kind_of = |name: &str, ty: &str| -> LayerKind {
        let ty = ty.to_ascii_lowercase();
        if name.ends_with(".Cu") || ty == "copper" {
            LayerKind::Copper
        } else if name.ends_with(".SilkS") || ty.contains("silk") {
            LayerKind::Silk
        } else if name.ends_with(".Paste") || ty.contains("paste") {
            LayerKind::Paste
        } else if name.ends_with(".Mask") || ty.contains("mask") {
            LayerKind::Mask
        } else {
            LayerKind::Dielectric
        }
    };
    let mut out = Vec::new();
    if let Some(st) = root.child("setup").and_then(|s| s.child("stackup")) {
        for l in st.children("layer") {
            let Some(name) = l.arg(0).map(normalize_layer) else { continue };
            let ty = l.child_str("type").unwrap_or("");
            let kind = kind_of(&name, ty);
            let material = l.child_str("material").map(|m| m.to_string()).unwrap_or_else(|| if kind == LayerKind::Dielectric { ty.to_string() } else { String::new() });
            out.push(StackLayer {
                label: labels.get(&name).cloned().unwrap_or_default(),
                thickness: l.child_f("thickness").unwrap_or(0.0),
                color: l.child_str("color").unwrap_or("").to_string(),
                material: if kind == LayerKind::Dielectric && !ty.is_empty() && material != ty { format!("{ty}, {material}") } else { material },
                kind,
                name,
            });
        }
    }
    if out.iter().filter(|l| l.kind == LayerKind::Copper).count() >= 2 {
        return out;
    }
    // No stackup: a plain one.
    let layer = |name: &str, kind: LayerKind, thickness: f64, material: &str| StackLayer {
        name: name.to_string(),
        kind,
        thickness,
        material: material.to_string(),
        color: String::new(),
        label: labels.get(name).cloned().unwrap_or_default(),
    };
    let cu = &board.copper_names;
    let gap = ((board.thickness - cu.len() as f64 * 0.035) / (cu.len().max(2) - 1) as f64).max(0.05);
    let mut out = vec![layer("F.SilkS", LayerKind::Silk, 0.0, ""), layer("F.Paste", LayerKind::Paste, 0.0, ""), layer("F.Mask", LayerKind::Mask, 0.01, "")];
    for (i, c) in cu.iter().enumerate() {
        if i > 0 {
            out.push(layer(&format!("dielectric {i}"), LayerKind::Dielectric, gap, "FR4"));
        }
        out.push(layer(c, LayerKind::Copper, 0.035, ""));
    }
    out.extend([layer("B.Mask", LayerKind::Mask, 0.01, ""), layer("B.Paste", LayerKind::Paste, 0.0, ""), layer("B.SilkS", LayerKind::Silk, 0.0, "")]);
    out
}

pub fn parse_board(src: &str, name: &str) -> Result<Board, String> {
    let root = sexpr::parse(src)?;
    let kind = root.name().unwrap_or("");
    if kind != "kicad_pcb" {
        return Err(crate::t!("error-not-kicad", kind = kind));
    }
    let mut board = Board { name: name.to_string(), thickness: 1.6, ..Default::default() };
    if let Some(t) = root.child("general").and_then(|g| g.child_f("thickness")) {
        board.thickness = t;
    }
    if let Some(tb) = root.child("title_block") {
        let field = |n: &str| tb.child_str(n).unwrap_or("").to_string();
        board.title = field("title");
        board.rev = field("rev");
        board.date = field("date");
        board.company = field("company");
        board.comments = tb.children("comment").filter_map(|c| c.arg(1).map(|s| s.to_string())).filter(|s| !s.is_empty()).collect();
    }
    let mut labels: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    if let Some(layers) = root.child("layers") {
        for l in layers.items().iter().skip(1) {
            let Some(name) = l.arg(0) else { continue };
            if name.ends_with(".Cu") {
                board.copper_names.push(name.to_string());
            }
            // A name the designer gave (like "GND1"), not KiCad's long form
            // of the standard name (like "F.Silkscreen").
            if let Some(user) = l.arg(2).filter(|u| !u.is_empty() && *u != name && !u.contains('.')) {
                labels.insert(normalize_layer(name), user.to_string());
            }
        }
        board.copper_layers = board.copper_names.len();
    }
    if board.copper_names.is_empty() {
        board.copper_names = vec!["F.Cu".into(), "B.Cu".into()];
        board.copper_layers = 2;
    }
    // KiCad 5 to 9: the board's net table (number, name) comes first.
    for c in root.children("net") {
        if let (Some(num), Some(name)) = (c.arg(0).and_then(|v| v.parse::<i64>().ok()), c.arg(1)) {
            let i = board.intern_net(name);
            board.net_nums.insert(num, i);
        }
    }
    board.stackup = read_stackup(&root, &labels, &board);
    for c in root.items().iter().skip(1) {
        let Some(name) = c.name() else { continue };
        match name {
            "gr_line" | "gr_rect" | "gr_circle" | "gr_arc" | "gr_poly" | "gr_curve" => {
                if let Some(prim) = parse_graphic(c) {
                    board.drawings.push(Drawing { layer: layer_of(c), prim });
                }
            }
            "gr_text" => {
                let text = c.arg(0).unwrap_or("").to_string();
                let layer = layer_of(c);
                text_drawings(&text, c, Xf::IDENTITY, &layer, &mut board.drawings);
            }
            "segment" => {
                if let (Some(a), Some(b)) = (c.child_xy("start"), c.child_xy("end")) {
                    let w = c.child_f("width").unwrap_or(0.25);
                    let (layer, net) = (layer_of(c), board.net_of(c));
                    board.drawings.push(Drawing { layer: layer.clone(), prim: Prim::Line { a, b, w } });
                    board.tracks.push(Track { layer, pts: vec![a, b], width: w, net });
                    board.track_count += 1;
                }
            }
            "arc" => {
                if let (Some(s), Some(m), Some(e)) = (c.child_xy("start"), c.child_xy("mid"), c.child_xy("end")) {
                    let w = c.child_f("width").unwrap_or(0.25);
                    let (layer, net, pts) = (layer_of(c), board.net_of(c), arc3(s, m, e));
                    board.drawings.push(Drawing { layer: layer.clone(), prim: Prim::Path { pts: pts.clone(), w } });
                    board.tracks.push(Track { layer, pts, width: w, net });
                    board.track_count += 1;
                }
            }
            "via" => {
                if let Some(pos) = c.child_xy("at") {
                    let first = board.copper_names.first().cloned().unwrap_or_else(|| "F.Cu".into());
                    let last = board.copper_names.last().cloned().unwrap_or_else(|| "B.Cu".into());
                    let span = c.child("layers").map(|l| (l.arg(0).map(normalize_layer), l.arg(1).map(normalize_layer)));
                    let layers = match span {
                        Some((Some(a), Some(b))) => (a, b),
                        _ => (first, last),
                    };
                    let net = board.net_of(c);
                    board.vias.push(Via {
                        pos,
                        size: c.child_f("size").unwrap_or(0.8),
                        drill: c.child_f("drill").unwrap_or(0.4),
                        net,
                        layers,
                    });
                }
            }
            "zone" => {
                let zone_layer = layer_of(c);
                let net = board.net_of(c);
                for fpoly in c.children("filled_polygon") {
                    let layer = fpoly.child_str("layer").map(normalize_layer).unwrap_or_else(|| zone_layer.clone());
                    let pts = parse_pts(fpoly);
                    if pts.len() >= 3 {
                        board.zones.push((layer, pts));
                        board.zone_nets.push(net);
                    }
                }
            }
            "footprint" | "module" => parse_footprint(c, &mut board),
            _ => {}
        }
    }
    let edges: Vec<Prim> = board.drawings.iter().filter(|d| d.layer == "Edge.Cuts").map(|d| d.prim.clone()).collect();
    board.outline = build_outline(&edges);
    let mut bb = BBox::default();
    for l in &board.outline {
        l.iter().for_each(|p| bb.add(*p));
    }
    if !bb.valid || bb.w() < 1.0 || bb.h() < 1.0 {
        // No usable outline: frame everything with a margin.
        let mut all = BBox::default();
        for d in &board.drawings {
            d.prim.extend_bbox(&mut all);
        }
        for f in &board.footprints {
            for p in &f.pads {
                all.add(p.pos);
            }
        }
        if !all.valid {
            all.add((0.0, 0.0));
            all.add((50.0, 40.0));
        }
        let (a, b) = ((all.min.0 - 2.0, all.min.1 - 2.0), (all.max.0 + 2.0, all.max.1 + 2.0));
        board.outline = vec![vec![a, (b.0, a.1), b, (a.0, b.1)]];
        board.outline_estimated = true;
        bb = BBox::default();
        bb.add(a);
        bb.add(b);
    }
    board.bbox = bb;
    Ok(board)
}
