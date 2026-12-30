//! A small multi-threaded software rasterizer: z-buffer, smooth lighting,
//! textured board faces and an object-id buffer for picking.

use crate::texture::{Detail, Texture};
use std::sync::Arc;
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn norm(self) -> V3 {
        let l = self.len();
        if l > 1e-12 {
            self * (1.0 / l)
        } else {
            v3(0.0, 0.0, 1.0)
        }
    }
}

impl std::ops::Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl std::ops::Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl std::ops::Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, s: f32) -> V3 {
        v3(self.x * s, self.y * s, self.z * s)
    }
}
impl std::ops::Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}

#[derive(Clone, Debug)]
pub struct Tri {
    pub p: [V3; 3],
    pub uv: [[f32; 2]; 3],
    pub color: [f32; 3],
    /// Texture index or -1.
    pub tex: i8,
    /// 0 = board, n = footprint n-1.
    pub obj: u32,
    pub shine: f32,
}

impl Tri {
    pub fn flat(p: [V3; 3], color: [f32; 3], obj: u32, shine: f32) -> Tri {
        Tri { p, uv: [[0.0; 2]; 3], color, tex: -1, obj, shine }
    }
}

/// `shine` value marking printing laid on a surface (silkscreen): it has no
/// edges of its own in line drawings.
pub const DECAL: f32 = -1.0;

#[derive(Default)]
pub struct Scene {
    pub tris: Vec<Tri>,
    /// One normal per triangle, computed once when the scene is built.
    pub normals: Vec<V3>,
    /// A normal for each triangle corner, for smooth shading of curved
    /// surfaces (see `smooth.rs`). Empty: every face is shaded flat.
    pub corners: Vec<[V3; 3]>,
    pub textures: Vec<Arc<Texture>>,
    pub center: V3,
    pub radius: f32,
    /// Lines for the drawing styles, found the first time they are needed.
    pub edges: std::sync::OnceLock<Arc<Vec<crate::edges::Edge>>>,
    /// Triangle groups with bounding boxes and simplified copies, made the
    /// first time the scene is drawn.
    pub clusters: std::sync::OnceLock<Arc<crate::cluster::Clusters>>,
}

impl Scene {
    pub fn edges(&self) -> Arc<Vec<crate::edges::Edge>> {
        self.edges.get_or_init(|| Arc::new(crate::edges::extract(&self.tris, &self.normals))).clone()
    }

    pub fn clusters(&self) -> Arc<crate::cluster::Clusters> {
        self.clusters.get_or_init(|| Arc::new(crate::cluster::build(&self.tris, &self.corners))).clone()
    }
}

/// How the 3D view is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderStyle {
    /// Coloured, shaded surfaces.
    Solid,
    /// Coloured surfaces with their edges drawn in ink.
    SolidEdges,
    /// White surfaces and visible edges only, like a technical drawing.
    HiddenLine,
    /// Every edge, also the hidden ones, with no surfaces.
    Wireframe,
}

impl RenderStyle {
    pub const ALL: [RenderStyle; 4] = [RenderStyle::Solid, RenderStyle::SolidEdges, RenderStyle::HiddenLine, RenderStyle::Wireframe];
    pub fn label(self) -> String {
        crate::t!(match self {
            RenderStyle::Solid => "style-solid",
            RenderStyle::SolidEdges => "style-solid-edges",
            RenderStyle::HiddenLine => "style-hidden-line",
            RenderStyle::Wireframe => "style-wireframe",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub target: V3,
    pub dist: f32,
    /// Degrees around Z; -90 looks from the front (from -Y).
    pub yaw: f32,
    /// Degrees of elevation; 90 looks straight down.
    pub pitch: f32,
    pub perspective: bool,
    pub fov: f32,
}

pub struct Basis {
    pub eye: V3,
    pub right: V3,
    pub up: V3,
    pub fwd: V3,
}

impl Camera {
    pub fn basis(&self) -> Basis {
        let (sy, cy) = self.yaw.to_radians().sin_cos();
        let (sp, cp) = self.pitch.to_radians().sin_cos();
        let dir_to_eye = v3(cp * cy, cp * sy, sp);
        let eye = self.target + dir_to_eye * self.dist;
        let fwd = -dir_to_eye;
        let right = v3(-sy, cy, 0.0);
        let up = right.cross(fwd).norm();
        Basis { eye, right, up, fwd }
    }

    /// Size of one screen pixel at the target distance, in scene units.
    pub fn units_per_pixel(&self, height_px: f32) -> f32 {
        2.0 * self.dist * (self.fov.to_radians() / 2.0).tan() / height_px.max(1.0)
    }
}

/// Kind of light of the realistic look and the path tracers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightSource {
    /// A photo studio: a key light with soft boxes and a bright surround.
    Studio,
    /// Direct sunshine under a blue sky: warm light, crisp shadows.
    Sun,
    /// One large soft box: very soft shadows, broad reflections.
    Softbox,
    /// A cloudy sky: light from everywhere, almost no shadows.
    Overcast,
}

impl LightSource {
    pub const ALL: [LightSource; 4] = [LightSource::Studio, LightSource::Sun, LightSource::Softbox, LightSource::Overcast];

    pub fn parse(s: &str) -> Option<LightSource> {
        match s.trim().to_ascii_lowercase().as_str() {
            "studio" => Some(LightSource::Studio),
            "sun" => Some(LightSource::Sun),
            "softbox" => Some(LightSource::Softbox),
            "overcast" | "cloudy" => Some(LightSource::Overcast),
            _ => None,
        }
    }
}

/// The light of the realistic look and the path tracers: its kind, its
/// strength (1 = normal) and where it is (degrees: azimuth round the board
/// from +x towards +y, elevation above the board).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lighting {
    pub source: LightSource,
    pub intensity: f32,
    pub azimuth: f32,
    pub elevation: f32,
}

impl Default for Lighting {
    fn default() -> Self {
        // The light the realistic look always had: up and to the back left.
        Lighting { source: LightSource::Studio, intensity: 1.0, azimuth: 128.0, elevation: 55.0 }
    }
}

impl Lighting {
    /// Direction towards the light. `side` is +1 when the board is seen from
    /// above, -1 from below: the light then lights the side in view.
    pub fn dir(&self, side: f32) -> V3 {
        let (a, e) = (self.azimuth.to_radians(), self.elevation.clamp(1.0, 90.0).to_radians());
        v3(e.cos() * a.cos(), e.cos() * a.sin(), e.sin() * side)
    }

    /// Shader constants: key light colour times strength, with its angular
    /// size; and the surroundings: brightness, soft boxes, outdoor sky (0..1).
    pub fn shader(&self) -> ([f32; 4], [f32; 4]) {
        let i = self.intensity.clamp(0.0, 3.0);
        let around = 0.5 + 0.5 * i;
        let (col, k, size, env) = match self.source {
            LightSource::Studio => ([1.0, 1.0, 1.0], 3.2, 0.06, [1.0, 1.0, 0.0]),
            LightSource::Sun => ([1.0, 0.88, 0.70], 4.6, 0.012, [0.6, 0.0, 1.0]),
            LightSource::Softbox => ([1.0, 1.0, 1.0], 2.9, 0.35, [0.75, 1.3, 0.0]),
            LightSource::Overcast => ([0.95, 0.97, 1.0], 0.6, 0.8, [1.7, 0.25, 0.0]),
        };
        let key = [col[0] * k * i, col[1] * k * i, col[2] * k * i, size];
        let env = [env[0] * around, env[1], env[2], 0.0];
        (key, env)
    }

