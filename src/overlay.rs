//! Drawing on top of rendered pictures: measurements, dimension lines,
//! technical lettering, frames. All pictures are BGRA.

use crate::render::{project, Camera, V3};

/// A picture to draw on, with an optional clip rectangle (x0, y0, x1, y1).
pub struct Canvas<'a> {
    pub buf: &'a mut [u8],
    pub w: usize,
    pub h: usize,
    pub clip: [f32; 4],
}

pub type Rgb = [u8; 3];

impl<'a> Canvas<'a> {
    pub fn new(buf: &'a mut [u8], w: usize, h: usize) -> Self {
        Canvas { buf, w, h, clip: [0.0, 0.0, w as f32, h as f32] }
    }

    #[inline]
    fn blend(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if a <= 0.0 || (x as f32) < self.clip[0] || (y as f32) < self.clip[1] || (x as f32) >= self.clip[2] || (y as f32) >= self.clip[3] {
            return;
        }
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return;
        }
        let o = (y as usize * self.w + x as usize) * 4;
        let a = a.min(1.0);
        // BGRA order.
        for (k, ch) in [c[2], c[1], c[0]].into_iter().enumerate() {
            let d = self.buf[o + k] as f32;
            self.buf[o + k] = (d + (ch as f32 - d) * a).round() as u8;
        }
    }

    /// An anti-aliased line with round ends.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, c: Rgb) {
        self.line_alpha(a, b, width, c, 1.0);
    }

    pub fn line_alpha(&mut self, a: (f32, f32), b: (f32, f32), width: f32, c: Rgb, alpha: f32) {
        let r = (width * 0.5).max(0.35);
        let minx = (a.0.min(b.0) - r - 1.0).floor().max(self.clip[0]) as i32;
        let maxx = (a.0.max(b.0) + r + 1.0).ceil().min(self.clip[2]) as i32;
        let miny = (a.1.min(b.1) - r - 1.0).floor().max(self.clip[1]) as i32;
        let maxy = (a.1.max(b.1) + r + 1.0).ceil().min(self.clip[3]) as i32;
        if minx > maxx || miny > maxy {
            return;
        }
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l2 = dx * dx + dy * dy;
        for y in miny..=maxy {
            for x in minx..=maxx {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let t = if l2 > 1e-6 { (((fx - a.0) * dx + (fy - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
                let (qx, qy) = (a.0 + t * dx - fx, a.1 + t * dy - fy);
                let d = (qx * qx + qy * qy).sqrt();
                let cov = (r - d + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(x, y, c, cov * alpha);
                }
            }
        }
    }

    pub fn fill_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, alpha: f32) {
        let (xa, xb) = (x0.min(x1).max(self.clip[0]).round() as i32, x0.max(x1).min(self.clip[2]).round() as i32);
        let (ya, yb) = (y0.min(y1).max(self.clip[1]).round() as i32, y0.max(y1).min(self.clip[3]).round() as i32);
        for y in ya..yb {
            for x in xa..xb {
                self.blend(x, y, c, alpha);
            }
        }
    }

    pub fn stroke_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: Rgb) {
        self.line((x0, y0), (x1, y0), width, c);
        self.line((x1, y0), (x1, y1), width, c);
        self.line((x1, y1), (x0, y1), width, c);
        self.line((x0, y1), (x0, y0), width, c);
    }

    pub fn disc(&mut self, p: (f32, f32), r: f32, c: Rgb) {
        self.line(p, p, r * 2.0, c);
    }

    /// Technical lettering. `halign`/`valign`: -1 start, 0 centre, 1 end.
    /// `angle` in radians, counter-clockwise on screen.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, s: &str, at: (f32, f32), height: f32, halign: i8, valign: i8, angle: f32, c: Rgb) {
        let st = crate::font::TextStyle { height: height as f64, width: height as f64 * 0.86, halign, valign, mirror: false };
        let (sn, cs) = angle.sin_cos();
        let width = (height * 0.13).max(0.9);
        for pl in crate::font::layout(s, &st) {
            for seg in pl.windows(2) {
                let rot = |p: (f64, f64)| -> (f32, f32) {
                    let (x, y) = (p.0 as f32, p.1 as f32);
                    (at.0 + x * cs + y * sn, at.1 - x * sn + y * cs)
                };
                self.line(rot(seg[0]), rot(seg[1]), width, c);
            }
        }
    }
}

