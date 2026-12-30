//! Path tracing with the graphics card's ray-tracing hardware, through wgpu
//! ray queries. wgpu picks the graphics interface of the running platform:
//! Vulkan or Direct3D 12 on Windows and Linux (Snapdragon/Adreno, NVIDIA,
//! AMD, Intel), Metal on Apple computers. The graphics driver builds the
//! acceleration structure and finds the ray hits, which is far faster than
//! the hand-written traversal of gpu_pt.hlsl (see docs/PATHTRACERS.md).
//!
//! The shader (hwrt.wgsl) follows gpu_pt.hlsl, so the picture is the same.
//! `trace` adds samples to a running average while the view stays the same
//! and returns the averaged picture as BGRA bytes. When no graphics card
//! with ray tracing is found, or anything fails, it returns an error and the
//! caller uses the other path tracer (Direct3D 11) or the usual look.

use crate::render::{Camera, RenderOptions, Scene, DECAL};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use wgpu::util::DeviceExt;

type R<T> = Result<T, String>;

const WGSL: &str = include_str!("hwrt.wgsl");

/// Bounces per path (as the Direct3D 11 path tracer).
const BOUNCES: u32 = 4;

/// Per-sample constants; the layout matches `struct Frame` in hwrt.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameU {
    eye: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    fwd: [f32; 4],
    key: [f32; 4],
    fill: [f32; 4],
    bg_top: [f32; 4],
    bg_bottom: [f32; 4],
    u: [u32; 4],
    v: [u32; 4],
    light: [f32; 4],
    env: [f32; 4],
}

/// One corner: position, uv, corner normal (8 numbers, as in hwrt.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct Vert {
    pos: [f32; 3],
    uv: [f32; 2],
    n: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct TriInfo {
    normal: [f32; 3],
    color: u32,
    obj: u32,
    flags: u32,
    shine: f32,
    pad: f32,
}

/// The scene on the graphics card: corners, triangle facts, the board
/// textures and the acceleration structure.
struct RtScene {
    scene: Arc<Scene>,
    verts: wgpu::Buffer,
    tris: wgpu::Buffer,
    tex: [wgpu::TextureView; 2],
    _blas: wgpu::Blas,
    tlas: wgpu::Tlas,
}

/// What a path-traced picture depends on: while it stays the same, samples
/// keep adding up.
#[derive(Clone, Copy, PartialEq)]
struct Key {
    scene: usize,
    cam: Camera,
    w: usize,
    h: usize,
    opacity: usize,
    highlight: Option<u32>,
    bg: [u32; 6],
    light: [u32; 4],
}

struct Accum {
    w: u32,
    h: u32,
    sum: wgpu::Buffer,
    out: wgpu::Buffer,
    read: wgpu::Buffer,
    key: Option<Key>,
    samples: u32,
    /// Samples per call, adjusted to keep each call near 70 ms.
    per_call: u32,
}

struct Rt {
    device: wgpu::Device,
    queue: wgpu::Queue,
    name: String,
    trace: wgpu::ComputePipeline,
    resolve: wgpu::ComputePipeline,
    ubuf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    max_tex: u32,
    scene: Option<RtScene>,
    alphas: Option<(Arc<Vec<f32>>, wgpu::Buffer, u32)>,
    no_alphas: wgpu::Buffer,
    accum: Option<Accum>,
    /// Errors the graphics interface reported (it does not stop the program).
    error: Arc<Mutex<Option<String>>>,
}

enum State {
    Untried,
    Ready(Box<Rt>),
    Failed(String),
}

static RT: Mutex<State> = Mutex::new(State::Untried);
static PREFERENCE: OnceLock<String> = OnceLock::new();
/// The graphics interface and card in use, once found.
static NAME: OnceLock<String> = OnceLock::new();

/// Which graphics interface to use: `auto` (default), `vulkan`, `dx12`,
/// `metal`, or `off`. Set once at start (`--rt`), or with the KX_RT
/// environment variable.
pub fn set_preference(p: &str) {
    let _ = PREFERENCE.set(p.to_ascii_lowercase());
}