    /// The numbers, exactly, for telling pictures apart.
    pub fn bits(&self) -> [u32; 4] {
        [self.source as u32, self.intensity.to_bits(), self.azimuth.to_bits(), self.elevation.to_bits()]
    }

    /// `kind,intensity,azimuth,elevation` (e.g. `sun,1.2,200,30`); missing
    /// numbers keep their default.
    pub fn parse(s: &str) -> Option<Lighting> {
        let mut l = Lighting::default();
        let mut parts = s.split(',');
        l.source = LightSource::parse(parts.next()?)?;
        let mut num = |d: f32| parts.next().and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(d);
        l.intensity = num(l.intensity).clamp(0.0, 3.0);
        l.azimuth = num(l.azimuth).rem_euclid(360.0);
        l.elevation = num(l.elevation).clamp(2.0, 90.0);
        Some(l)
    }
}

#[derive(Clone)]
pub struct RenderOptions {
    pub bg_top: [f32; 3],
    pub bg_bottom: [f32; 3],
    pub highlight: Option<u32>,
    pub supersample: usize,
    pub axes: bool,
    pub style: RenderStyle,
    /// Colour of edge lines.
    pub ink: [f32; 3],
    /// Edge line width in output pixels.
    pub line_width: f32,
    /// Opacity of each component (index = footprint), 0 = hidden, 1 = solid.
    /// None: every component solid.
    pub opacity: Option<Arc<Vec<f32>>>,
    /// Use the simplified copies of far-away model parts (quick pictures only;
    /// the difference stays under half a pixel).
    pub lod: bool,
    /// Realistic look (graphics card only): lighting at each pixel, metal and
    /// plastic materials, studio reflections and shadows.
    pub realistic: bool,
    /// With the realistic look: path-trace the picture, adding samples to the
    /// previous ones while nothing changes (graphics card only).
    pub path_trace: bool,
    /// The light of the realistic look and the path tracers.
    pub light: Lighting,
}

impl RenderOptions {
    pub fn new(bg_top: [f32; 3], bg_bottom: [f32; 3], supersample: usize) -> Self {
        RenderOptions { bg_top, bg_bottom, highlight: None, supersample, axes: false, style: RenderStyle::Solid, ink: [0.08, 0.09, 0.11], line_width: 1.0, opacity: None, lod: false, realistic: false, path_trace: false, light: Lighting::default() }
    }
}

pub struct Frame {
    pub w: usize,
    pub h: usize,
    /// BGRA, as GPUI expects for render images.
    pub bgra: Vec<u8>,
    pub ids: Vec<u32>,
    /// Depth of each pixel (1/distance in perspective), for finding 3D points.
    pub depth: Vec<f32>,
    /// Where the time went, for `--profile` and `--bench`.
    pub stats: RenderStats,
}

/// Time spent in each stage of one `render` call. Wall-clock stages are in
/// milliseconds; the `cpu_*` fields add up the time of all worker threads
/// (so they show how the work inside the parallel raster stage is split).
#[derive(Clone, Copy, Debug, Default)]
pub struct RenderStats {
    /// Drawn by the graphics card (gpu.rs) rather than by this file.
    pub gpu: bool,
    /// Path-traced samples averaged in this picture (0: not path-traced).
    pub pt_samples: u32,
    /// Path-traced with the graphics card's ray-tracing hardware (hwrt.rs).
    pub hw_rt: bool,
    pub threads: usize,
    pub bands: usize,
    /// Triangles in the scene, and pieces that reached the raster stage.
    pub tris_in: usize,
    pub tris_kept: usize,
    /// Triangle groups: all, drawn (on screen), and drawn simplified.
    pub groups: usize,
    pub groups_drawn: usize,
    pub groups_simplified: usize,
    /// Triangles actually projected (after skipping groups and simplifying).
    pub tris_projected: usize,
    pub cull_ms: f32,
    pub edges_ms: f32,
    pub project_ms: f32,
    pub alloc_ms: f32,
    pub raster_ms: f32,
    pub axes_ms: f32,
    pub total_ms: f32,
    pub cpu_clear_ms: f32,
    pub cpu_tris_ms: f32,
    pub cpu_ghost_ms: f32,
    pub cpu_lines_ms: f32,
    pub cpu_down_ms: f32,
    /// Busiest worker in the raster stage, against the average: shows uneven bands.
    pub busiest_ms: f32,
    pub average_ms: f32,
}

/// Where a 3D point lands in a picture of size w x h, or None if behind the eye.
pub fn project(cam: &Camera, w: usize, h: usize, p: V3) -> Option<(f32, f32)> {
    let b = cam.basis();
    let half = (cam.fov.to_radians() / 2.0).tan();
    let d = p - b.eye;
    let (x, y, z) = (d.dot(b.right), d.dot(b.up), d.dot(b.fwd));
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    if cam.perspective {
        if z < 1e-4 {
            return None;
        }
        let focal = (h as f32 / 2.0) / half;
        Some((cx + x * focal / z, cy - y * focal / z))
    } else {
        let s = (h as f32 / 2.0) / (cam.dist * half);
        Some((cx + x * s, cy - y * s))
    }
}

impl Frame {
    /// The 3D point seen at pixel (x, y), if anything is there.
    pub fn point_at(&self, cam: &Camera, x: usize, y: usize) -> Option<V3> {
        if x >= self.w || y >= self.h || self.ids[y * self.w + x] == u32::MAX {
            return None;
        }
        let k = self.depth[y * self.w + x];
        let b = cam.basis();
        let half = (cam.fov.to_radians() / 2.0).tan();
        let (sx, sy) = (x as f32 + 0.5 - self.w as f32 / 2.0, self.h as f32 / 2.0 - (y as f32 + 0.5));
        if cam.perspective {
            if k <= 0.0 {
                return None;
            }
            let z = 1.0 / k;
            let focal = (self.h as f32 / 2.0) / half;
            Some(b.eye + b.right * (sx * z / focal) + b.up * (sy * z / focal) + b.fwd * z)
        } else {
            let s = (self.h as f32 / 2.0) / (cam.dist * half);
            Some(b.eye + b.right * (sx / s) + b.up * (sy / s) + b.fwd * (-k))
        }
    }

