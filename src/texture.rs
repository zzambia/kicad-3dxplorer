//! Paints the board faces (copper, solder mask, silkscreen, holes) into
//! textures that the 3D renderer maps onto the top and bottom of the board.

use crate::pcb::{Board, Prim, P};

/// Maps board millimetres to texture pixels.
#[derive(Clone, Copy, Debug)]
pub struct Canvas2D {
    pub w: usize,
    pub h: usize,
    pub scale: f64,
    pub origin: P,
}

impl Canvas2D {
    pub fn for_board(board: &Board) -> Self {
        let bb = board.bbox;
        let margin = 0.5;
        let (bw, bh) = (bb.w() + 2.0 * margin, bb.h() + 2.0 * margin);
        let scale = (4096.0 / bw.max(bh)).clamp(3.0, 32.0);
        Canvas2D {
            w: ((bw * scale).ceil() as usize).max(2),
            h: ((bh * scale).ceil() as usize).max(2),
            scale,
            origin: (bb.min.0 - margin, bb.min.1 - margin),
        }
    }
    /// A canvas for one rectangle of the board (millimetres) at a given density.
    pub fn region(origin: P, wmm: f64, hmm: f64, scale: f64) -> Self {
        Canvas2D { w: ((wmm * scale).ceil() as usize).max(2), h: ((hmm * scale).ceil() as usize).max(2), scale, origin }
    }
    pub fn width_mm(&self) -> f64 {
        self.w as f64 / self.scale
    }
    pub fn height_mm(&self) -> f64 {
        self.h as f64 / self.scale
    }
    fn px(&self, p: P) -> (f64, f64) {
        ((p.0 - self.origin.0) * self.scale, (p.1 - self.origin.1) * self.scale)
    }
}

/// Silkscreen items drawn as real 3D geometry (sharp at any zoom); only
/// large filled shapes such as logos stay in the board texture.
pub fn is_vector_silk(p: &Prim) -> bool {
    !matches!(p, Prim::Poly { pts, filled: true, .. } if pts.len() > 200)
}

/// Anti-aliased coverage (0..255) of one layer.
#[derive(Clone)]
pub struct Mask {
    w: usize,
    h: usize,
    data: Vec<u8>,
}

impl Mask {
    fn new(cv: &Canvas2D) -> Self {
        Mask { w: cv.w, h: cv.h, data: vec![0; cv.w * cv.h] }
    }

    #[inline]
    fn cov(&self, i: usize) -> f32 {
        self.data[i] as f32 * (1.0 / 255.0)
    }