/// Width of a text line drawn with [`Canvas::text`].
pub fn text_width(s: &str, height: f32) -> f32 {
    let n = s.chars().count() as f32;
    let sx = height * 0.86 / 6.0;
    (n * 5.4 - 1.4).max(0.0) * sx
}

/// A distance between two 3D points, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub a: V3,
    pub b: V3,
}

impl Measure {
    pub fn length(&self) -> f32 {
        (self.b - self.a).len()
    }
    pub fn label(&self) -> String {
        format!("{:.2} mm", self.length())
    }
    /// Steps along the board axes (board y points down, like in KiCad).
    pub fn deltas(&self) -> (f32, f32, f32) {
        let d = self.b - self.a;
        (d.x.abs(), d.y.abs(), d.z.abs())
    }
}

/// Colours for measurements on a light or dark picture.
#[derive(Clone, Copy)]
pub struct Ink {
    pub line: Rgb,
    pub label_bg: Rgb,
    pub label_fg: Rgb,
    pub accent: Rgb,
}

impl Ink {
    pub const SCREEN: Ink = Ink { line: [255, 196, 0], label_bg: [24, 26, 32], label_fg: [255, 214, 90], accent: [60, 220, 140] };
    pub const PAPER: Ink = Ink { line: [200, 30, 30], label_bg: [255, 255, 255], label_fg: [200, 30, 30], accent: [200, 30, 30] };
}

/// An arrow head at `tip`, pointing away from `from`.
fn arrow(c: &mut Canvas, tip: (f32, f32), from: (f32, f32), size: f32, width: f32, col: Rgb) {
    let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
    let l = (dx * dx + dy * dy).sqrt();
    if l < 1e-3 {
        return;
    }
    let (ux, uy) = (dx / l, dy / l);
    let (px, py) = (-uy, ux);
    let base = (tip.0 - ux * size, tip.1 - uy * size);
    let w = size * 0.33;
    // A filled narrow triangle, drawn as a fan of lines.
    let steps = (w * 2.0).ceil().max(2.0) as i32;
    for i in -steps..=steps {
        let f = i as f32 / steps as f32;
        c.line(tip, (base.0 + px * w * f, base.1 + py * w * f), width, col);
    }
}

/// A label with a filled box behind it, centred at `at`.
fn label(c: &mut Canvas, text: &str, at: (f32, f32), height: f32, ink: &Ink) {
    let tw = text_width(text, height);
    let pad = height * 0.45;
    c.fill_rect(at.0 - tw / 2.0 - pad, at.1 - height / 2.0 - pad, at.0 + tw / 2.0 + pad, at.1 + height / 2.0 + pad, ink.label_bg, 0.88);
    c.text(text, at, height, 0, 0, 0.0, ink.label_fg);
}

/// Draw a measurement as a dimension: line, arrows, end marks and value.
/// `view` is the size of the picture the camera describes, `origin` where it sits on the canvas.
#[allow(clippy::too_many_arguments)]
pub fn draw_measure(c: &mut Canvas, cam: &Camera, view: (usize, usize), origin: (f32, f32), m: &Measure, scale: f32, ink: &Ink, text: Option<&str>) {
    let (Some(a), Some(b)) = (project(cam, view.0, view.1, m.a), project(cam, view.0, view.1, m.b)) else { return };
    let a = (a.0 + origin.0, a.1 + origin.1);
    let b = (b.0 + origin.0, b.1 + origin.1);
    let lw = 1.6 * scale;
    c.line(a, b, lw, ink.line);
    let len_px = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    if len_px > 28.0 * scale {
        arrow(c, a, b, 10.0 * scale, lw * 0.8, ink.line);
        arrow(c, b, a, 10.0 * scale, lw * 0.8, ink.line);
    }
    for p in [a, b] {
        c.disc(p, 2.6 * scale, ink.line);
    }
    let t = text.map(|s| s.to_string()).unwrap_or_else(|| m.label());
    label(c, &t, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), 11.0 * scale, ink);
}