    pub fn id_at(&self, x: usize, y: usize) -> Option<u32> {
        if x < self.w && y < self.h {
            let id = self.ids[y * self.w + x];
            (id != u32::MAX).then_some(id)
        } else {
            None
        }
    }
}

/// A triangle ready for rasterizing, in screen pixels.
struct STri {
    x: [f32; 3],
    y: [f32; 3],
    k: [f32; 3],
    iw: [f32; 3],
    uv: [[f32; 2]; 3],
    /// Surface colour before lighting.
    base: [f32; 3],
    /// Lighting at each corner: brightness and highlight.
    shade: [f32; 3],
    spec: [f32; 3],
    /// The corners are lit differently (a curved surface).
    smooth: bool,
    tex: i8,
    obj: u32,
    bbox: [i32; 4],
    /// Texture level of detail: log2 of texels per screen pixel.
    lod: f32,
    /// Drawing styles: show the texture as pale grey.
    paper: bool,
    /// Opacity of the component; below 1 it is drawn in the see-through pass.
    alpha: f32,
}

struct Setup {
    b: Basis,
    perspective: bool,
    focal: f32,
    ortho_scale: f32,
    cx: f32,
    cy: f32,
    near: f32,
    rw: i32,
    rh: i32,
    key: V3,
    fill: V3,
    highlight: Option<u32>,
    /// Texel count of each texture, for picking the level of detail.
    texels: Vec<f32>,
    style: RenderStyle,
    opacity: Option<Arc<Vec<f32>>>,
}

/// Opacity at or above this is drawn as solid.
const SOLID: f32 = 0.995;
/// Opacity at or below this is not drawn at all.
const HIDDEN: f32 = 0.005;

impl Setup {
    /// Opacity of an object: the board is always solid.
    #[inline]
    fn alpha_of(&self, obj: u32) -> f32 {
        if obj == 0 {
            return 1.0;
        }
        self.opacity.as_ref().and_then(|o| o.get(obj as usize - 1).copied()).unwrap_or(1.0).clamp(0.0, 1.0)
    }

    /// How a group's bounding box looks from the camera: None when every
    /// triangle inside it would be skipped anyway (off screen, or covering no
    /// pixel centre). Otherwise its depth, for drawing near groups first, and
    /// screen pixels per scene unit at its nearest point (None when the box
    /// crosses the near plane).
    fn cluster_view(&self, lo: V3, hi: V3) -> Option<(f32, Option<f32>)> {
        let b = &self.b;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        let mut zmin = f32::MAX;
        for i in 0..8 {
            let p = V3 { x: if i & 1 == 0 { lo.x } else { hi.x }, y: if i & 2 == 0 { lo.y } else { hi.y }, z: if i & 4 == 0 { lo.z } else { hi.z } };
            let d = p - b.eye;
            let (vx, vy, vz) = (d.dot(b.right), d.dot(b.up), d.dot(b.fwd));
            zmin = zmin.min(vz);
            let (sx, sy) = if self.perspective {
                if vz < self.near {
                    let c = (lo + hi) * 0.5 - b.eye;
                    return Some((c.dot(b.fwd), None));
                }
                (self.cx + vx * self.focal / vz, self.cy - vy * self.focal / vz)
            } else {
                (self.cx + vx * self.ortho_scale, self.cy - vy * self.ortho_scale)
            };
            x0 = x0.min(sx);
            y0 = y0.min(sy);
            x1 = x1.max(sx);
            y1 = y1.max(sy);
        }
        // Same rule as for single triangles: which pixel centres can it reach?
        let minx = ((x0 - 0.5).ceil() as i32).max(0);
        let maxx = ((x1 - 0.5).floor() as i32).min(self.rw - 1);
        let miny = ((y0 - 0.5).ceil() as i32).max(0);
        let maxy = ((y1 - 0.5).floor() as i32).min(self.rh - 1);
        if minx > maxx || miny > maxy {
            return None;
        }
        let c = (lo + hi) * 0.5 - b.eye;
        let ppu = if self.perspective { self.focal / zmin.max(self.near) } else { self.ortho_scale };
        Some((c.dot(b.fwd), Some(ppu)))
    }