    /// Fill rings with the even-odd rule, with 4 sub-rows per pixel and exact
    /// horizontal coverage, so edges come out smooth.
    fn fill_rings(&mut self, cv: &Canvas2D, rings: &[Vec<P>]) {
        let rings_px: Vec<Vec<(f64, f64)>> = rings.iter().filter(|r| r.len() >= 3).map(|r| r.iter().map(|p| cv.px(*p)).collect()).collect();
        if rings_px.is_empty() {
            return;
        }
        let (mut ymin, mut ymax, mut xmin, mut xmax) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for r in &rings_px {
            for p in r {
                ymin = ymin.min(p.1);
                ymax = ymax.max(p.1);
                xmin = xmin.min(p.0);
                xmax = xmax.max(p.0);
            }
        }
        if ymax < 0.0 || xmax < 0.0 || ymin >= self.h as f64 || xmin >= self.w as f64 {
            return;
        }
        let j0 = ymin.floor().max(0.0) as usize;
        let j1 = (ymax.ceil().min(self.h as f64 - 1.0)).max(0.0) as usize;
        let i0 = xmin.floor().max(0.0) as usize;
        let i1 = (xmax.ceil().min(self.w as f64 - 1.0)).max(0.0) as usize;
        // Edges sorted by their top; only the edges crossing a scanline are visited.
        let (ylo_c, yhi_c) = (j0 as f64, j1 as f64 + 1.0);
        let mut edges: Vec<(f64, f64, f64, f64)> = Vec::new(); // (ylo, yhi, x at ylo, dx/dy)
        for r in &rings_px {
            let n = r.len();
            for k in 0..n {
                let (a, b) = (r[k], r[(k + 1) % n]);
                if a.1 == b.1 {
                    continue;
                }
                let (lo, hi) = if a.1 < b.1 { (a, b) } else { (b, a) };
                if hi.1 <= ylo_c || lo.1 >= yhi_c {
                    continue;
                }
                let slope = (hi.0 - lo.0) / (hi.1 - lo.1);
                edges.push((lo.1, hi.1, lo.0, slope));
            }
        }
        edges.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut next_edge = 0;
        let mut active: Vec<usize> = Vec::new();
        let mut xs: Vec<f64> = Vec::new();
        let mut acc: Vec<f32> = vec![0.0; i1 + 2 - i0];
        const SUB: usize = 4;
        for j in j0..=j1 {
            acc.iter_mut().for_each(|v| *v = 0.0);
            let mut any = false;
            for sub in 0..SUB {
                let y = j as f64 + (sub as f64 + 0.5) / SUB as f64;
                while next_edge < edges.len() && edges[next_edge].0 <= y {
                    active.push(next_edge);
                    next_edge += 1;
                }
                active.retain(|&e| edges[e].1 > y);
                xs.clear();
                for &e in &active {
                    let (lo, _, x, s) = edges[e];
                    if lo <= y {
                        xs.push(x + (y - lo) * s);
                    }
                }
                if xs.len() < 2 {
                    continue;
                }
                xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
                for pair in xs.chunks_exact(2) {
                    let (xa, xb) = (pair[0].max(i0 as f64), pair[1].min(i1 as f64 + 1.0));
                    if xb <= xa {
                        continue;
                    }
                    any = true;
                    let w = 1.0 / SUB as f32;
                    let ia = xa.floor() as usize;
                    let ib = xb.floor() as usize;
                    if ia == ib {
                        acc[ia - i0] += (xb - xa) as f32 * w;
                        continue;
                    }
                    acc[ia - i0] += (ia as f64 + 1.0 - xa) as f32 * w;
                    for c in &mut acc[ia + 1 - i0..ib - i0] {
                        *c += w;
                    }
                    if ib <= i1 {
                        acc[ib - i0] += (xb - ib as f64) as f32 * w;
                    }
                }
            }
            if any {
                let row = &mut self.data[j * self.w..(j + 1) * self.w];
                for (k, c) in acc.iter().enumerate() {
                    let i = i0 + k;
                    if i < self.w && *c > 0.0 {
                        let v = (c.min(1.0) * 255.0 + 0.5) as u8;
                        row[i] = row[i].max(v);
                    }
                }
            }
        }
    }

    fn fill_poly(&mut self, cv: &Canvas2D, pts: &[P]) {
        self.fill_rings(cv, std::slice::from_ref(&pts.to_vec()));
    }