fn preference() -> String {
    PREFERENCE
        .get()
        .cloned()
        .or_else(|| std::env::var("KX_RT").ok().map(|s| s.to_ascii_lowercase()))
        .unwrap_or_else(|| "auto".into())
}

fn lock() -> std::sync::MutexGuard<'static, State> {
    RT.lock().unwrap_or_else(|e| e.into_inner())
}

fn ensure(st: &mut State) -> R<&mut Rt> {
    if let State::Untried = st {
        let made = std::panic::catch_unwind(Rt::new).unwrap_or_else(|_| Err("the graphics interface stopped while starting".into()));
        *st = match made {
            Ok(r) => {
                let _ = NAME.set(r.name.clone());
                State::Ready(Box::new(r))
            }
            Err(e) => State::Failed(e),
        };
    }
    match st {
        State::Ready(r) => Ok(r.as_mut()),
        State::Failed(e) => Err(e.clone()),
        State::Untried => unreachable!(),
    }
}

/// Whether a graphics card with ray-tracing hardware is there (looks for it
/// the first time).
pub fn available() -> bool {
    ensure(&mut lock()).is_ok()
}

/// The graphics interface and card in use, e.g. "Vulkan · Adreno X2-90",
/// once found (does not look for it).
pub fn describe() -> Option<String> {
    NAME.get().cloned()
}

/// Add samples to the path-traced picture of this view and return it
/// averaged (BGRA, `w`×`h`), with the number of samples in it. `buf` lends
/// the memory of an earlier picture. On any error hardware ray tracing is
/// given up for the rest of the session.
pub fn trace(scene: &Arc<Scene>, cam: &Camera, w: usize, h: usize, opts: &RenderOptions, buf: Vec<u8>) -> R<(Vec<u8>, u32)> {
    let mut st = lock();
    let rt = ensure(&mut st)?;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rt.trace(scene, cam, w, h, opts, buf)))
        .unwrap_or_else(|_| Err("the graphics interface stopped".into()));
    if let Err(e) = &result {
        *st = State::Failed(e.clone());
    }
    result
}

fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

fn backend_name(b: wgpu::Backend) -> &'static str {
    match b {
        wgpu::Backend::Vulkan => "Vulkan",
        wgpu::Backend::Metal => "Metal",
        wgpu::Backend::Dx12 => "Direct3D 12",
        wgpu::Backend::Gl => "OpenGL",
        _ => "other",
    }
}