    /// Project one triangle (with near-plane clipping) and push the visible pieces.
    #[inline]
    fn push(&self, t: &Tri, n: V3, corners: Option<&[V3; 3]>, out: &mut Vec<STri>) {
        let alpha = self.alpha_of(t.obj);
        if alpha <= HIDDEN {
            return;
        }
        let b = &self.b;
        let (base, lit) = self.light(t, n, corners);
        let smooth = lit[0] != lit[1] || lit[0] != lit[2];
        // Each vertex: view position, texture position, and (brightness, highlight).
        let mut vs = [(v3(0.0, 0.0, 0.0), [0.0f32; 2], [0.0f32; 2]); 4];
        for i in 0..3 {
            let d = t.p[i] - b.eye;
            vs[i] = (v3(d.dot(b.right), d.dot(b.up), d.dot(b.fwd)), t.uv[i], lit[i]);
        }
        let mut count = 3;
        if self.perspective {
            let behind = (0..3).filter(|&i| vs[i].0.z < self.near).count();
            if behind == 3 {
                return;
            }
            if behind > 0 {
                let mut clipped = [(v3(0.0, 0.0, 0.0), [0.0f32; 2], [0.0f32; 2]); 4];
                let mut m = 0;
                let mix = |a: [f32; 2], c: [f32; 2], s: f32| [a[0] + (c[0] - a[0]) * s, a[1] + (c[1] - a[1]) * s];
                for i in 0..3 {
                    let (a, ua, la) = vs[i];
                    let (c, uc, lc) = vs[(i + 1) % 3];
                    let (ina, inc) = (a.z >= self.near, c.z >= self.near);
                    if ina && m < 4 {
                        clipped[m] = (a, ua, la);
                        m += 1;
                    }
                    if ina != inc && m < 4 {
                        let s = (self.near - a.z) / (c.z - a.z);
                        clipped[m] = (a + (c - a) * s, mix(ua, uc, s), mix(la, lc, s));
                        m += 1;
                    }
                }
                vs = clipped;
                count = m;
                if count < 3 {
                    return;
                }
            }
        }
        // Project.
        let mut sx = [0.0f32; 4];
        let mut sy = [0.0f32; 4];
        let mut sk = [0.0f32; 4];
        let mut siw = [0.0f32; 4];
        for i in 0..count {
            let p = vs[i].0;
            if self.perspective {
                let iw = 1.0 / p.z;
                sx[i] = self.cx + p.x * self.focal * iw;
                sy[i] = self.cy - p.y * self.focal * iw;
                sk[i] = iw;
                siw[i] = iw;
            } else {
                sx[i] = self.cx + p.x * self.ortho_scale;
                sy[i] = self.cy - p.y * self.ortho_scale;
                sk[i] = -p.z;
                siw[i] = 1.0;
            }
        }
        for j in 1..count - 1 {
            let idx = [0, j, j + 1];
            let x = idx.map(|i| sx[i]);
            let y = idx.map(|i| sy[i]);
            // Pixel centres covered by the bounding box; tiny or off-screen triangles cost nothing.
            let minx = ((x[0].min(x[1]).min(x[2]) - 0.5).ceil() as i32).max(0);
            let maxx = ((x[0].max(x[1]).max(x[2]) - 0.5).floor() as i32).min(self.rw - 1);
            let miny = ((y[0].min(y[1]).min(y[2]) - 0.5).ceil() as i32).max(0);
            let maxy = ((y[0].max(y[1]).max(y[2]) - 0.5).floor() as i32).min(self.rh - 1);
            if minx > maxx || miny > maxy {
                continue;
            }
            let lod = if t.tex >= 0 {
                let uv = idx.map(|i| vs[i].1);
                let uv_area = ((uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[2][0] - uv[0][0]) * (uv[1][1] - uv[0][1])).abs()
                    * self.texels.get(t.tex as usize).copied().unwrap_or(1.0);
                let px_area = ((x[1] - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (y[1] - y[0])).abs();
                0.5 * (uv_area / px_area.max(1e-6)).max(1e-12).log2()
            } else {
                0.0
            };
            out.push(STri {
                x,
                y,
                k: idx.map(|i| sk[i]),
                iw: idx.map(|i| siw[i]),
                uv: idx.map(|i| vs[i].1),
                base,
                shade: idx.map(|i| vs[i].2[0]),
                spec: idx.map(|i| vs[i].2[1]),
                smooth,
                tex: t.tex,
                obj: t.obj,
                bbox: [minx, miny, maxx, maxy],
                lod,
                paper: matches!(self.style, RenderStyle::HiddenLine | RenderStyle::Wireframe),
                alpha,
            });
        }
    }

    /// Surface colour, and (brightness, highlight) at each corner: from the
    /// corner normals on curved surfaces, else from the face normal.
    fn light(&self, t: &Tri, n: V3, corners: Option<&[V3; 3]>) -> ([f32; 3], [[f32; 2]; 3]) {
        if matches!(self.style, RenderStyle::HiddenLine | RenderStyle::Wireframe) {
            // Paper-white surfaces; printing stays as grey lettering.
            let c = if t.shine == DECAL {
                [0.30; 3]
            } else if self.highlight == Some(t.obj) && t.obj != 0 {
                [0.80, 0.90, 1.0]
            } else {
                [1.0; 3]
            };
            return (c, [[1.0, 0.0]; 3]);
        }
        let b = &self.b;
        // One view direction for the whole picture: the two triangles of a flat
        // face must get exactly the same shade.
        let view = -b.fwd;
        // The side facing the viewer is lit; corner normals follow their face.
        let flip = n.dot(view) < 0.0;
        let hv = (self.key + view).norm();
        let at = |n: V3| {
            let n = if flip { -n } else { n };
            let shade = 0.30 + 0.62 * n.dot(self.key).max(0.0) + 0.22 * n.dot(self.fill).max(0.0) + 0.10 * n.dot(view).max(0.0);
            let spec = if t.shine > 0.0 { t.shine * n.dot(hv).max(0.0).powi(28) } else { 0.0 };
            [shade, spec]
        };
        let lit = match corners {
            Some(c) if c[0] != c[1] || c[0] != c[2] || c[0] != n => c.map(at),
            _ => [at(n); 3],
        };
        let mut c = t.color;
        if self.highlight == Some(t.obj) && t.obj != 0 {
            c = [c[0] * 0.45 + 0.20, c[1] * 0.45 + 0.55, c[2] * 0.45 + 0.85];
        }
        (c, lit)
    }
}

pub fn tri_normal(t: &Tri) -> V3 {
    (t.p[1] - t.p[0]).cross(t.p[2] - t.p[0]).norm()
}

/// Memory kept from one picture to the next, so a frame does not have to ask
/// the system for tens of megabytes again (and wait for it to be zeroed).
struct Scratch {
    /// Groups on screen this frame: (group, simplified level or -1, depth, triangles).
    vis: Vec<(u32, i8, f32, u32)>,
    /// Pieces of work of the projection stage: a range of `vis` each.
    ranges: Vec<(usize, usize)>,
    /// Projected triangles of each piece, and which of them fall in each band.
    tasks: Vec<(Vec<STri>, Vec<Vec<u32>>)>,
    line_bins: Vec<Vec<u32>>,
}

static SCRATCH: std::sync::Mutex<Scratch> = std::sync::Mutex::new(Scratch { vis: Vec::new(), ranges: Vec::new(), tasks: Vec::new(), line_bins: Vec::new() });

/// One worker thread's band buffers, kept for the life of the thread.
#[derive(Default)]
struct BandBuf {
    color: Vec<u32>,
    depth: Vec<f32>,
    ids: Vec<u32>,
    gcolor: Vec<u32>,
    gdepth: Vec<f32>,
    gids: Vec<u32>,
    galpha: Vec<f32>,
}

thread_local! {
    static BAND: std::cell::RefCell<BandBuf> = std::cell::RefCell::new(BandBuf::default());
}

/// Draw the scene. `details` holds optional sharper patches, one slot per texture.
pub fn render(scene: &Scene, details: &[Option<Arc<Detail>>], cam: &Camera, w: usize, h: usize, opts: &RenderOptions) -> Frame {
    render_into(scene, details, cam, w, h, opts, None)
}

/// Like `render`, reusing the buffers of an earlier frame that is no longer needed.
pub fn render_into(scene: &Scene, details: &[Option<Arc<Detail>>], cam: &Camera, w: usize, h: usize, opts: &RenderOptions, reuse: Option<Frame>) -> Frame {
    use rayon::prelude::*;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    let t_start = Instant::now();
    let ms = |t: Instant| t.elapsed().as_secs_f32() * 1000.0;
    let mut stats = RenderStats { tris_in: scene.tris.len(), ..Default::default() };
    let ss = opts.supersample.max(1);
    let (rw, rh) = (w * ss, h * ss);
    let b = cam.basis();
    let half = (cam.fov.to_radians() / 2.0).tan();
    let setup = Setup {
        perspective: cam.perspective,
        focal: (rh as f32 / 2.0) / half,
        ortho_scale: (rh as f32 / 2.0) / (cam.dist * half),
        cx: rw as f32 / 2.0,
        cy: rh as f32 / 2.0,
        near: (cam.dist * 0.01).max(0.02),
        rw: rw as i32,
        rh: rh as i32,
        // Lights follow the camera, like a photographer's lamps.
        key: (b.up * 0.75 - b.right * 0.45 - b.fwd * 0.55).norm(),
        fill: (b.right * 0.6 - b.fwd * 0.5 - b.up * 0.2).norm(),
        highlight: opts.highlight,
        texels: scene.textures.iter().map(|t| (t.w * t.h) as f32).collect(),
        style: opts.style,
        opacity: opts.opacity.clone(),
        b,
    };
    // A see-through pass is only needed when some component is partly transparent
    // (and never in wireframe, which draws no surfaces).
    let ghosts = opts.style != RenderStyle::Wireframe
        && opts.opacity.as_ref().map(|o| o.iter().any(|&a| a > HIDDEN && a < SOLID)).unwrap_or(false);
    let t = Instant::now();
    let lines = if opts.style == RenderStyle::Solid { Vec::new() } else { project_edges(scene, &setup, opts, ss) };
    stats.edges_ms = ms(t);

    // The worker threads live in one pool for the whole program.
    let threads = rayon::current_num_threads().max(1);
    // Many thin bands, handed out busiest first, so no thread is left with
    // most of the board while the others wait. Bands are a whole number of
    // output rows so each worker can also downsample its own band.
    let band = (rh.div_ceil(threads * 6).max(8)).div_ceil(ss) * ss;
    let nbands = rh.div_ceil(band);
    stats.threads = threads;
    stats.bands = nbands;

    // Kept memory; a second picture drawn at the same time gets its own.
    let mut guard = SCRATCH.try_lock().ok();
    let mut own = Scratch { vis: Vec::new(), ranges: Vec::new(), tasks: Vec::new(), line_bins: Vec::new() };
    let Scratch { vis, ranges, tasks, line_bins } = match guard.as_deref_mut() {
        Some(s) => s,
        None => &mut own,
    };

    // Stage 1: skip groups of triangles that cannot show, choose simplified
    // copies for far ones, and sort the rest nearest first so hidden pixels
    // fail the depth test before any texture is sampled.
    let t = Instant::now();
    let cl = scene.clusters();
    vis.clear();
    for (ci, c) in cl.list.iter().enumerate() {
        if setup.alpha_of(c.obj) <= HIDDEN {
            continue;
        }
        let Some((depth, ppu)) = setup.cluster_view(c.min, c.max) else { continue };
        let mut level = -1i8;
        if let (true, Some(ppu)) = (opts.lod, ppu) {
            // Coarsest copy whose merged vertices move less than half a pixel.
            for (li, &(_, _, cell)) in c.lods.iter().enumerate().rev() {
                if cell * ppu <= 0.5 {
                    level = li as i8;
                    break;
                }
            }
        }
        let n = if level >= 0 {
            let (s, e, _) = c.lods[level as usize];
            e - s
        } else {
            c.end - c.start
        };
        vis.push((ci as u32, level, depth, n));
    }
    vis.sort_unstable_by(|a, b| a.2.total_cmp(&b.2));
    stats.groups = cl.list.len();
    stats.groups_drawn = vis.len();
    stats.groups_simplified = vis.iter().filter(|v| v.1 >= 0).count();
    let total: usize = vis.iter().map(|v| v.3 as usize).sum();
    stats.tris_projected = total;
    // Pieces of roughly equal work, in near-to-far order.
    let target = (total / (threads * 4)).max(2048);
    ranges.clear();
    let (mut a, mut acc) = (0usize, 0usize);
    for (i, v) in vis.iter().enumerate() {
        acc += v.3 as usize;
        if acc >= target {
            ranges.push((a, i + 1));
            a = i + 1;
            acc = 0;
        }
    }
    if a < vis.len() {
        ranges.push((a, vis.len()));
    }
    while tasks.len() < ranges.len() {
        tasks.push((Vec::new(), Vec::new()));
    }
    stats.cull_ms = ms(t);

    // Stage 2 (parallel): project the triangles of each piece and sort them into bands.
    let t = Instant::now();
    {
        let (vis, cl, setup) = (&*vis, &cl, &setup);
        tasks[..ranges.len()].par_iter_mut().zip(ranges.par_iter()).for_each(|((out, bins), &(a, b))| {
            out.clear();
            for &(ci, level, _, _) in &vis[a..b] {
                let c = &cl.list[ci as usize];
                if level >= 0 {
                    let (s, e, _) = c.lods[level as usize];
                    for j in s as usize..e as usize {
                        setup.push(&cl.lod_tris[j], cl.lod_normals[j], cl.lod_corners.get(j), out);
                    }
                } else {
                    for &ti in &cl.order[c.start as usize..c.end as usize] {
                        let tri = &scene.tris[ti as usize];
                        let n = scene.normals.get(ti as usize).copied().unwrap_or_else(|| tri_normal(tri));
                        setup.push(tri, n, scene.corners.get(ti as usize), out);
                    }
                }
            }
            bins.resize_with(nbands, Vec::new);
            bins.truncate(nbands);
            bins.iter_mut().for_each(|b| b.clear());
            for (i, t) in out.iter().enumerate() {
                let b0 = t.bbox[1] as usize / band;
                let b1 = (t.bbox[3] as usize / band).min(nbands - 1);
                for bin in &mut bins[b0..=b1] {
                    bin.push(i as u32);
                }
            }
        });
    }
    let parts = &tasks[..ranges.len()];
    stats.project_ms = ms(t);
    stats.tris_kept = parts.iter().map(|p| p.0.len()).sum();

    line_bins.resize_with(nbands, Vec::new);
    line_bins.truncate(nbands);
    line_bins.iter_mut().for_each(|b| b.clear());
    for (i, l) in lines.iter().enumerate() {
        let b0 = (l.bbox[1].max(0) as usize / band).min(nbands - 1);
        let b1 = (l.bbox[3].max(0) as usize / band).min(nbands - 1);
        for bin in &mut line_bins[b0..=b1] {
            bin.push(i as u32);
        }
    }
    let line_ctx = LineCtx {
        ink: pack(opts.ink),
        half_w: (opts.line_width * ss as f32 * 0.5).max(0.5),
        depth_test: opts.style != RenderStyle::Wireframe,
        perspective: cam.perspective,
        tol: cam.dist * 0.004,
    };
    let write_color = opts.style != RenderStyle::Wireframe;

    // Output buffers: the earlier frame's, when given. Every pixel is written
    // below, so they need no clearing.
    let t = Instant::now();
    let (mut bgra, mut out_ids, mut out_depth) = match reuse {
        Some(f) => (f.bgra, f.ids, f.depth),
        None => (Vec::new(), Vec::new(), Vec::new()),
    };
    bgra.resize(w * h * 4, 0);
    out_ids.resize(w * h, u32::MAX);
    out_depth.resize(w * h, f32::NEG_INFINITY);
    let out_rows = band / ss;
    stats.alloc_ms = ms(t);

    // Stage 3 (parallel): each band clears, rasterizes and downsamples itself.
    let t = Instant::now();
    // Time of each step summed over the workers, in microseconds:
    // clear, triangles, see-through, lines, downsample.
    let cpu: [AtomicU64; 5] = Default::default();
    let busy: Vec<AtomicU64> = (0..threads + 1).map(|_| AtomicU64::new(0)).collect();
    {
        let textures = &scene.textures;
        let details: Vec<Option<&Detail>> = (0..textures.len()).map(|i| details.get(i).and_then(|d| d.as_deref())).collect();
        let details = &details;
        let jobs: Vec<std::sync::Mutex<Option<(&mut [u8], &mut [u32], &mut [f32])>>> = bgra
            .chunks_mut(out_rows * w * 4)
            .zip(out_ids.chunks_mut(out_rows * w))
            .zip(out_depth.chunks_mut(out_rows * w))
            .map(|((a, b), c)| std::sync::Mutex::new(Some((a, b, c))))
            .collect();
        // Busiest bands first.
        let mut order: Vec<(usize, usize)> = (0..nbands)
            .map(|bi| (bi, parts.iter().map(|p| p.1[bi].len()).sum::<usize>() + line_bins[bi].len() * 4))
            .collect();
        order.sort_unstable_by(|a, b| b.1.cmp(&a.1));
        let (lines, line_bins, line_ctx, jobs, cpu, busy) = (&lines, &*line_bins, &line_ctx, &jobs, &cpu, &busy);
        order.par_iter().with_max_len(1).for_each(|&(bi, _)| {
            let Some((out_px, out_id, out_dp)) = jobs[bi].lock().unwrap().take() else { return };
            let us = |t: Instant| t.elapsed().as_micros() as u64;
            let t_band = Instant::now();
            BAND.with(|cell| {
                let mut bb = cell.borrow_mut();
                let BandBuf { color, depth, ids, gcolor, gdepth, gids, galpha } = &mut *bb;
                let t = Instant::now();
                let y0 = bi * band;
                let rows = band.min(rh - y0);
                let n = rows * rw;
                color.clear();
                depth.clear();
                ids.clear();
                depth.resize(n, f32::NEG_INFINITY);
                ids.resize(n, u32::MAX);
                color.reserve(n);
                for j in 0..rows {
                    let t = (y0 + j) as f32 / (rh.max(2) - 1) as f32;
                    let px = pack([
                        opts.bg_top[0] * (1.0 - t) + opts.bg_bottom[0] * t,
                        opts.bg_top[1] * (1.0 - t) + opts.bg_bottom[1] * t,
                        opts.bg_top[2] * (1.0 - t) + opts.bg_bottom[2] * t,
                    ]);
                    color.extend(std::iter::repeat_n(px, rw));
                }
                cpu[0].fetch_add(us(t), Relaxed);
                let t = Instant::now();
                for (stris, bins) in parts {
                    raster_band(stris, &bins[bi], textures, details, rw, y0, rows, color, depth, ids, write_color, None);
                }
                cpu[1].fetch_add(us(t), Relaxed);
                let t = Instant::now();
                if ghosts {
                    // See-through components: keep only their nearest surface in
                    // front of the solid picture, then blend it over by its opacity.
                    gcolor.clear();
                    gcolor.resize(n, 0);
                    gdepth.clear();
                    gdepth.resize(n, f32::NEG_INFINITY);
                    gids.clear();
                    gids.resize(n, u32::MAX);
                    galpha.clear();
                    galpha.resize(n, 0.0);
                    for (stris, bins) in parts {
                        raster_band(stris, &bins[bi], textures, details, rw, y0, rows, gcolor, gdepth, gids, true, Some((depth, galpha)));
                    }
                    for i in 0..n {
                        if gdepth[i].is_finite() {
                            color[i] = blend(color[i], gcolor[i], galpha[i]);
                            if galpha[i] >= 0.5 {
                                ids[i] = gids[i];
                            }
                        }
                    }
                }
                cpu[2].fetch_add(us(t), Relaxed);
                let t = Instant::now();
                raster_lines(lines, &line_bins[bi], line_ctx, rw, y0, rows, color, depth);
                cpu[3].fetch_add(us(t), Relaxed);
                let t = Instant::now();
                downsample(color, ids, depth, rw, rows, ss, w, out_px, out_id, out_dp);
                cpu[4].fetch_add(us(t), Relaxed);
            });
            let k = rayon::current_thread_index().unwrap_or(threads).min(threads);
            busy[k].fetch_add(us(t_band), Relaxed);
        });
    }
    stats.raster_ms = ms(t);
    let sum = |k: usize| cpu[k].load(Relaxed) as f32 / 1000.0;
    stats.cpu_clear_ms = sum(0);
    stats.cpu_tris_ms = sum(1);
    stats.cpu_ghost_ms = sum(2);
    stats.cpu_lines_ms = sum(3);
    stats.cpu_down_ms = sum(4);
    let busy: Vec<u64> = busy.iter().map(|b| b.load(Relaxed)).filter(|&b| b > 0).collect();
    stats.busiest_ms = busy.iter().max().copied().unwrap_or(0) as f32 / 1000.0;
    stats.average_ms = busy.iter().sum::<u64>() as f32 / 1000.0 / busy.len().max(1) as f32;
    drop(guard);

    let t = Instant::now();
    if opts.axes {
        draw_axes(&mut bgra, w, h, &setup.b);
    }
    stats.axes_ms = ms(t);
    stats.total_ms = ms(t_start);
    Frame { w, h, bgra, ids: out_ids, depth: out_depth, stats }
}

/// An edge line ready for drawing, in supersampled screen pixels.
struct SLine {
    x: [f32; 2],
    y: [f32; 2],
    k: [f32; 2],
    bbox: [i32; 4],
    /// Opacity of the component the line belongs to.
    alpha: f32,
}

struct LineCtx {
    ink: u32,
    half_w: f32,
    depth_test: bool,
    perspective: bool,
    /// How far behind a surface a line may lie and still show, in scene units.
    tol: f32,
}

/// Pick the edges this view shows and project them.
fn project_edges(scene: &Scene, setup: &Setup, opts: &RenderOptions, ss: usize) -> Vec<SLine> {
    use rayon::prelude::*;
    let edges = scene.edges();
    let threads = rayon::current_num_threads().max(1);
    let chunk = edges.len().div_ceil(threads * 2).max(1);
    let pad = (opts.line_width * ss as f32).ceil() as i32 + 1;
    let b = &setup.b;
    let parts: Vec<Vec<SLine>> = {
        edges
            .par_chunks(chunk)
            .map(|es| {
                {
                    let mut out = Vec::new();
                    for e in es {
                        let alpha = setup.alpha_of(e.obj);
                        if alpha <= HIDDEN {
                            continue;
                        }
                        if !e.hard {
                            // A silhouette: one face looks at us, the other away.
                            let v = if setup.perspective { b.eye - (e.a + e.b) * 0.5 } else { -b.fwd };
                            if e.n1.dot(v) * e.n2.dot(v) > 0.0 {
                                continue;
                            }
                        }
                        let ca = e.a - b.eye;
                        let cb = e.b - b.eye;
                        let mut pa = v3(ca.dot(b.right), ca.dot(b.up), ca.dot(b.fwd));
                        let mut pb = v3(cb.dot(b.right), cb.dot(b.up), cb.dot(b.fwd));
                        if setup.perspective {
                            if pa.z < setup.near && pb.z < setup.near {
                                continue;
                            }
                            if pa.z < setup.near {
                                pa = pa + (pb - pa) * ((setup.near - pa.z) / (pb.z - pa.z));
                            } else if pb.z < setup.near {
                                pb = pb + (pa - pb) * ((setup.near - pb.z) / (pa.z - pb.z));
                            }
                        }
                        let proj = |p: V3| -> (f32, f32, f32) {
                            if setup.perspective {
                                let iw = 1.0 / p.z;
                                (setup.cx + p.x * setup.focal * iw, setup.cy - p.y * setup.focal * iw, iw)
                            } else {
                                (setup.cx + p.x * setup.ortho_scale, setup.cy - p.y * setup.ortho_scale, -p.z)
                            }
                        };
                        let (x0, y0, k0) = proj(pa);
                        let (x1, y1, k1) = proj(pb);
                        let bbox = [
                            (x0.min(x1).floor() as i32 - pad).max(0),
                            (y0.min(y1).floor() as i32 - pad).max(0),
                            (x0.max(x1).ceil() as i32 + pad).min(setup.rw - 1),
                            (y0.max(y1).ceil() as i32 + pad).min(setup.rh - 1),
                        ];
                        if bbox[0] > bbox[2] || bbox[1] > bbox[3] {
                            continue;
                        }
                        out.push(SLine { x: [x0, x1], y: [y0, y1], k: [k0, k1], bbox, alpha });
                    }
                    out
                }
            })
            .collect()
    };
    parts.into_iter().flatten().collect()
}

/// Draw the edge lines that cross one band, hiding the parts behind surfaces.
#[allow(clippy::too_many_arguments)]
fn raster_lines(lines: &[SLine], list: &[u32], c: &LineCtx, rw: usize, y0: usize, rows: usize, color: &mut [u32], depth: &[f32]) {
    let (yb0, yb1) = (y0 as f32, (y0 + rows) as f32);
    let r = c.half_w;
    for &li in list {
        let l = &lines[li as usize];
        let (dx, dy) = (l.x[1] - l.x[0], l.y[1] - l.y[0]);
        let len = dx.abs().max(dy.abs());
        // Only walk the part of the line inside this band.
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        if dy.abs() > 1e-6 {
            let ta = (yb0 - r - 1.0 - l.y[0]) / dy;
            let tb = (yb1 + r + 1.0 - l.y[0]) / dy;
            t0 = t0.max(ta.min(tb));
            t1 = t1.min(ta.max(tb));
        } else if l.y[0] < yb0 - r - 1.0 || l.y[0] > yb1 + r + 1.0 {
            continue;
        }
        if t0 > t1 {
            continue;
        }
        let steps = ((len * (t1 - t0)) * 2.0).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let t = t0 + (t1 - t0) * i as f32 / steps as f32;
            let (px, py) = (l.x[0] + dx * t, l.y[0] + dy * t);
            let k = l.k[0] + (l.k[1] - l.k[0]) * t;
            let ya = ((py - r).round() as i32).max(y0 as i32);
            let yb = ((py + r).round() as i32 - 1).min((y0 + rows) as i32 - 1);
            let xa = ((px - r).round() as i32).max(0);
            let xb = ((px + r).round() as i32 - 1).min(rw as i32 - 1);
            for yy in ya..=yb {
                let row = (yy as usize - y0) * rw;
                for xx in xa..=xb {
                    let idx = row + xx as usize;
                    if c.depth_test {
                        let d = depth[idx];
                        if d.is_finite() {
                            let tol = if c.perspective { c.tol * d * d } else { c.tol };
                            if k < d - tol {
                                continue;
                            }
                        }
                    }
                    color[idx] = if l.alpha >= SOLID { c.ink } else { blend(color[idx], c.ink, l.alpha) };
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn downsample(color: &[u32], ids: &[u32], depth: &[f32], rw: usize, rows: usize, ss: usize, w: usize, out: &mut [u8], out_ids: &mut [u32], out_depth: &mut [f32]) {
    if ss == 1 {
        // Straight copy, row by row (the compiler turns these into wide copies).
        let n = rows * w;
        out_ids[..n].copy_from_slice(&ids[..n]);
        out_depth[..n].copy_from_slice(&depth[..n]);
        for (o, &p) in out[..n * 4].chunks_exact_mut(4).zip(&color[..n]) {
            // p is 0x00BBGGRR; the picture wants bytes B, G, R, 255.
            o.copy_from_slice(&((p.swap_bytes() >> 8) | 0xff00_0000).to_le_bytes());
        }
        return;
    }
    let inv = 1.0 / (ss * ss) as f32;
    for y in 0..rows / ss {
        for x in 0..w {
            let o = (y * w + x) * 4;
            let mut acc = [0u32; 3];
            for sy in 0..ss {
                let row = (y * ss + sy) * rw + x * ss;
                for sx in 0..ss {
                    let p = color[row + sx];
                    acc[0] += p & 0xff;
                    acc[1] += (p >> 8) & 0xff;
                    acc[2] += (p >> 16) & 0xff;
                }
            }
            out[o] = (acc[2] as f32 * inv) as u8;
            out[o + 1] = (acc[1] as f32 * inv) as u8;
            out[o + 2] = (acc[0] as f32 * inv) as u8;
            out[o + 3] = 255;
            out_ids[y * w + x] = ids[(y * ss + ss / 2) * rw + x * ss + ss / 2];
            out_depth[y * w + x] = depth[(y * ss + ss / 2) * rw + x * ss + ss / 2];
        }
    }
}

/// Mix two packed colours: `a` covered by `b` at opacity `t`.
#[inline]
fn blend(a: u32, b: u32, t: f32) -> u32 {
    let t = (t.clamp(0.0, 1.0) * 256.0) as u32;
    let s = 256 - t;
    let ch = |sh: u32| ((((a >> sh) & 0xff) * s + ((b >> sh) & 0xff) * t) >> 8) << sh;
    ch(0) | ch(8) | ch(16)
}

#[inline]
fn pack(c: [f32; 3]) -> u32 {
    let r = (c[0].clamp(0.0, 1.0) * 255.0) as u32;
    let g = (c[1].clamp(0.0, 1.0) * 255.0) as u32;
    let b = (c[2].clamp(0.0, 1.0) * 255.0) as u32;
    r | (g << 8) | (b << 16)
}

#[allow(clippy::too_many_arguments)]
fn raster_band(
    stris: &[STri],
    list: &[u32],
    textures: &[Arc<Texture>],
    details: &[Option<&Detail>],
    rw: usize,
    y0: usize,
    rows: usize,
    color: &mut [u32],
    depth: &mut [f32],
    ids: &mut [u32],
    write_color: bool,
    // The see-through pass: depth of the solid picture (surfaces must be in
    // front of it) and where to note each pixel's opacity. None: solid pass.
    mut ghost: Option<(&[f32], &mut [f32])>,
) {
    let y1 = (y0 + rows) as i32 - 1;
    for &ti in list {
        let t = &stris[ti as usize];
        if (t.alpha < SOLID) != ghost.is_some() {
            continue;
        }
        let area = (t.x[1] - t.x[0]) * (t.y[2] - t.y[0]) - (t.x[2] - t.x[0]) * (t.y[1] - t.y[0]);
        if area.abs() < 1e-10 {
            continue;
        }
        let inv = 1.0 / area;
        // Barycentric weights of corners 1 and 2, measured from corner 0 so the
        // numbers stay small and depth stays precise even for big triangles.
        let (ex1, ey1) = (t.x[1] - t.x[0], t.y[1] - t.y[0]);
        let (ex2, ey2) = (t.x[2] - t.x[0], t.y[2] - t.y[0]);
        let (a1, b1) = (ey2 * inv, -ex2 * inv);
        let (a2, b2) = (-ey1 * inv, ex1 * inv);
        let (kk0, dk1, dk2) = (t.k[0], t.k[1] - t.k[0], t.k[2] - t.k[0]);
        let tex = if t.tex >= 0 { textures.get(t.tex as usize).map(|a| a.as_ref()) } else { None };
        // The sharper patch only matters where the face texture is being enlarged.
        let detail = if t.tex >= 0 && t.lod < 0.5 { details.get(t.tex as usize).copied().flatten() } else { None };
        let lod = t.lod;
        let paper = t.paper;
        let lit_px = |shade: f32, spec: f32| pack([t.base[0] * shade + spec, t.base[1] * shade + spec, t.base[2] * shade + spec]);
        let flat_px = lit_px(t.shade[0], t.spec[0]);
        let smooth = t.smooth;
        let ys = t.bbox[1].max(y0 as i32);
        let ye = t.bbox[3].min(y1);
        // Slightly inclusive edges close hairline cracks between neighbouring triangles.
        const EPS: f32 = -4e-5;
        for py in ys..=ye {
            let dy = py as f32 + 0.5 - t.y[0];
            let row = (py as usize - y0) * rw;
            let (r1, r2) = (b1 * dy, b2 * dy);
            let mut entered = false;
            for px in t.bbox[0]..=t.bbox[2] {
                let dx = px as f32 + 0.5 - t.x[0];
                let cw1 = a1 * dx + r1;
                let cw2 = a2 * dx + r2;
                let cw0 = 1.0 - cw1 - cw2;
                if cw0 < EPS || cw1 < EPS || cw2 < EPS {
                    if entered {
                        break;
                    }
                    continue;
                }
                entered = true;
                let k = kk0 + cw1 * dk1 + cw2 * dk2;
                let i = row + px as usize;
                if k <= depth[i] {
                    continue;
                }
                if let Some((solid, _)) = &ghost {
                    if k <= solid[i] {
                        continue;
                    }
                }
                if !write_color {
                    depth[i] = k;
                    ids[i] = t.obj;
                    continue;
                }
                // Perspective-correct weights of the three corners.
                let persp = || {
                    let p0 = cw0 * t.iw[0];
                    let p1 = cw1 * t.iw[1];
                    let p2 = cw2 * t.iw[2];
                    let s = 1.0 / (p0 + p1 + p2);
                    (p0 * s, p1 * s, p2 * s)
                };
                let pxv = if let Some(tex) = tex {
                    let (p0, p1, p2) = persp();
                    let u = p0 * t.uv[0][0] + p1 * t.uv[1][0] + p2 * t.uv[2][0];
                    let v = p0 * t.uv[0][1] + p1 * t.uv[1][1] + p2 * t.uv[2][1];
                    let c = match detail.and_then(|d| d.sample(u, v, lod)) {
                        Some(c) => c,
                        None => tex.sample(u, v, lod),
                    };
                    match c {
                        // Drawing styles: the board artwork fades to a pale grey.
                        Some(c) if paper => {
                            let l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
                            let g = 0.84 + 0.16 * l;
                            pack([g, g, g])
                        }
                        Some(c) => {
                            let (shade, spec) = if smooth {
                                (p0 * t.shade[0] + p1 * t.shade[1] + p2 * t.shade[2], p0 * t.spec[0] + p1 * t.spec[1] + p2 * t.spec[2])
                            } else {
                                (t.shade[0], t.spec[0])
                            };
                            pack([c[0] * shade + spec, c[1] * shade + spec, c[2] * shade + spec])
                        }
                        None => continue,
                    }
                } else if smooth {
                    let (p0, p1, p2) = persp();
                    lit_px(p0 * t.shade[0] + p1 * t.shade[1] + p2 * t.shade[2], p0 * t.spec[0] + p1 * t.spec[1] + p2 * t.spec[2])
                } else {
                    flat_px
                };
                depth[i] = k;
                color[i] = pxv;
                ids[i] = t.obj;
                if let Some((_, alpha)) = &mut ghost {
                    alpha[i] = t.alpha;
                }
            }
        }
    }
}

pub fn draw_axes(bgra: &mut [u8], w: usize, h: usize, b: &Basis) {
    let origin = (46.0f32, h as f32 - 46.0);
    let len = 30.0f32;
    let axes = [
        (v3(1.0, 0.0, 0.0), [0.95, 0.30, 0.30], 'X'),
        (v3(0.0, 1.0, 0.0), [0.35, 0.85, 0.35], 'Y'),
        (v3(0.0, 0.0, 1.0), [0.35, 0.55, 1.0], 'Z'),
    ];
    // Draw the axes pointing away from the viewer first.
    let mut order: Vec<_> = axes.iter().collect();
    order.sort_by(|a, c| c.0.dot(b.fwd).partial_cmp(&a.0.dot(b.fwd)).unwrap());
    for (dir, col, letter) in order {
        let px = pack(*col);
        let ex = origin.0 + dir.dot(b.right) * len;
        let ey = origin.1 - dir.dot(b.up) * len;
        line(bgra, w, h, origin, (ex, ey), 1.4, px);
        let lx = origin.0 + dir.dot(b.right) * (len + 10.0);
        let ly = origin.1 - dir.dot(b.up) * (len + 10.0);
        let st = crate::font::TextStyle { height: 9.0, width: 9.0, halign: 0, valign: 0, mirror: false };
        for pl in crate::font::layout(&letter.to_string(), &st) {
            for seg in pl.windows(2) {
                line(bgra, w, h, (lx + seg[0].0 as f32, ly + seg[0].1 as f32), (lx + seg[1].0 as f32, ly + seg[1].1 as f32), 0.9, px);
            }
        }
    }
}

fn line(bgra: &mut [u8], w: usize, h: usize, a: (f32, f32), b: (f32, f32), r: f32, px: u32) {
    let minx = (a.0.min(b.0) - r).floor().max(0.0) as usize;
    let maxx = (a.0.max(b.0) + r).ceil().min(w as f32 - 1.0).max(0.0) as usize;
    let miny = (a.1.min(b.1) - r).floor().max(0.0) as usize;
    let maxy = (a.1.max(b.1) + r).ceil().min(h as f32 - 1.0).max(0.0) as usize;
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    for y in miny..=maxy {
        for x in minx..=maxx {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let t = if l2 > 1e-6 { (((fx - a.0) * dx + (fy - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let (qx, qy) = (a.0 + t * dx - fx, a.1 + t * dy - fy);
            if qx * qx + qy * qy <= r * r {
                let o = (y * w + x) * 4;
                bgra[o] = ((px >> 16) & 0xff) as u8;
                bgra[o + 1] = ((px >> 8) & 0xff) as u8;
                bgra[o + 2] = (px & 0xff) as u8;
            }
        }
    }
}