    /// A round-capped stroke with analytic anti-aliasing.
    fn capsule(&mut self, cv: &Canvas2D, a: P, b: P, r: f64) {
        let (ax, ay) = cv.px(a);
        let (bx, by) = cv.px(b);
        let r = (r * cv.scale).max(0.5);
        let i0 = ((ax.min(bx) - r - 1.0).floor().max(0.0)) as usize;
        let i1 = ((ax.max(bx) + r + 1.0).ceil().min(self.w as f64 - 1.0)).max(0.0) as usize;
        let j0 = ((ay.min(by) - r - 1.0).floor().max(0.0)) as usize;
        let j1 = ((ay.max(by) + r + 1.0).ceil().min(self.h as f64 - 1.0)).max(0.0) as usize;
        if i0 > i1 || j0 > j1 {
            return;
        }
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = dx * dx + dy * dy;
        for j in j0..=j1 {
            let py = j as f64 + 0.5;
            for i in i0..=i1 {
                let px = i as f64 + 0.5;
                let t = if len2 > 1e-9 { (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let (qx, qy) = (ax + t * dx - px, ay + t * dy - py);
                let d = (qx * qx + qy * qy).sqrt();
                let c = (r - d + 0.5).clamp(0.0, 1.0);
                if c > 0.0 {
                    let v = (c * 255.0 + 0.5) as u8;
                    let o = &mut self.data[j * self.w + i];
                    *o = (*o).max(v);
                }
            }
        }
    }

    fn stroke(&mut self, cv: &Canvas2D, pts: &[P], w: f64, closed: bool) {
        let r = (w / 2.0).max(0.03);
        for s in pts.windows(2) {
            self.capsule(cv, s[0], s[1], r);
        }
        if closed && pts.len() > 2 {
            self.capsule(cv, pts[pts.len() - 1], pts[0], r);
        }
    }

    fn prim(&mut self, cv: &Canvas2D, p: &Prim) {
        match p {
            Prim::Line { a, b, w } => self.capsule(cv, *a, *b, (w / 2.0).max(0.03)),
            Prim::Path { pts, w } => self.stroke(cv, pts, *w, false),
            Prim::Circle { c, r, w, filled } => {
                if *filled {
                    self.capsule(cv, *c, *c, r + w / 2.0);
                } else {
                    let pts = crate::pcb::circle_pts(*c, *r, 64);
                    self.stroke(cv, &pts, *w, true);
                }
            }
            Prim::Poly { pts, w, filled } => {
                if *filled {
                    self.fill_poly(cv, pts);
                }
                if *w > 0.0 {
                    self.stroke(cv, pts, *w, true);
                }
            }
        }
    }
}

/// Coverage of each board layer, painted once per loaded board.
pub struct LayerMasks {
    pub cv: Canvas2D,
    board: Mask,
    holes: Mask,
    copper: [Mask; 2],
    mask_open: [Mask; 2],
    silk: [Mask; 2],
}

impl LayerMasks {
    /// Whether silkscreen may be printed at this board point on a side:
    /// on the board, not in a hole and not on an exposed pad.
    pub fn silk_allowed(&self, p: P, side: usize) -> bool {
        let x = ((p.0 - self.cv.origin.0) * self.cv.scale).floor();
        let y = ((p.1 - self.cv.origin.1) * self.cv.scale).floor();
        if x < 0.0 || y < 0.0 || x >= self.cv.w as f64 || y >= self.cv.h as f64 {
            return false;
        }
        let i = y as usize * self.cv.w + x as usize;
        self.board.cov(i) > 0.5 && self.holes.cov(i) < 0.5 && self.mask_open[side].cov(i) < 0.5
    }

    pub fn build(board: &Board) -> Self {
        Self::build_on(board, Canvas2D::for_board(board), [true, true])
    }

    /// Paint the layers on any canvas; sides not wanted stay empty.
    pub fn build_on(board: &Board, cv: Canvas2D, want: [bool; 2]) -> Self {
        let sides = [("F", 0usize), ("B", 1usize)];
        // Each layer is painted on its own thread.
        let layer = |which: usize| -> Mask {
            if which >= 2 && !want[(which - 2) % 2] {
                return Mask { w: 0, h: 0, data: Vec::new() };
            }
            let mut m = Mask::new(&cv);
            match which {
                0 => m.fill_rings(&cv, &board.outline),
                1 => {
                    for v in &board.vias {
                        m.capsule(&cv, v.pos, v.pos, v.drill / 2.0);
                    }
                    for fp in &board.footprints {
                        for pad in &fp.pads {
                            if let Some((a, b, r)) = pad.hole() {
                                m.capsule(&cv, a, b, r);
                            }
                        }
                    }
                }
                _ => {
                    let (kind, i) = ((which - 2) / 2, (which - 2) % 2);
                    let s = sides[i].0;
                    let name = match kind {
                        0 => format!("{s}.Cu"),
                        1 => format!("{s}.Mask"),
                        _ => format!("{s}.SilkS"),
                    };
                    if kind == 0 {
                        for (zl, pts) in &board.zones {
                            if *zl == name {
                                m.fill_poly(&cv, pts);
                            }
                        }
                        for v in &board.vias {
                            m.capsule(&cv, v.pos, v.pos, v.size / 2.0);
                        }
                    }
                    for d in &board.drawings {
                        if d.layer == name && (kind != 2 || !is_vector_silk(&d.prim)) {
                            m.prim(&cv, &d.prim);
                        }
                    }
                    if kind < 2 {
                        let pad_layer = if kind == 0 { format!("{s}.Cu") } else { format!("{s}.Mask") };
                        for fp in &board.footprints {
                            for pad in &fp.pads {
                                if pad.on(&pad_layer) {
                                    for o in pad.outlines() {
                                        m.fill_poly(&cv, &o);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            m
        };
        let mut masks: Vec<Mask> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..8).map(|k| s.spawn(move || layer(k))).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let mut take = || masks.remove(0);
        let board_m = take();
        let holes = take();
        let cu0 = take();
        let cu1 = take();
        let mo0 = take();
        let mo1 = take();
        let s0 = take();
        let s1 = take();
        LayerMasks { cv, board: board_m, holes, copper: [cu0, cu1], mask_open: [mo0, mo1], silk: [s0, s1] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskColor {
    Green,
    Red,
    Blue,
    Black,
    White,
    Purple,
}

impl MaskColor {
    pub const ALL: [MaskColor; 6] = [MaskColor::Green, MaskColor::Red, MaskColor::Blue, MaskColor::Black, MaskColor::White, MaskColor::Purple];
    pub fn label(self) -> String {
        crate::t!(match self {
            MaskColor::Green => "mask-green",
            MaskColor::Red => "mask-red",
            MaskColor::Blue => "mask-blue",
            MaskColor::Black => "mask-black",
            MaskColor::White => "mask-white",
            MaskColor::Purple => "mask-purple",
        })
    }
    /// (mask over substrate, mask over copper)
    pub fn rgb(self) -> ([u8; 3], [u8; 3]) {
        match self {
            MaskColor::Green => ([22, 92, 50], [46, 128, 68]),
            MaskColor::Red => ([140, 20, 22], [182, 44, 40]),
            MaskColor::Blue => ([18, 48, 128], [40, 80, 168]),
            MaskColor::Black => ([20, 20, 22], [44, 44, 46]),
            MaskColor::White => ([222, 222, 216], [238, 238, 232]),
            MaskColor::Purple => ([72, 28, 108], [100, 56, 140]),
        }
    }
    pub fn silk(self) -> [u8; 3] {
        match self {
            MaskColor::White => [30, 30, 30],
            _ => [240, 240, 234],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookOptions {
    pub mask: bool,
    pub silk: bool,
    pub copper: bool,
    pub mask_color: MaskColor,
}

pub const FR4: [u8; 3] = [176, 158, 100];
pub const COPPER: [u8; 3] = [214, 176, 96];

/// One picture level: RGBA with straight alpha.
pub struct Level {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

impl Level {
    /// Bilinear sample; returns alpha-weighted colour sums and the alpha.
    #[inline]
    fn bilerp(&self, u: f32, v: f32) -> [f32; 4] {
        let x = u * self.w as f32 - 0.5;
        let y = v * self.h as f32 - 0.5;
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let xi = x0 as isize;
        let yi = y0 as isize;
        let mut acc = [0.0f32; 4];
        for (dy, wy) in [(0isize, 1.0 - fy), (1, fy)] {
            for (dx, wx) in [(0isize, 1.0 - fx), (1, fx)] {
                let (sx, sy) = (xi + dx, yi + dy);
                if sx < 0 || sy < 0 || sx >= self.w as isize || sy >= self.h as isize {
                    continue;
                }
                let i = (sy as usize * self.w + sx as usize) * 4;
                let a = self.data[i + 3] as f32 * (wx * wy);
                acc[0] += self.data[i] as f32 * a;
                acc[1] += self.data[i + 1] as f32 * a;
                acc[2] += self.data[i + 2] as f32 * a;
                acc[3] += a;
            }
        }
        acc
    }

    /// Half-size copy: each texel is the alpha-weighted average of 2×2 texels.
    fn half(&self) -> Level {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let mut data = vec![0u8; w * h * 4];
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 32);
        let rows = h.div_ceil(threads).max(1);
        std::thread::scope(|s| {
            for (ci, chunk) in data.chunks_mut(rows * w * 4).enumerate() {
                s.spawn(move || {
                    for (k, px) in chunk.chunks_exact_mut(4).enumerate() {
                        let (x, y) = (k % w, ci * rows + k / w);
                        let mut acc = [0u32; 4];
                        let mut n = 0;
                        for (sx, sy) in [(2 * x, 2 * y), (2 * x + 1, 2 * y), (2 * x, 2 * y + 1), (2 * x + 1, 2 * y + 1)] {
                            if sx >= self.w || sy >= self.h {
                                continue;
                            }
                            n += 1;
                            let i = (sy * self.w + sx) * 4;
                            let a = self.data[i + 3] as u32;
                            acc[0] += self.data[i] as u32 * a;
                            acc[1] += self.data[i + 1] as u32 * a;
                            acc[2] += self.data[i + 2] as u32 * a;
                            acc[3] += a;
                        }
                        if acc[3] > 0 {
                            px[0] = (acc[0] / acc[3]) as u8;
                            px[1] = (acc[1] / acc[3]) as u8;
                            px[2] = (acc[2] / acc[3]) as u8;
                            px[3] = (acc[3] / n.max(1)) as u8;
                        }
                    }
                });
            }
        });
        Level { w, h, data }
    }
}

/// Board-face texture with its smaller copies (mipmaps), so it stays smooth
/// from far away instead of shimmering.
pub struct Texture {
    pub w: usize,
    pub h: usize,
    levels: Vec<Level>,
}

impl Texture {
    pub fn new(w: usize, h: usize, data: Vec<u8>) -> Self {
        let mut levels = vec![Level { w, h, data }];
        while levels.len() < 12 {
            let last = levels.last().unwrap();
            if last.w <= 16 && last.h <= 16 {
                break;
            }
            let next = last.half();
            levels.push(next);
        }
        Texture { w, h, levels }
    }

    /// The full-size pixels (RGBA, colour not multiplied by alpha).
    pub fn pixels(&self) -> &[u8] {
        &self.levels[0].data
    }

    /// Sample at a level of detail (0 = full size, 1 = half size, ...),
    /// blending the two nearest levels.
    #[inline]
    pub fn sample(&self, u: f32, v: f32, lod: f32) -> Option<[f32; 3]> {
        let top = (self.levels.len() - 1) as f32;
        let lod = lod.clamp(0.0, top);
        let l0 = lod.floor() as usize;
        let f = lod - l0 as f32;
        let mut acc = self.levels[l0].bilerp(u, v);
        if f > 0.02 && l0 + 1 < self.levels.len() {
            let b = self.levels[l0 + 1].bilerp(u, v);
            for k in 0..4 {
                acc[k] = acc[k] * (1.0 - f) + b[k] * f;
            }
        }
        if acc[3] < 127.0 {
            return None;
        }
        let inv = 1.0 / (acc[3] * 255.0);
        Some([acc[0] * inv, acc[1] * inv, acc[2] * inv])
    }
}

/// A sharper texture for just the part of a board face being looked at
/// up close. `rect` is where it sits inside the whole-face texture (u0, v0, u1, v1).
pub struct Detail {

    pub origin: P,
    pub wmm: f64,
    pub hmm: f64,
    pub scale: f64,
    pub rect: [f32; 4],
    /// log2 of how many detail texels fit in one face texel.
    pub lod_shift: f32,
    pub tex: Texture,
}

impl Detail {
    /// Detail colour at face coordinates (u, v), if this patch covers them.
    #[inline]
    pub fn sample(&self, u: f32, v: f32, lod: f32) -> Option<Option<[f32; 3]>> {
        let [u0, v0, u1, v1] = self.rect;
        let du = (u - u0) / (u1 - u0);
        let dv = (v - v0) / (v1 - v0);
        // Keep two texels away from the patch border, where samples run out.
        let (mx, my) = (2.0 / self.tex.w as f32, 2.0 / self.tex.h as f32);
        if du < mx || dv < my || du > 1.0 - mx || dv > 1.0 - my {
            return None;
        }
        Some(self.tex.sample(du, dv, lod + self.lod_shift))
    }

    /// Paint one side of a board rectangle at `scale` texels per millimetre.
    pub fn build(board: &Board, base: &Canvas2D, side: usize, look: &LookOptions, origin: P, wmm: f64, hmm: f64, scale: f64) -> Detail {
        let cv = Canvas2D::region(origin, wmm, hmm, scale);
        let want = [side == 0, side == 1];
        let masks = LayerMasks::build_on(board, cv, want);
        let tex = compose(&masks, side, look);
        let (bw, bh) = (base.width_mm(), base.height_mm());
        let rect = [
            ((origin.0 - base.origin.0) / bw) as f32,
            ((origin.1 - base.origin.1) / bh) as f32,
            ((origin.0 + cv.width_mm() - base.origin.0) / bw) as f32,
            ((origin.1 + cv.height_mm() - base.origin.1) / bh) as f32,
        ];
        Detail { origin, wmm: cv.width_mm(), hmm: cv.height_mm(), scale, rect, lod_shift: (scale / base.scale).log2() as f32, tex }
    }
}

/// Compose one side (0 = top, 1 = bottom) of the board into a texture.
pub fn compose(m: &LayerMasks, side: usize, look: &LookOptions) -> Texture {
    let (w, h) = (m.cv.w, m.cv.h);
    let mut data = vec![0u8; w * h * 4];
    let f = |c: [u8; 3]| [c[0] as f32, c[1] as f32, c[2] as f32];
    let (mb, mc) = look.mask_color.rgb();
    let (mask_base, mask_cu, silk_col, fr4, copper) = (f(mb), f(mc), f(look.mask_color.silk()), f(FR4), f(COPPER));
    let lerp = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 32);
    let rows = h.div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (ci, chunk) in data.chunks_mut(rows * w * 4).enumerate() {
            s.spawn(move || {
                for (k, px) in chunk.chunks_exact_mut(4).enumerate() {
                    let i = ci * rows * w + k;
                    let alpha = m.board.cov(i) * (1.0 - m.holes.cov(i));
                    if alpha <= 0.0 {
                        continue;
                    }
                    let cu = if look.copper { m.copper[side].cov(i) } else { 0.0 };
                    let open = m.mask_open[side].cov(i);
                    let bare = lerp(fr4, copper, cu);
                    let mut c = if look.mask { lerp(lerp(mask_base, mask_cu, cu), bare, open) } else { bare };
                    if look.silk {
                        c = lerp(c, silk_col, m.silk[side].cov(i) * (1.0 - open));
                    }
                    px[0] = c[0] as u8;
                    px[1] = c[1] as u8;
                    px[2] = c[2] as u8;
                    px[3] = (alpha * 255.0) as u8;
                }
            });
        }
    });
    Texture::new(w, h, data)
}