impl Rt {
    fn new() -> R<Rt> {
        let pref = preference();
        let backends = match pref.as_str() {
            "off" | "no" | "0" => return Err("hardware ray tracing turned off".into()),
            "vulkan" => wgpu::Backends::VULKAN,
            "dx12" | "d3d12" => wgpu::Backends::DX12,
            "metal" => wgpu::Backends::METAL,
            _ => wgpu::Backends::VULKAN | wgpu::Backends::DX12 | wgpu::Backends::METAL,
        };
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = backends;
        desc.flags = wgpu::InstanceFlags::empty();
        let instance = wgpu::Instance::new(desc);
        let mut adapters: Vec<wgpu::Adapter> = pollster::block_on(instance.enumerate_adapters(backends))
            .into_iter()
            .filter(|a| a.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY))
            .collect();
        if adapters.is_empty() {
            return Err("no graphics card with ray-tracing hardware".into());
        }
        // A separate graphics card before one built into the processor; then
        // Vulkan or Metal before Direct3D 12 (the same card often offers both).
        adapters.sort_by_key(|a| {
            let i = a.get_info();
            let kind = match i.device_type {
                wgpu::DeviceType::DiscreteGpu => 0,
                wgpu::DeviceType::IntegratedGpu => 1,
                _ => 2,
            };
            let api = match i.backend {
                wgpu::Backend::Vulkan | wgpu::Backend::Metal => 0,
                wgpu::Backend::Dx12 => 1,
                _ => 2,
            };
            (kind, api)
        });
        let mut last = String::new();
        for a in adapters {
            match Rt::with_adapter(a) {
                Ok(rt) => return Ok(rt),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    fn with_adapter(adapter: wgpu::Adapter) -> R<Rt> {
        let info = adapter.get_info();
        if std::env::var("KX_RT_DEBUG").is_ok() {
            eprintln!("hardware ray tracing: trying {:?} {} ({:?})", info.backend, info.name, info.device_type);
        }
        let card = info.name.replace("(R)", "").replace("(TM)", "").replace("  ", " ");
        let name = format!("{} · {}", backend_name(info.backend), card.trim());
        let border = adapter.features().contains(wgpu::Features::ADDRESS_MODE_CLAMP_TO_BORDER);
        let mut features = wgpu::Features::EXPERIMENTAL_RAY_QUERY;
        if border {
            features |= wgpu::Features::ADDRESS_MODE_CLAMP_TO_BORDER;
        }
        let limits = adapter.limits();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("kicad-3dxplorer ray tracing"),
            required_features: features,
            required_limits: limits.clone(),
            experimental_features: unsafe { wgpu::ExperimentalFeatures::enabled() },
            ..Default::default()
        }))
        .map_err(|e| format!("{name}: {e}"))?;
        let error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        {
            let slot = error.clone();
            device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
                eprintln!("hardware ray tracing: {e}");
                let mut s = slot.lock().unwrap_or_else(|p| p.into_inner());
                if s.is_none() {
                    *s = Some(e.to_string());
                }
            }));
            let slot = error.clone();
            device.set_device_lost_callback(move |_, msg| {
                eprintln!("hardware ray tracing: graphics card lost: {msg}");
                let mut s = slot.lock().unwrap_or_else(|p| p.into_inner());
                if s.is_none() {
                    *s = Some(format!("graphics card lost: {msg}"));
                }
            });
        }
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("hwrt.wgsl"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) });
        let pipeline = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let trace = pipeline("trace");
        let resolve = pipeline("resolve");
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(format!("{name}: {e}"));
        }
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: std::mem::size_of::<FrameU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let edge = if border { wgpu::AddressMode::ClampToBorder } else { wgpu::AddressMode::ClampToEdge };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("board textures"),
            address_mode_u: edge,
            address_mode_v: edge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            border_color: border.then_some(wgpu::SamplerBorderColor::TransparentBlack),
            ..Default::default()
        });
        let no_alphas = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("no opacity"), contents: bytemuck::bytes_of(&1.0f32), usage: wgpu::BufferUsages::STORAGE });
        Ok(Rt {
            device,
            queue,
            name,
            trace,
            resolve,
            ubuf,
            sampler,
            max_tex: limits.max_texture_dimension_2d,
            scene: None,
            alphas: None,
            no_alphas,
            accum: None,
            error,
        })
    }

    fn check(&self) -> R<()> {
        match self.error.lock().unwrap_or_else(|p| p.into_inner()).take() {
            Some(e) => Err(format!("{}: {e}", self.name)),
            None => Ok(()),
        }
    }

    fn wait(&self) -> R<()> {
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("{}: {e}", self.name))?;
        Ok(())
    }

    /// A board texture, premultiplied as in gpu.rs and halved until the
    /// graphics card accepts its size.
    fn texture(&self, t: &crate::texture::Texture) -> wgpu::TextureView {
        let (mut w, mut h) = (t.w.max(1), t.h.max(1));
        if std::env::var("KX_RT_DEBUG").is_ok() {
            eprintln!("hardware ray tracing: texture {}x{} ({} bytes), largest {}", t.w, t.h, t.pixels().len(), self.max_tex);
        }
        let mut px: Vec<u8> = t.pixels().to_vec();
        if px.len() < w * h * 4 {
            (w, h, px) = (1, 1, vec![0; 4]);
        }
        while w as u32 > self.max_tex || h as u32 > self.max_tex {
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            let mut half = vec![0u8; nw * nh * 4];
            for y in 0..nh {
                for x in 0..nw {
                    for c in 0..4 {
                        let at = |xx: usize, yy: usize| px[((yy.min(h - 1)) * w + xx.min(w - 1)) * 4 + c] as u32;
                        half[(y * nw + x) * 4 + c] = ((at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1) + 2) / 4) as u8;
                    }
                }
            }
            (w, h, px) = (nw, nh, half);
        }
        for p in px.chunks_exact_mut(4) {
            let a = p[3] as u32;
            for c in &mut p[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
        let tex = self.device.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: Some("board texture"),
                size: wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &px,
        );
        tex.create_view(&Default::default())
    }

    /// Upload the scene and build its acceleration structure (once per scene).
    fn prepare_scene(&mut self, scene: &Arc<Scene>) -> R<()> {
        if self.scene.as_ref().map(|s| Arc::ptr_eq(&s.scene, scene)).unwrap_or(false) {
            return Ok(());
        }
        self.scene = None;
        if scene.tris.is_empty() {
            return Err("empty scene".into());
        }
        let mut verts = Vec::with_capacity(scene.tris.len() * 3);
        let mut tris = Vec::with_capacity(scene.tris.len());
        for (i, t) in scene.tris.iter().enumerate() {
            let n = scene.normals.get(i).copied().unwrap_or_else(|| crate::render::tri_normal(t));
            let cn = scene.corners.get(i).copied().unwrap_or([n; 3]);
            for k in 0..3 {
                verts.push(Vert { pos: [t.p[k].x, t.p[k].y, t.p[k].z], uv: t.uv[k], n: [cn[k].x, cn[k].y, cn[k].z] });
            }
            let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
            tris.push(TriInfo {
                normal: [n.x, n.y, n.z],
                color: c(t.color[0]) | c(t.color[1]) << 8 | c(t.color[2]) << 16,
                obj: t.obj,
                flags: ((t.tex as i32 + 1).clamp(0, 255) as u32) | if t.shine == DECAL { 256 } else { 0 },
                shine: t.shine,
                pad: 0.0,
            });
        }
        let dev = &self.device;
        let vbuf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("corners"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::BLAS_INPUT,
        });
        let tbuf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("triangles"), contents: bytemuck::cast_slice(&tris), usage: wgpu::BufferUsages::STORAGE });
        let size = wgpu::BlasTriangleGeometrySizeDescriptor {
            vertex_format: wgpu::VertexFormat::Float32x3,
            vertex_count: verts.len() as u32,
            index_format: None,
            index_count: None,
            flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE,
        };
        let blas = dev.create_blas(
            &wgpu::CreateBlasDescriptor { label: Some("board"), flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build },
            wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] },
        );
        let mut tlas = dev.create_tlas(&wgpu::CreateTlasDescriptor {
            label: Some("scene"),
            max_instances: 1,
            flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE,
            update_mode: wgpu::AccelerationStructureUpdateMode::Build,
        });
        tlas[0] = Some(wgpu::TlasInstance::new(&blas, [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.], 0, 0xff));
        let mut enc = dev.create_command_encoder(&Default::default());
        enc.build_acceleration_structures(
            std::iter::once(&wgpu::BlasBuildEntry {
                blas: &blas,
                geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry {
                    size: &size,
                    vertex_buffer: &vbuf,
                    first_vertex: 0,
                    vertex_stride: std::mem::size_of::<Vert>() as u64,
                    index_buffer: None,
                    first_index: None,
                    transform_buffer: None,
                    transform_buffer_offset: None,
                }]),
            }),
            std::iter::once(&tlas),
        );
        self.queue.submit(Some(enc.finish()));
        let blank = crate::texture::Texture::new(1, 1, vec![0; 4]);
        let tex = [
            self.texture(scene.textures.first().map(|t| t.as_ref()).unwrap_or(&blank)),
            self.texture(scene.textures.get(1).map(|t| t.as_ref()).unwrap_or(&blank)),
        ];
        self.wait()?;
        self.check()?;
        self.scene = Some(RtScene { scene: scene.clone(), verts: vbuf, tris: tbuf, tex, _blas: blas, tlas });
        Ok(())
    }

    fn prepare_accum(&mut self, w: u32, h: u32) {
        if self.accum.as_ref().map(|a| a.w == w && a.h == h).unwrap_or(false) {
            return;
        }
        self.accum = None;
        let n = (w as u64) * (h as u64);
        let buf = |label: &str, size: u64, usage: wgpu::BufferUsages| self.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false });
        self.accum = Some(Accum {
            w,
            h,
            sum: buf("sum", n * 16, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST),
            out: buf("picture", n * 4, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC),
            read: buf("read back", n * 4, wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            key: None,
            samples: 0,
            per_call: 2,
        });
    }

    fn alphas_buf(&mut self, opacity: &Option<Arc<Vec<f32>>>) -> (wgpu::Buffer, u32) {
        let Some(o) = opacity.as_ref().filter(|o| !o.is_empty()) else {
            return (self.no_alphas.clone(), 0);
        };
        if let Some((src, buf, n)) = &self.alphas {
            if Arc::ptr_eq(src, o) {
                return (buf.clone(), *n);
            }
        }
        let buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("opacity"), contents: bytemuck::cast_slice(o.as_slice()), usage: wgpu::BufferUsages::STORAGE });
        self.alphas = Some((o.clone(), buf.clone(), o.len() as u32));
        (buf, o.len() as u32)
    }

    #[allow(clippy::too_many_arguments)]
    fn trace(&mut self, scene: &Arc<Scene>, cam: &Camera, w: usize, h: usize, opts: &RenderOptions, mut buf: Vec<u8>) -> R<(Vec<u8>, u32)> {
        let (w, h) = (w.max(1), h.max(1));
        let t0 = Instant::now();
        self.prepare_scene(scene)?;
        self.prepare_accum(w as u32, h as u32);
        let (alpha_buf, n_obj) = self.alphas_buf(&opts.opacity);

        // The same camera, lights and studio as gpu.rs.
        let b = cam.basis();
        let half = (cam.fov.to_radians() / 2.0).tan();
        let (wf, hf) = (w as f32, h as f32);
        let focal = (hf / 2.0) / half;
        let ortho = (hf / 2.0) / (cam.dist * half);
        let fill = (b.right * 0.6 - b.fwd * 0.5 - b.up * 0.2).norm();
        let side = if b.eye.z >= scene.center.z { 1.0f32 } else { -1.0 };
        let key = opts.light.dir(side);
        let (light, env) = opts.light.shader();
        let ext = scene.radius * 1.3 + 2.0;
        let v4 = |v: crate::render::V3, w: f32| [v.x, v.y, v.z, w];
        let bounces = std::env::var("KX_PT_BOUNCES").ok().and_then(|b| b.parse().ok()).unwrap_or(BOUNCES);
        let mut fu = FrameU {
            eye: v4(b.eye, focal),
            right: v4(b.right, ortho),
            up: v4(b.up, 2.0 * ext),
            fwd: v4(b.fwd, if cam.perspective { 1.0 } else { 0.0 }),
            key: v4(key, wf / 2.0),
            fill: v4(fill, hf / 2.0),
            bg_top: [opts.bg_top[0], opts.bg_top[1], opts.bg_top[2], side],
            bg_bottom: [opts.bg_bottom[0], opts.bg_bottom[1], opts.bg_bottom[2], 0.0],
            u: [0, bounces, opts.highlight.unwrap_or(u32::MAX), n_obj],
            v: [w as u32, h as u32, std::env::var("KX_RT_VIEW").ok().and_then(|v| v.parse().ok()).unwrap_or(0), 0],
            light,
            env,
        };
        let key_now = Key {
            scene: Arc::as_ptr(scene) as usize,
            cam: *cam,
            w,
            h,
            opacity: opts.opacity.as_ref().map(|o| Arc::as_ptr(o) as usize).unwrap_or(0),
            highlight: opts.highlight,
            bg: [opts.bg_top[0].to_bits(), opts.bg_top[1].to_bits(), opts.bg_top[2].to_bits(), opts.bg_bottom[0].to_bits(), opts.bg_bottom[1].to_bits(), opts.bg_bottom[2].to_bits()],
            light: opts.light.bits(),
        };

        let sc = self.scene.as_ref().ok_or("no scene")?;
        let acc = self.accum.as_ref().ok_or("no picture")?;
        let dev = &self.device;
        let trace_bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("trace"),
            layout: &self.trace.get_bind_group_layout(0),
            entries: &[
                entry(0, wgpu::BindingResource::AccelerationStructure(&sc.tlas)),
                entry(1, self.ubuf.as_entire_binding()),
                entry(2, sc.verts.as_entire_binding()),
                entry(3, sc.tris.as_entire_binding()),
                entry(4, alpha_buf.as_entire_binding()),
                entry(5, wgpu::BindingResource::TextureView(&sc.tex[0])),
                entry(6, wgpu::BindingResource::TextureView(&sc.tex[1])),
                entry(7, wgpu::BindingResource::Sampler(&self.sampler)),
                entry(8, acc.sum.as_entire_binding()),
            ],
        });
        let resolve_bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("resolve"),
            layout: &self.resolve.get_bind_group_layout(0),
            entries: &[entry(1, self.ubuf.as_entire_binding()), entry(8, acc.sum.as_entire_binding()), entry(9, acc.out.as_entire_binding())],
        });

        let fresh = acc.key != Some(key_now);
        let base = if fresh { 0 } else { acc.samples };
        let passes = acc.per_call.clamp(1, 64);
        let groups = ((w as u32).div_ceil(8), (h as u32).div_ceil(8));
        if fresh {
            let mut enc = dev.create_command_encoder(&Default::default());
            enc.clear_buffer(&acc.sum, 0, None);
            self.queue.submit(Some(enc.finish()));
        }
        // One sample per submission, each with its own seed: short pieces of
        // work, so the system never thinks the graphics card has hung.
        for pass in 0..passes {
            fu.u[0] = base + pass + 1;
            self.queue.write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&fu));
            let mut enc = dev.create_command_encoder(&Default::default());
            {
                let mut cp = enc.begin_compute_pass(&Default::default());
                cp.set_pipeline(&self.trace);
                cp.set_bind_group(0, &trace_bg, &[]);
                cp.dispatch_workgroups(groups.0, groups.1, 1);
            }
            self.queue.submit(Some(enc.finish()));
        }
        let mut enc = dev.create_command_encoder(&Default::default());
        {
            let mut cp = enc.begin_compute_pass(&Default::default());
            cp.set_pipeline(&self.resolve);
            cp.set_bind_group(0, &resolve_bg, &[]);
            cp.dispatch_workgroups(groups.0, groups.1, 1);
        }
        let bytes = (w * h * 4) as u64;
        enc.copy_buffer_to_buffer(&acc.out, 0, &acc.read, 0, bytes);
        self.queue.submit(Some(enc.finish()));
        acc.read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.wait()?;
        self.check()?;
        buf.resize(w * h * 4, 0);
        {
            let view = acc.read.slice(..).get_mapped_range().map_err(|e| format!("{}: {e}", self.name))?;
            buf.copy_from_slice(&view[..w * h * 4]);
        }
        acc.read.unmap();

        // Keep each call near 70 ms, so the window stays lively.
        let took = t0.elapsed().as_secs_f32() * 1000.0;
        let acc = self.accum.as_mut().ok_or("no picture")?;
        let scale = (70.0 / took.max(1.0)).clamp(0.5, 2.0);
        acc.per_call = ((acc.per_call as f32 * scale).round() as u32).clamp(1, 64);
        acc.key = Some(key_now);
        acc.samples = base + passes;
        Ok((buf, base + passes))
    }
}