/// The first point of a measurement still waiting for its second point,
/// and a preview line to where the mouse is.
#[allow(clippy::too_many_arguments)]
pub fn draw_pending(c: &mut Canvas, cam: &Camera, view: (usize, usize), pending: Option<V3>, hover: Option<(V3, bool)>, scale: f32, ink: &Ink) {
    let proj = |p: V3| project(cam, view.0, view.1, p);
    if let (Some(a), Some((h, _))) = (pending, hover) {
        let m = Measure { a, b: h };
        if let (Some(pa), Some(pb)) = (proj(a), proj(h)) {
            c.line_alpha(pa, pb, 1.4 * scale, ink.line, 0.7);
            label(c, &m.label(), ((pa.0 + pb.0) / 2.0, (pa.1 + pb.1) / 2.0), 11.0 * scale, ink);
        }
    }
    if let Some(p) = pending.and_then(proj) {
        c.disc(p, 3.2 * scale, ink.line);
    }
    if let Some((h, snapped)) = hover {
        if let Some(p) = proj(h) {
            let r = 7.0 * scale;
            let col = if snapped { ink.accent } else { ink.line };
            c.line((p.0 - r, p.1), (p.0 + r, p.1), 1.3 * scale, col);
            c.line((p.0, p.1 - r), (p.0, p.1 + r), 1.3 * scale, col);
            if snapped {
                for k in 0..24 {
                    let (a0, a1) = (k as f32 / 24.0 * std::f32::consts::TAU, (k + 1) as f32 / 24.0 * std::f32::consts::TAU);
                    c.line((p.0 + r * a0.cos(), p.1 + r * a0.sin()), (p.0 + r * a1.cos(), p.1 + r * a1.sin()), 1.3 * scale, col);
                }
            }
        }
    }
}

/// A drawing-style linear dimension between two picture points, placed
/// `offset` pixels away (along the perpendicular) with extension lines.
#[allow(clippy::too_many_arguments)]
pub fn draw_dimension(c: &mut Canvas, p0: (f32, f32), p1: (f32, f32), offset: f32, text: &str, text_h: f32, lw: f32, col: Rgb) {
    let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
    let l = (dx * dx + dy * dy).sqrt();
    if l < 1.0 {
        return;
    }
    let (ux, uy) = (dx / l, dy / l);
    let (nx, ny) = (uy, -ux);
    let gap = text_h * 0.3;
    let ext = text_h * 0.35;
    let q0 = (p0.0 + nx * offset, p0.1 + ny * offset);
    let q1 = (p1.0 + nx * offset, p1.1 + ny * offset);
    let s = offset.signum();
    // Extension lines, from a small gap off the object to a bit past the dimension line.
    c.line((p0.0 + nx * gap * s, p0.1 + ny * gap * s), (q0.0 + nx * ext * s, q0.1 + ny * ext * s), lw * 0.7, col);
    c.line((p1.0 + nx * gap * s, p1.1 + ny * gap * s), (q1.0 + nx * ext * s, q1.1 + ny * ext * s), lw * 0.7, col);
    c.line(q0, q1, lw, col);
    let ah = text_h * 0.8;
    arrow(c, q0, q1, ah, lw * 0.8, col);
    arrow(c, q1, q0, ah, lw * 0.8, col);
    // Text sits above the dimension line, readable from the bottom or the right.
    let mut ang = (-dy).atan2(dx);
    if ang > std::f32::consts::FRAC_PI_2 + 0.01 || ang < -std::f32::consts::FRAC_PI_2 + 0.01 {
        ang += std::f32::consts::PI;
    }
    let (sn, cs) = ang.sin_cos();
    // "Above" for the text direction.
    let (ax, ay) = (-sn, -cs);
    let mid = ((q0.0 + q1.0) / 2.0 + ax * text_h * 0.9, (q0.1 + q1.1) / 2.0 + ay * text_h * 0.9);
    c.text(text, mid, text_h, 0, 0, ang, col);
}
