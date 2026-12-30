//! The 3D view drawn by the graphics card, with Direct3D 11 (Windows).
//!
//! It produces the same `Frame` as the software renderer in render.rs (BGRA
//! picture, object id and depth of each pixel), with the same projection,
//! lighting, see-through pass, edge lines and supersampling, so everything
//! built on top (picking, measurements, overlays) works unchanged. The
//! shaders are in gpu.hlsl and are compiled when the program starts.
//!
//! The scene's triangles, edges and board textures are uploaded once per
//! scene; each picture only uploads the camera and the components' opacity.
//! When anything fails (no suitable graphics card, driver reset), `render`
//! returns an error and the caller falls back to the software renderer.

use crate::render::{Camera, Frame, RenderOptions, RenderStats, RenderStyle, Scene, DECAL};
use crate::texture::{Detail, Texture};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::core::PCSTR;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCompile, D3DCOMPILE_OPTIMIZATION_LEVEL3};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIAdapter;

const HLSL: &str = include_str!("gpu.hlsl");
/// The path tracer, compiled together with gpu.hlsl.
const PT_HLSL: &str = include_str!("gpu_pt.hlsl");

type R<T> = Result<T, String>;

fn err(e: windows::core::Error) -> String {
    format!("Direct3D: {e}")
}

/// Per-picture constants; the layout matches `cbuffer Frame` in gpu.hlsl.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FrameCb {
    eye_focal: [f32; 4],
    right_ortho: [f32; 4],
    up_near: [f32; 4],
    fwd_persp: [f32; 4],
    key_cx: [f32; 4],
    fill_cy: [f32; 4],
    size: [f32; 4],
    modes: [u32; 4],
    det0: [f32; 4],
    det1: [f32; 4],
    det_margin: [f32; 4],
    misc: [f32; 4],
    ink: [f32; 4],
    bg_top: [f32; 4],
    bg_bottom: [f32; 4],
    counts: [u32; 4],
    real_light: [f32; 4],
    sh_r: [f32; 4],
    sh_u: [f32; 4],
    sh_f: [f32; 4],
    sh_c: [f32; 4],
    pt0: [u32; 4],
    light_col: [f32; 4],
    env: [f32; 4],
}

/// The path tracer's shaders (compiled the first time it is used).
struct PtShaders {
    trace: ID3D11ComputeShader,
    resolve: ID3D11PixelShader,
}

/// The scene's acceleration structure for path tracing: a compressed wide
/// BVH built by obvhs, its triangles in BVH order (compressed), and the
/// original triangle of each.
struct PtScene {
    scene: Arc<Scene>,
    nodes: ID3D11ShaderResourceView,
    tris: ID3D11ShaderResourceView,
    prims: ID3D11ShaderResourceView,
}

/// What a path-traced picture depends on: while it stays the same, samples
/// keep adding up.
#[derive(Clone, Copy, PartialEq)]
struct PtKey {
    scene: usize,
    cam: crate::render::Camera,
    w: usize,
    h: usize,
    opacity: usize,
    highlight: Option<u32>,
    style: u32,
    bg: [u32; 6],
    light: [u32; 4],
}

struct PtAccum {
    w: u32,
    h: u32,
    uav: ID3D11UnorderedAccessView,
    srv: ID3D11ShaderResourceView,
    key: Option<PtKey>,
    samples: u32,
    /// Samples per picture, adjusted to keep each picture near 70 ms.
    per_call: u32,
}

/// Bounces per path.
const PT_BOUNCES: u32 = 4;

/// Side of the square shadow map of the realistic look, in texels.
const SHADOW_SIZE: u32 = 4096;

/// The realistic look's shadow map, kept while the scene, the light's side
/// and the components' opacity stay the same.
struct ShadowMap {
    srv: ID3D11ShaderResourceView,
    dsv: ID3D11DepthStencilView,
    key: Option<(usize, i32, usize, [u32; 4])>,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct VertP {
    pos: [f32; 3],
    uv: [f32; 2],
    /// Corner normal for smooth shading (zero: use the face normal).
    n: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct TriInfo {
    normal: [f32; 3],
    color: u32,
    obj: u32,
    flags: u32,
    shine: f32,
    pad: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct EdgeInfo {
    a: [f32; 3],
    obj: u32,
    b: [f32; 3],
    hard: u32,
    n1: [f32; 3],
    p1: f32,
    n2: [f32; 3],
    p2: f32,
}

struct Shaders {
    vs_surface: ID3D11VertexShader,
    ps_surface: ID3D11PixelShader,
    ps_ghost: ID3D11PixelShader,
    vs_full: ID3D11VertexShader,
    ps_background: ID3D11PixelShader,
    ps_composite: ID3D11PixelShader,
    ps_downsample: ID3D11PixelShader,
    vs_line: ID3D11VertexShader,
    ps_line: ID3D11PixelShader,
    vs_shadow: ID3D11VertexShader,
    ps_surface_real: ID3D11PixelShader,
    ps_ghost_real: ID3D11PixelShader,
    ps_hw_color: ID3D11PixelShader,
}

struct States {
    raster: ID3D11RasterizerState,
    depth_on: ID3D11DepthStencilState,
    depth_off: ID3D11DepthStencilState,
    opaque: ID3D11BlendState,
    no_colour: ID3D11BlendState,
    alpha: ID3D11BlendState,
    sampler: ID3D11SamplerState,
    shadow_sampler: ID3D11SamplerState,
}

/// A texture the shaders read, with the CPU object it came from (kept so the
/// pointer used to recognise it stays valid).
struct Uploaded<T> {
    #[allow(dead_code)]
    src: Arc<T>,
    srv: ID3D11ShaderResourceView,
}

struct SceneBufs {
    /// The scene these were made from (compared by pointer).
    scene: Arc<Scene>,
    verts: ID3D11ShaderResourceView,
    tris: ID3D11ShaderResourceView,
    n_tris: u32,
    edges: Option<(ID3D11ShaderResourceView, u32)>,
    textures: Vec<Uploaded<Texture>>,
}

/// A colour / id / depth set of render targets of one size.
struct Target {
    srv: ID3D11ShaderResourceView,
    rtv: ID3D11RenderTargetView,
    tex: ID3D11Texture2D,
}

struct Targets {
    w: u32,
    h: u32,
    color: Target,
    ids: Target,
    k: Target,
    depth: ID3D11DepthStencilView,
    // See-through pass, and the picture with it blended in.
    gcolor: Target,
    gids: Target,
    gdepth: ID3D11DepthStencilView,
    fcolor: Target,
    fids: Target,
}

struct Outputs {
    w: u32,
    h: u32,
    color: Target,
    ids: Target,
    k: Target,
    staging: [ID3D11Texture2D; 3],
}

struct Gpu {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    shaders: Shaders,
    states: States,
    cb: ID3D11Buffer,
    scene: Option<SceneBufs>,
    details: Vec<Uploaded<Detail>>,
    alphas: Option<(Arc<Vec<f32>>, ID3D11ShaderResourceView)>,
    empty_alphas: ID3D11ShaderResourceView,
    targets: Vec<Targets>,
    outputs: Vec<Outputs>,
    shadow: Option<ShadowMap>,
    pt_shaders: Option<Result<PtShaders, String>>,
    pt_scene: Option<PtScene>,
    pt_accum: Option<PtAccum>,
    /// The picture from hardware ray tracing (hwrt.rs), uploaded: size, texture, view.
    hw_tex: Option<(u32, u32, ID3D11Texture2D, ID3D11ShaderResourceView)>,
    /// Memory for the next hardware ray-traced picture.
    hw_buf: Vec<u8>,
}

// Direct3D 11 devices may be used from any thread; the context is only ever
// used by one thread at a time, behind the mutex below.
unsafe impl Send for Gpu {}

enum State {
    Untried,
    Ready(Box<Gpu>),
    Failed(String),
}

static GPU: Mutex<State> = Mutex::new(State::Untried);

/// Whether the graphics card can draw (tries to start it the first time).
pub fn available() -> bool {
    let mut st = GPU.lock().unwrap_or_else(|e| e.into_inner());
    ensure(&mut st).is_ok()
}

/// Why the graphics card is not used, if it is not.
pub fn failure() -> Option<String> {
    match &*GPU.lock().unwrap_or_else(|e| e.into_inner()) {
        State::Failed(e) => Some(e.clone()),
        _ => None,
    }
}

fn ensure(st: &mut State) -> R<&mut Gpu> {
    if let State::Untried = st {
        *st = match Gpu::new() {
            Ok(g) => State::Ready(Box::new(g)),
            Err(e) => State::Failed(e),
        };
    }
    match st {
        State::Ready(g) => Ok(g.as_mut()),
        State::Failed(e) => Err(e.clone()),
        State::Untried => unreachable!(),
    }
}

/// Draw the scene on the graphics card. `reuse` lends the memory of an
/// earlier frame. On any error the graphics card is given up for the rest of
/// the session and the error is returned, so the caller can draw on the CPU.
pub fn render(scene: &Arc<Scene>, details: &[Option<Arc<Detail>>], cam: &Camera, w: usize, h: usize, opts: &RenderOptions, reuse: Option<Frame>) -> R<Frame> {
    let mut st = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let gpu = ensure(&mut st)?;
    match gpu.render(scene, details, cam, w, h, opts, reuse) {
        Ok(f) => Ok(f),
        Err(e) => {
            *st = State::Failed(e.clone());
            Err(e)
        }
    }
}

fn compile(entry: &str, target: &str) -> R<Vec<u8>> {
    compile_src(HLSL, entry, target)
}

fn compile_src(src: &str, entry: &str, target: &str) -> R<Vec<u8>> {
    let entry_c = std::ffi::CString::new(entry).map_err(|e| e.to_string())?;
    let target_c = std::ffi::CString::new(target).map_err(|e| e.to_string())?;
    let mut code: Option<ID3DBlob> = None;
    let mut errors: Option<ID3DBlob> = None;
    let r = unsafe {
        D3DCompile(
            src.as_ptr() as *const _,
            src.len(),
            PCSTR(c"gpu.hlsl".as_ptr() as *const u8),
            None,
            None::<&ID3DInclude>,
            PCSTR(entry_c.as_ptr() as *const u8),
            PCSTR(target_c.as_ptr() as *const u8),
            D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut code,
            Some(&mut errors),
        )
    };
    let blob_bytes = |b: &ID3DBlob| unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec() };
    if let Err(e) = r {
        let msg = errors.as_ref().map(|b| String::from_utf8_lossy(&blob_bytes(b)).into_owned()).unwrap_or_default();
        return Err(format!("shader {entry}: {e} {msg}"));
    }
    code.as_ref().map(blob_bytes).ok_or_else(|| format!("shader {entry}: no code"))
}

fn structured<T: Copy + Default>(device: &ID3D11Device, data: &[T]) -> R<ID3D11ShaderResourceView> {
    let one = [T::default()];
    let data = if data.is_empty() { &one[..] } else { data };
    let stride = std::mem::size_of::<T>() as u32;
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: stride * data.len() as u32,
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32,
        StructureByteStride: stride,
    };
    let init = D3D11_SUBRESOURCE_DATA { pSysMem: data.as_ptr() as *const _, SysMemPitch: 0, SysMemSlicePitch: 0 };
    let mut buf: Option<ID3D11Buffer> = None;
    unsafe { device.CreateBuffer(&desc, Some(&init), Some(&mut buf)) }.map_err(err)?;
    let buf = buf.ok_or("no buffer")?;
    let mut srv = None;
    unsafe { device.CreateShaderResourceView(&buf, None, Some(&mut srv)) }.map_err(err)?;
    srv.ok_or_else(|| "no view".into())
}

/// A board texture with all its smaller copies, colour multiplied by alpha so
/// the copies average by coverage like the software renderer's.
fn upload_texture(device: &ID3D11Device, ctx: &ID3D11DeviceContext, t: &Texture) -> R<ID3D11ShaderResourceView> {
    if t.w == 0 || t.h == 0 || t.w > 16384 || t.h > 16384 {
        return Err(format!("texture {}x{} too large", t.w, t.h));
    }
    let desc = D3D11_TEXTURE2D_DESC {
        Width: t.w as u32,
        Height: t.h as u32,
        MipLevels: 0,
        ArraySize: 1,
        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
    };
    let mut tex: Option<ID3D11Texture2D> = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex)) }.map_err(err)?;
    let tex = tex.ok_or("no texture")?;
    let mut pm: Vec<u8> = t.pixels().to_vec();
    for px in pm.chunks_exact_mut(4) {
        let a = px[3] as u32;
        for c in &mut px[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
    unsafe { ctx.UpdateSubresource(&tex, 0, None, pm.as_ptr() as *const _, (t.w * 4) as u32, 0) };
    let mut srv = None;
    unsafe { device.CreateShaderResourceView(&tex, None, Some(&mut srv)) }.map_err(err)?;
    let srv: ID3D11ShaderResourceView = srv.ok_or("no view")?;
    unsafe { ctx.GenerateMips(&srv) };
    Ok(srv)
}

fn target(device: &ID3D11Device, w: u32, h: u32, format: DXGI_FORMAT) -> R<Target> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut tex: Option<ID3D11Texture2D> = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex)) }.map_err(err)?;
    let tex = tex.ok_or("no texture")?;
    let (mut srv, mut rtv) = (None, None);
    unsafe { device.CreateShaderResourceView(&tex, None, Some(&mut srv)) }.map_err(err)?;
    unsafe { device.CreateRenderTargetView(&tex, None, Some(&mut rtv)) }.map_err(err)?;
    Ok(Target { srv: srv.ok_or("no view")?, rtv: rtv.ok_or("no view")?, tex })
}

fn depth_target(device: &ID3D11Device, w: u32, h: u32) -> R<ID3D11DepthStencilView> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_D32_FLOAT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_DEPTH_STENCIL.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut tex: Option<ID3D11Texture2D> = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex)) }.map_err(err)?;
    let tex = tex.ok_or("no texture")?;
    let mut dsv = None;
    unsafe { device.CreateDepthStencilView(&tex, None, Some(&mut dsv)) }.map_err(err)?;
    dsv.ok_or_else(|| "no view".into())
}

/// The obvhs CWBVH of a scene, uploaded: nodes, compressed triangles in BVH
/// order, and the original triangle index of each.
fn build_pt_scene(device: &ID3D11Device, scene: &Arc<Scene>) -> R<PtScene> {
    use glam::Vec3A;
    use obvhs::{cwbvh::builder::build_cwbvh_from_tris, rt_triangle::RtCompressedTriangle, triangle::Triangle, BvhBuildParams};
    let v = |p: crate::render::V3| Vec3A::new(p.x, p.y, p.z);
    let tris: Vec<Triangle> = scene.tris.iter().map(|t| Triangle { v0: v(t.p[0]), v1: v(t.p[1]), v2: v(t.p[2]) }).collect();
    if tris.is_empty() {
        return Err("empty scene".into());
    }
    let mut build_time = std::time::Duration::ZERO;
    let bvh = build_cwbvh_from_tris(&tris, BvhBuildParams::fast_build(), &mut build_time);
    let packed: Vec<RtCompressedTriangle> = bvh.primitive_indices.iter().map(|&i| RtCompressedTriangle::from(&tris[i as usize])).collect();
    Ok(PtScene {
        scene: scene.clone(),
        nodes: structured(device, &bvh.nodes)?,
        tris: structured(device, &packed)?,
        prims: structured(device, &bvh.primitive_indices)?,
    })
}

/// A float picture the path tracer adds samples into.
fn pt_accum(device: &ID3D11Device, w: u32, h: u32) -> R<PtAccum> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_UNORDERED_ACCESS.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut tex: Option<ID3D11Texture2D> = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex)) }.map_err(err)?;
    let tex = tex.ok_or("no texture")?;
    let (mut uav, mut srv) = (None, None);
    unsafe { device.CreateUnorderedAccessView(&tex, None, Some(&mut uav)) }.map_err(err)?;
    unsafe { device.CreateShaderResourceView(&tex, None, Some(&mut srv)) }.map_err(err)?;
    Ok(PtAccum { w, h, uav: uav.ok_or("no view")?, srv: srv.ok_or("no view")?, key: None, samples: 0, per_call: 2 })
}

/// A depth texture the shaders can also read (the realistic look's shadow map).
fn shadow_map(device: &ID3D11Device, size: u32) -> R<ShadowMap> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: size,
        Height: size,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_R32_TYPELESS,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_DEPTH_STENCIL.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut tex: Option<ID3D11Texture2D> = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex)) }.map_err(err)?;
    let tex = tex.ok_or("no texture")?;
    let dsv_desc = D3D11_DEPTH_STENCIL_VIEW_DESC {
        Format: DXGI_FORMAT_D32_FLOAT,
        ViewDimension: D3D11_DSV_DIMENSION_TEXTURE2D,
        Flags: 0,
        Anonymous: D3D11_DEPTH_STENCIL_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_DSV { MipSlice: 0 } },
    };
    let srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32_FLOAT,
        ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D,
        Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 } },
    };
    let (mut dsv, mut srv) = (None, None);
    unsafe { device.CreateDepthStencilView(&tex, Some(&dsv_desc), Some(&mut dsv)) }.map_err(err)?;
    unsafe { device.CreateShaderResourceView(&tex, Some(&srv_desc), Some(&mut srv)) }.map_err(err)?;
    Ok(ShadowMap { srv: srv.ok_or("no view")?, dsv: dsv.ok_or("no view")?, key: None })
}

fn staging(device: &ID3D11Device, w: u32, h: u32, format: DXGI_FORMAT) -> R<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_STAGING,
        BindFlags: 0,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        MiscFlags: 0,
    };
    let mut tex: Option<ID3D11Texture2D> = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex)) }.map_err(err)?;
    tex.ok_or_else(|| "no texture".into())
}

fn blend_desc(rt: [(bool, u8); 3]) -> D3D11_BLEND_DESC {
    let mut d = D3D11_BLEND_DESC { AlphaToCoverageEnable: false.into(), IndependentBlendEnable: true.into(), RenderTarget: Default::default() };
    for (i, (blend, mask)) in rt.into_iter().enumerate() {
        d.RenderTarget[i] = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: blend.into(),
            SrcBlend: D3D11_BLEND_SRC_ALPHA,
            DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D11_BLEND_OP_ADD,
            SrcBlendAlpha: D3D11_BLEND_ONE,
            DestBlendAlpha: D3D11_BLEND_ZERO,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: mask,
        };
    }
    d
}

impl Gpu {
    fn new() -> R<Gpu> {
        let (mut device, mut ctx) = (None, None);
        unsafe {
            D3D11CreateDevice(
                None::<&IDXGIAdapter>,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            )
        }
        .map_err(err)?;
        let device: ID3D11Device = device.ok_or("no device")?;
        let ctx: ID3D11DeviceContext = ctx.ok_or("no context")?;

        let vs = |name: &str| -> R<ID3D11VertexShader> {
            let code = compile(name, "vs_5_0")?;
            let mut s = None;
            unsafe { device.CreateVertexShader(&code, None::<&ID3D11ClassLinkage>, Some(&mut s)) }.map_err(err)?;
            s.ok_or_else(|| "no shader".into())
        };
        let ps = |name: &str| -> R<ID3D11PixelShader> {
            let code = compile(name, "ps_5_0")?;
            let mut s = None;
            unsafe { device.CreatePixelShader(&code, None::<&ID3D11ClassLinkage>, Some(&mut s)) }.map_err(err)?;
            s.ok_or_else(|| "no shader".into())
        };
        let shaders = Shaders {
            vs_surface: vs("vs_surface")?,
            ps_surface: ps("ps_surface")?,
            ps_ghost: ps("ps_ghost")?,
            vs_full: vs("vs_full")?,
            ps_background: ps("ps_background")?,
            ps_composite: ps("ps_composite")?,
            ps_downsample: ps("ps_downsample")?,
            vs_line: vs("vs_line")?,
            ps_line: ps("ps_line")?,
            vs_shadow: vs("vs_shadow")?,
            ps_surface_real: ps("ps_surface_real")?,
            ps_ghost_real: ps("ps_ghost_real")?,
            ps_hw_color: ps("ps_hw_color")?,
        };

        let states = unsafe {
            let mut raster = None;
            device
                .CreateRasterizerState(
                    &D3D11_RASTERIZER_DESC {
                        FillMode: D3D11_FILL_SOLID,
                        CullMode: D3D11_CULL_NONE,
                        FrontCounterClockwise: false.into(),
                        DepthBias: 0,
                        DepthBiasClamp: 0.0,
                        SlopeScaledDepthBias: 0.0,
                        DepthClipEnable: true.into(),
                        ScissorEnable: false.into(),
                        MultisampleEnable: false.into(),
                        AntialiasedLineEnable: false.into(),
                    },
                    Some(&mut raster),
                )
                .map_err(err)?;
            let ds = |on: bool| -> R<ID3D11DepthStencilState> {
                let mut s = None;
                let mut d = D3D11_DEPTH_STENCIL_DESC::default();
                d.DepthEnable = on.into();
                d.DepthWriteMask = if on { D3D11_DEPTH_WRITE_MASK_ALL } else { D3D11_DEPTH_WRITE_MASK_ZERO };
                d.DepthFunc = D3D11_COMPARISON_GREATER;
                device.CreateDepthStencilState(&d, Some(&mut s)).map_err(err)?;
                s.ok_or_else(|| "no state".into())
            };
            let bs = |d: D3D11_BLEND_DESC| -> R<ID3D11BlendState> {
                let mut s = None;
                device.CreateBlendState(&d, Some(&mut s)).map_err(err)?;
                s.ok_or_else(|| "no state".into())
            };
            let all = D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8;
            let mut sampler = None;
            device
                .CreateSamplerState(
                    &D3D11_SAMPLER_DESC {
                        Filter: D3D11_FILTER_ANISOTROPIC,
                        AddressU: D3D11_TEXTURE_ADDRESS_BORDER,
                        AddressV: D3D11_TEXTURE_ADDRESS_BORDER,
                        AddressW: D3D11_TEXTURE_ADDRESS_BORDER,
                        MipLODBias: 0.0,
                        MaxAnisotropy: 8,
                        ComparisonFunc: D3D11_COMPARISON_NEVER,
                        BorderColor: [0.0; 4],
                        MinLOD: 0.0,
                        MaxLOD: D3D11_FLOAT32_MAX,
                    },
                    Some(&mut sampler),
                )
                .map_err(err)?;
            let mut shadow_sampler = None;
            device
                .CreateSamplerState(
                    &D3D11_SAMPLER_DESC {
                        Filter: D3D11_FILTER_COMPARISON_MIN_MAG_LINEAR_MIP_POINT,
                        AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                        AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                        AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                        MipLODBias: 0.0,
                        MaxAnisotropy: 1,
                        ComparisonFunc: D3D11_COMPARISON_GREATER_EQUAL,
                        BorderColor: [0.0; 4],
                        MinLOD: 0.0,
                        MaxLOD: 0.0,
                    },
                    Some(&mut shadow_sampler),
                )
                .map_err(err)?;
            States {
                raster: raster.ok_or("no state")?,
                depth_on: ds(true)?,
                depth_off: ds(false)?,
                opaque: bs(blend_desc([(false, all); 3]))?,
                no_colour: bs(blend_desc([(false, 0), (false, all), (false, all)]))?,
                alpha: bs(blend_desc([(true, all), (false, all), (false, all)]))?,
                sampler: sampler.ok_or("no sampler")?,
                shadow_sampler: shadow_sampler.ok_or("no sampler")?,
            }
        };

        let mut cb = None;
        unsafe {
            device.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: std::mem::size_of::<FrameCb>() as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    MiscFlags: 0,
                    StructureByteStride: 0,
                },
                None,
                Some(&mut cb),
            )
        }
        .map_err(err)?;
        let empty_alphas = structured::<f32>(&device, &[1.0])?;
        Ok(Gpu {
            shaders,
            states,
            cb: cb.ok_or("no buffer")?,
            scene: None,
            details: Vec::new(),
            alphas: None,
            empty_alphas,
            targets: Vec::new(),
            outputs: Vec::new(),
            shadow: None,
            pt_shaders: None,
            pt_scene: None,
            pt_accum: None,
            hw_tex: None,
            hw_buf: Vec::new(),
            device,
            ctx,
        })
    }

    /// Upload the scene's triangles and textures (once per scene).
    fn prepare_scene(&mut self, scene: &Arc<Scene>) -> R<()> {
        if self.scene.as_ref().map(|s| Arc::ptr_eq(&s.scene, scene)).unwrap_or(false) {
            return Ok(());
        }
        self.scene = None;
        let mut verts = Vec::with_capacity(scene.tris.len() * 3);
        let mut tris = Vec::with_capacity(scene.tris.len());
        for (i, t) in scene.tris.iter().enumerate() {
            let n = scene.normals.get(i).copied().unwrap_or_else(|| crate::render::tri_normal(t));
            let cn = scene.corners.get(i).copied().unwrap_or([n; 3]);
            for k in 0..3 {
                verts.push(VertP { pos: [t.p[k].x, t.p[k].y, t.p[k].z], uv: t.uv[k], n: [cn[k].x, cn[k].y, cn[k].z] });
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
        let textures = scene
            .textures
            .iter()
            .map(|t| Ok(Uploaded { src: t.clone(), srv: upload_texture(&self.device, &self.ctx, t)? }))
            .collect::<R<Vec<_>>>()?;
        self.scene = Some(SceneBufs {
            scene: scene.clone(),
            verts: structured(&self.device, &verts)?,
            tris: structured(&self.device, &tris)?,
            n_tris: tris.len() as u32,
            edges: None,
            textures,
        });
        Ok(())
    }

    fn prepare_edges(&mut self) -> R<()> {
        let Some(sb) = &mut self.scene else { return Ok(()) };
        if sb.edges.is_some() {
            return Ok(());
        }
        let edges = sb.scene.edges();
        let data: Vec<EdgeInfo> = edges
            .iter()
            .map(|e| EdgeInfo {
                a: [e.a.x, e.a.y, e.a.z],
                obj: e.obj,
                b: [e.b.x, e.b.y, e.b.z],
                hard: e.hard as u32,
                n1: [e.n1.x, e.n1.y, e.n1.z],
                p1: 0.0,
                n2: [e.n2.x, e.n2.y, e.n2.z],
                p2: 0.0,
            })
            .collect();
        sb.edges = Some((structured(&self.device, &data)?, data.len() as u32));
        Ok(())
    }

    fn detail_srv(&mut self, d: &Arc<Detail>) -> R<ID3D11ShaderResourceView> {
        if let Some(u) = self.details.iter().find(|u| Arc::ptr_eq(&u.src, d)) {
            return Ok(u.srv.clone());
        }
        let srv = upload_texture(&self.device, &self.ctx, &d.tex)?;
        self.details.push(Uploaded { src: d.clone(), srv: srv.clone() });
        // Keep only the newest few patches.
        if self.details.len() > 4 {
            self.details.remove(0);
        }
        Ok(srv)
    }

    fn targets(&mut self, w: u32, h: u32) -> R<usize> {
        if let Some(i) = self.targets.iter().position(|t| t.w == w && t.h == h) {
            return Ok(i);
        }
        let d = &self.device;
        let t = Targets {
            w,
            h,
            color: target(d, w, h, DXGI_FORMAT_B8G8R8A8_UNORM)?,
            ids: target(d, w, h, DXGI_FORMAT_R32_UINT)?,
            k: target(d, w, h, DXGI_FORMAT_R32_FLOAT)?,
            depth: depth_target(d, w, h)?,
            gcolor: target(d, w, h, DXGI_FORMAT_B8G8R8A8_UNORM)?,
            gids: target(d, w, h, DXGI_FORMAT_R32_UINT)?,
            gdepth: depth_target(d, w, h)?,
            fcolor: target(d, w, h, DXGI_FORMAT_B8G8R8A8_UNORM)?,
            fids: target(d, w, h, DXGI_FORMAT_R32_UINT)?,
        };
        // Moving and still pictures have different sizes: keep both.
        if self.targets.len() >= 2 {
            self.targets.remove(0);
        }
        self.targets.push(t);
        Ok(self.targets.len() - 1)
    }

    fn outputs(&mut self, w: u32, h: u32) -> R<usize> {
        if let Some(i) = self.outputs.iter().position(|t| t.w == w && t.h == h) {
            return Ok(i);
        }
        let d = &self.device;
        let o = Outputs {
            w,
            h,
            color: target(d, w, h, DXGI_FORMAT_B8G8R8A8_UNORM)?,
            ids: target(d, w, h, DXGI_FORMAT_R32_UINT)?,
            k: target(d, w, h, DXGI_FORMAT_R32_FLOAT)?,
            staging: [
                staging(d, w, h, DXGI_FORMAT_B8G8R8A8_UNORM)?,
                staging(d, w, h, DXGI_FORMAT_R32_UINT)?,
                staging(d, w, h, DXGI_FORMAT_R32_FLOAT)?,
            ],
        };
        if self.outputs.len() >= 2 {
            self.outputs.remove(0);
        }
        self.outputs.push(o);
        Ok(self.outputs.len() - 1)
    }

    /// Everything the path tracer needs for this scene and picture size; an
    /// error only turns path tracing off (the picture is then rasterised).
    fn prepare_pt(&mut self, scene: &Arc<Scene>, w: u32, h: u32) -> R<()> {
        if self.pt_shaders.is_none() {
            let src = format!("{HLSL}\n{PT_HLSL}");
            let made = (|| -> R<PtShaders> {
                let cs = compile_src(&src, "cs_trace", "cs_5_0")?;
                let ps = compile_src(&src, "ps_pt_resolve", "ps_5_0")?;
                let (mut trace, mut resolve) = (None, None);
                unsafe {
                    self.device.CreateComputeShader(&cs, None::<&ID3D11ClassLinkage>, Some(&mut trace)).map_err(err)?;
                    self.device.CreatePixelShader(&ps, None::<&ID3D11ClassLinkage>, Some(&mut resolve)).map_err(err)?;
                }
                Ok(PtShaders { trace: trace.ok_or("no shader")?, resolve: resolve.ok_or("no shader")? })
            })();
            if let Err(e) = &made {
                eprintln!("path tracing unavailable: {e}");
            }
            self.pt_shaders = Some(made);
        }
        if let Some(Err(e)) = &self.pt_shaders {
            return Err(e.clone());
        }
        if !self.pt_scene.as_ref().map(|p| Arc::ptr_eq(&p.scene, scene)).unwrap_or(false) {
            self.pt_scene = None;
            self.pt_scene = Some(build_pt_scene(&self.device, scene)?);
        }
        if !self.pt_accum.as_ref().map(|a| a.w == w && a.h == h).unwrap_or(false) {
            self.pt_accum = Some(pt_accum(&self.device, w, h)?);
        }
        Ok(())
    }

    /// Put the hardware ray-traced picture (BGRA) into a texture the shaders read.
    fn upload_hw(&mut self, pix: &[u8], w: u32, h: u32) -> R<()> {
        if !self.hw_tex.as_ref().map(|t| t.0 == w && t.1 == h).unwrap_or(false) {
            self.hw_tex = None;
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            let mut tex: Option<ID3D11Texture2D> = None;
            unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut tex)) }.map_err(err)?;
            let tex = tex.ok_or("no texture")?;
            let mut srv = None;
            unsafe { self.device.CreateShaderResourceView(&tex, None, Some(&mut srv)) }.map_err(err)?;
            self.hw_tex = Some((w, h, tex, srv.ok_or("no view")?));
        }
        if let Some((_, _, tex, _)) = &self.hw_tex {
            if pix.len() >= (w * h * 4) as usize {
                unsafe { self.ctx.UpdateSubresource(tex, 0, None, pix.as_ptr() as *const _, w * 4, 0) };
            }
        }
        Ok(())
    }

    fn alphas_srv(&mut self, opacity: &Option<Arc<Vec<f32>>>) -> R<(ID3D11ShaderResourceView, u32)> {
        let Some(o) = opacity else { return Ok((self.empty_alphas.clone(), 0)) };
        if o.is_empty() {
            return Ok((self.empty_alphas.clone(), 0));
        }
        if let Some((src, srv)) = &self.alphas {
            if Arc::ptr_eq(src, o) {
                return Ok((srv.clone(), o.len() as u32));
            }
        }
        let srv = structured(&self.device, o)?;
        self.alphas = Some((o.clone(), srv.clone()));
        Ok((srv, o.len() as u32))
    }

    #[allow(clippy::too_many_arguments)]
    fn render(&mut self, scene: &Arc<Scene>, details: &[Option<Arc<Detail>>], cam: &Camera, w: usize, h: usize, opts: &RenderOptions, reuse: Option<Frame>) -> R<Frame> {
        let t_start = Instant::now();
        let ms = |t: Instant| t.elapsed().as_secs_f32() * 1000.0;
        let mut stats = RenderStats { tris_in: scene.tris.len(), tris_kept: scene.tris.len(), gpu: true, ..Default::default() };
        let (w, h) = (w.max(1), h.max(1));
        let realistic_style = matches!(opts.style, RenderStyle::Solid | RenderStyle::SolidEdges);
        // Path tracing (realistic look, still view) averages its own jittered
        // samples, so the raster underneath (ids, depth) needs no supersampling.
        let mut path_trace = opts.realistic && opts.path_trace && realistic_style;
        // First choice: the graphics card's ray-tracing hardware (hwrt.rs);
        // otherwise the path tracer below, on Direct3D 11 compute shaders.
        let mut hw: Option<u32> = None;
        if path_trace && crate::hwrt::available() {
            match crate::hwrt::trace(scene, cam, w, h, opts, std::mem::take(&mut self.hw_buf)) {
                Ok((pix, n)) => {
                    self.upload_hw(&pix, w as u32, h as u32)?;
                    self.hw_buf = pix;
                    hw = Some(n);
                }
                Err(e) => eprintln!("hardware ray tracing: {e}"),
            }
        }
        if path_trace && hw.is_none() {
            if let Err(e) = self.prepare_pt(scene, w.max(1) as u32, h.max(1) as u32) {
                eprintln!("{e}");
                path_trace = false;
            }
        }
        let ss = if path_trace { 1 } else { opts.supersample.clamp(1, 4) };
        let (rw, rh) = ((w * ss) as u32, (h * ss) as u32);
        if rw > 16384 || rh > 16384 {
            return Err("picture too large for the graphics card".into());
        }

        let t = Instant::now();
        self.prepare_scene(scene)?;
        let lines = opts.style != RenderStyle::Solid;
        if lines {
            self.prepare_edges()?;
        }
        let mut dets: [Option<(ID3D11ShaderResourceView, [f32; 4], [f32; 2])>; 2] = [None, None];
        for (i, slot) in dets.iter_mut().enumerate() {
            if let Some(Some(d)) = details.get(i) {
                let srv = self.detail_srv(d)?;
                *slot = Some((srv, d.rect, [2.0 / d.tex.w.max(1) as f32, 2.0 / d.tex.h.max(1) as f32]));
            }
        }
        let (alpha_srv, n_obj) = self.alphas_srv(&opts.opacity)?;
        let ti = self.targets(rw, rh)?;
        let oi = self.outputs(w as u32, h as u32)?;
        stats.project_ms = ms(t);

        // Per-picture constants, as in render.rs `Setup`.
        let b = cam.basis();
        let half = (cam.fov.to_radians() / 2.0).tan();
        let (rwf, rhf) = (rw as f32, rh as f32);
        let focal = (rhf / 2.0) / half;
        let ortho = (rhf / 2.0) / (cam.dist * half);
        let near = (cam.dist * 0.01).max(0.02);
        let key = (b.up * 0.75 - b.right * 0.45 - b.fwd * 0.55).norm();
        let fill = (b.right * 0.6 - b.fwd * 0.5 - b.up * 0.2).norm();
        let reach = cam.dist + scene.radius * 20.0 + 100.0;
        let style = match opts.style {
            RenderStyle::Solid => 0,
            RenderStyle::SolidEdges => 1,
            RenderStyle::HiddenLine => 2,
            RenderStyle::Wireframe => 3,
        };
        let v4 = |v: crate::render::V3, w: f32| [v.x, v.y, v.z, w];
        let mut cbd = FrameCb {
            eye_focal: v4(b.eye, focal),
            right_ortho: v4(b.right, ortho),
            up_near: v4(b.up, near),
            fwd_persp: v4(b.fwd, if cam.perspective { 1.0 } else { 0.0 }),
            key_cx: v4(key, rwf / 2.0),
            fill_cy: v4(fill, rhf / 2.0),
            size: [rwf, rhf, cam.dist - reach, cam.dist + reach],
            modes: [opts.highlight.unwrap_or(u32::MAX), style, 0, ss as u32],
            misc: [0.0, 0.0, cam.dist * 0.004, (opts.line_width * ss as f32 * 0.5).max(0.5)],
            ink: [opts.ink[0], opts.ink[1], opts.ink[2], 1.0],
            bg_top: [opts.bg_top[0], opts.bg_top[1], opts.bg_top[2], 1.0],
            bg_bottom: [opts.bg_bottom[0], opts.bg_bottom[1], opts.bg_bottom[2], 1.0],
            counts: [n_obj, 0, 0, 0],
            ..Default::default()
        };
        if let Some((_, r, m)) = &dets[0] {
            cbd.det0 = *r;
            cbd.det_margin[0] = m[0];
            cbd.det_margin[1] = m[1];
            cbd.misc[0] = 1.0;
        }
        if let Some((_, r, m)) = &dets[1] {
            cbd.det1 = *r;
            cbd.det_margin[2] = m[0];
            cbd.det_margin[3] = m[1];
            cbd.misc[1] = 1.0;
        }
        // Realistic look (solid styles): a key light fixed above the board (below
        // it when looking at the bottom) that casts shadows.
        let realistic = opts.realistic && matches!(opts.style, RenderStyle::Solid | RenderStyle::SolidEdges);
        let mut shadow_key = None;
        if realistic {
            let side = if b.eye.z >= scene.center.z { 1.0f32 } else { -1.0 };
            let l = opts.light.dir(side);
            (cbd.light_col, cbd.env) = opts.light.shader();
            let lf = -l;
            let helper = if lf.x.abs() < 0.9 { crate::render::v3(1.0, 0.0, 0.0) } else { crate::render::v3(0.0, 1.0, 0.0) };
            let lr = lf.cross(helper).norm();
            let lu = lr.cross(lf).norm();
            let ext = scene.radius * 1.3 + 2.0;
            cbd.real_light = v4(l, 1.0);
            cbd.sh_r = v4(lr, 1.0 / ext);
            cbd.sh_u = v4(lu, 1.0 / SHADOW_SIZE as f32);
            cbd.sh_f = v4(lf, 1.0 / (2.0 * ext));
            cbd.sh_c = v4(scene.center, side);
            let alpha_ptr = opts.opacity.as_ref().map(|o| Arc::as_ptr(o) as usize).unwrap_or(0);
            shadow_key = Some((Arc::as_ptr(scene) as usize, side as i32, alpha_ptr, [0, 0, opts.light.azimuth.to_bits(), opts.light.elevation.to_bits()]));
            if self.shadow.is_none() {
                self.shadow = Some(shadow_map(&self.device, SHADOW_SIZE)?);
            }
        }
        let ghosts = opts.style != RenderStyle::Wireframe
            && opts.opacity.as_ref().map(|o| o.iter().any(|&a| a > 0.005 && a < 0.995)).unwrap_or(false);

        let t = Instant::now();
        let mut pt_update: Option<(PtKey, u32)> = None;
        let sb = self.scene.as_ref().ok_or("no scene")?;
        let tg = &self.targets[ti];
        let out = &self.outputs[oi];
        let ctx = &self.ctx;
        let sh = &self.shaders;
        let stt = &self.states;
        let none_srv: [Option<ID3D11ShaderResourceView>; 18] = Default::default();
        let set_cb = |cbd: &FrameCb| -> R<()> {
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            unsafe {
                ctx.Map(&self.cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m)).map_err(err)?;
                std::ptr::copy_nonoverlapping(cbd as *const FrameCb as *const u8, m.pData as *mut u8, std::mem::size_of::<FrameCb>());
                ctx.Unmap(&self.cb, 0);
            }
            Ok(())
        };
        let viewport = |w: u32, h: u32| unsafe {
            ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w as f32, Height: h as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
        };
        let tex_srvs = |i: usize| sb.textures.get(i).map(|u| u.srv.clone());
        unsafe {
            set_cb(&cbd)?;
            ctx.IASetInputLayout(None::<&ID3D11InputLayout>);
            ctx.RSSetState(&stt.raster);
            ctx.VSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            ctx.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            ctx.PSSetSamplers(0, Some(&[Some(stt.sampler.clone())]));
            ctx.VSSetShaderResources(0, Some(&none_srv));
            ctx.PSSetShaderResources(0, Some(&none_srv));
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);

            // 0. Realistic look: the shadow map, seen from the key light (only
            //    when the scene, the light's side or the opacity changed).
            if let (Some(key), Some(sm)) = (shadow_key, &self.shadow) {
                if sm.key != Some(key) {
                    viewport(SHADOW_SIZE, SHADOW_SIZE);
                    ctx.ClearDepthStencilView(&sm.dsv, D3D11_CLEAR_DEPTH.0, 0.0, 0);
                    ctx.OMSetRenderTargets(None, &sm.dsv);
                    ctx.OMSetDepthStencilState(&stt.depth_on, 0);
                    ctx.VSSetShaderResources(0, Some(&[Some(sb.verts.clone()), Some(sb.tris.clone()), Some(alpha_srv.clone())]));
                    ctx.VSSetShader(&sh.vs_shadow, None);
                    ctx.PSSetShader(None::<&ID3D11PixelShader>, None);
                    ctx.Draw(sb.n_tris * 3, 0);
                    ctx.OMSetRenderTargets(None, None::<&ID3D11DepthStencilView>);
                }
                ctx.PSSetShaderResources(13, Some(&[Some(sm.srv.clone())]));
                ctx.PSSetSamplers(1, Some(&[Some(stt.shadow_sampler.clone())]));
            }
            viewport(rw, rh);

            // 1. Background gradient; ids "nothing", depth "nothing".
            ctx.ClearDepthStencilView(&tg.depth, D3D11_CLEAR_DEPTH.0, 0.0, 0);
            ctx.OMSetRenderTargets(Some(&[Some(tg.color.rtv.clone()), Some(tg.ids.rtv.clone()), Some(tg.k.rtv.clone())]), None::<&ID3D11DepthStencilView>);
            ctx.OMSetDepthStencilState(&stt.depth_off, 0);
            ctx.OMSetBlendState(&stt.opaque, None, 0xffff_ffff);
            ctx.VSSetShader(&sh.vs_full, None);
            ctx.PSSetShader(&sh.ps_background, None);
            ctx.Draw(3, 0);

            // 2. Solid surfaces (in wireframe only their ids and depth).
            ctx.OMSetRenderTargets(Some(&[Some(tg.color.rtv.clone()), Some(tg.ids.rtv.clone()), Some(tg.k.rtv.clone())]), &tg.depth);
            ctx.OMSetDepthStencilState(&stt.depth_on, 0);
            ctx.OMSetBlendState(if style == 3 { &stt.no_colour } else { &stt.opaque }, None, 0xffff_ffff);
            ctx.VSSetShaderResources(0, Some(&[Some(sb.verts.clone()), Some(sb.tris.clone()), Some(alpha_srv.clone())]));
            ctx.PSSetShaderResources(4, Some(&[tex_srvs(0), tex_srvs(1), dets[0].as_ref().map(|d| d.0.clone()), dets[1].as_ref().map(|d| d.0.clone())]));
            ctx.VSSetShader(&sh.vs_surface, None);
            ctx.PSSetShader(if realistic { &sh.ps_surface_real } else { &sh.ps_surface }, None);
            ctx.Draw(sb.n_tris * 3, 0);

            // 3. See-through parts: nearest one in front of the solid picture,
            //    then blended over it.
            let (cur_color, cur_ids) = if ghosts {
                cbd.modes[2] = 1;
                set_cb(&cbd)?;
                ctx.ClearDepthStencilView(&tg.gdepth, D3D11_CLEAR_DEPTH.0, 0.0, 0);
                ctx.ClearRenderTargetView(&tg.gcolor.rtv, &[0.0; 4]);
                ctx.OMSetRenderTargets(Some(&[Some(tg.gcolor.rtv.clone()), Some(tg.gids.rtv.clone())]), &tg.gdepth);
                ctx.OMSetBlendState(&stt.opaque, None, 0xffff_ffff);
                ctx.PSSetShaderResources(8, Some(&[Some(tg.k.srv.clone())]));
                ctx.PSSetShader(if realistic { &sh.ps_ghost_real } else { &sh.ps_ghost }, None);
                ctx.Draw(sb.n_tris * 3, 0);
                cbd.modes[2] = 0;
                set_cb(&cbd)?;

                ctx.OMSetRenderTargets(Some(&[Some(tg.fcolor.rtv.clone()), Some(tg.fids.rtv.clone())]), None::<&ID3D11DepthStencilView>);
                ctx.OMSetDepthStencilState(&stt.depth_off, 0);
                ctx.PSSetShaderResources(9, Some(&[Some(tg.color.srv.clone()), Some(tg.ids.srv.clone()), Some(tg.gcolor.srv.clone()), Some(tg.gids.srv.clone())]));
                ctx.VSSetShader(&sh.vs_full, None);
                ctx.PSSetShader(&sh.ps_composite, None);
                ctx.Draw(3, 0);
                ctx.PSSetShaderResources(9, Some(&none_srv[..4]));
                (&tg.fcolor, &tg.fids)
            } else {
                (&tg.color, &tg.ids)
            };

            // 3b. Path tracing: more samples added into the running average,
            //     which then replaces the colour (ids and depth stay rasterised).
            if let (true, Some(n), Some((_, _, _, srv))) = (path_trace, hw, &self.hw_tex) {
                // From the ray-tracing hardware: the averaged picture replaces the colour.
                ctx.OMSetRenderTargets(Some(&[Some(cur_color.rtv.clone())]), None::<&ID3D11DepthStencilView>);
                ctx.OMSetDepthStencilState(&stt.depth_off, 0);
                ctx.OMSetBlendState(&stt.opaque, None, 0xffff_ffff);
                ctx.PSSetShaderResources(18, Some(&[Some(srv.clone())]));
                ctx.VSSetShader(&sh.vs_full, None);
                ctx.PSSetShader(&sh.ps_hw_color, None);
                ctx.Draw(3, 0);
                ctx.PSSetShaderResources(18, Some(&[None]));
                stats.pt_samples = n;
                stats.hw_rt = true;
            } else if let (true, Some(Ok(pts)), Some(ps), Some(acc)) = (path_trace, &self.pt_shaders, &self.pt_scene, &self.pt_accum) {
                let key = PtKey {
                    scene: Arc::as_ptr(scene) as usize,
                    cam: *cam,
                    w,
                    h,
                    opacity: opts.opacity.as_ref().map(|o| Arc::as_ptr(o) as usize).unwrap_or(0),
                    highlight: opts.highlight,
                    style,
                    bg: [opts.bg_top[0].to_bits(), opts.bg_top[1].to_bits(), opts.bg_top[2].to_bits(), opts.bg_bottom[0].to_bits(), opts.bg_bottom[1].to_bits(), opts.bg_bottom[2].to_bits()],
                    light: opts.light.bits(),
                };
                let fresh = acc.key != Some(key);
                if fresh {
                    ctx.ClearUnorderedAccessViewFloat(&acc.uav, &[0.0; 4]);
                }
                let base = if fresh { 0 } else { acc.samples };
                let passes = acc.per_call.clamp(1, 32);
                ctx.CSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
                ctx.CSSetSamplers(0, Some(&[Some(stt.sampler.clone())]));
                ctx.CSSetShaderResources(0, Some(&[Some(sb.verts.clone()), Some(sb.tris.clone()), Some(alpha_srv.clone())]));
                ctx.CSSetShaderResources(4, Some(&[tex_srvs(0), tex_srvs(1)]));
                ctx.CSSetShaderResources(14, Some(&[Some(ps.nodes.clone()), Some(ps.tris.clone()), Some(ps.prims.clone())]));
                let uav = Some(acc.uav.clone());
                ctx.CSSetUnorderedAccessViews(0, 1, Some(&uav), None);
                ctx.CSSetShader(&pts.trace, None);
                for pass in 0..passes {
                    // KX_PT_BOUNCES: developer override, for measuring ray speed.
                    let bounces = std::env::var("KX_PT_BOUNCES").ok().and_then(|b| b.parse().ok()).unwrap_or(PT_BOUNCES);
                    cbd.pt0 = [base + pass + 1, 1, bounces, 0];
                    set_cb(&cbd)?;
                    ctx.Dispatch((w as u32).div_ceil(8), (h as u32).div_ceil(8), 1);
                }
                let none_uav: Option<ID3D11UnorderedAccessView> = None;
                ctx.CSSetUnorderedAccessViews(0, 1, Some(&none_uav), None);
                ctx.CSSetShaderResources(0, Some(&none_srv));
                ctx.CSSetShader(None::<&ID3D11ComputeShader>, None);
                stats.pt_samples = base + passes;
                pt_update = Some((key, base + passes));

                ctx.OMSetRenderTargets(Some(&[Some(cur_color.rtv.clone())]), None::<&ID3D11DepthStencilView>);
                ctx.OMSetDepthStencilState(&stt.depth_off, 0);
                ctx.OMSetBlendState(&stt.opaque, None, 0xffff_ffff);
                ctx.PSSetShaderResources(17, Some(&[Some(acc.srv.clone())]));
                ctx.VSSetShader(&sh.vs_full, None);
                ctx.PSSetShader(&pts.resolve, None);
                ctx.Draw(3, 0);
                ctx.PSSetShaderResources(17, Some(&[None]));
            }

            // 4. Edge lines, hidden behind surfaces except in wireframe.
            if let (true, Some((edges, n))) = (lines, &sb.edges) {
                ctx.OMSetRenderTargets(Some(&[Some(cur_color.rtv.clone())]), None::<&ID3D11DepthStencilView>);
                ctx.OMSetDepthStencilState(&stt.depth_off, 0);
                ctx.OMSetBlendState(&stt.alpha, None, 0xffff_ffff);
                ctx.VSSetShaderResources(2, Some(&[Some(alpha_srv.clone()), Some(edges.clone())]));
                ctx.PSSetShaderResources(8, Some(&[Some(tg.k.srv.clone())]));
                ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
                ctx.VSSetShader(&sh.vs_line, None);
                ctx.PSSetShader(&sh.ps_line, None);
                ctx.DrawInstanced(4, *n, 0, 0);
                ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            }

            // 5. The final picture at window size: supersampled blocks averaged.
            ctx.OMSetRenderTargets(Some(&[Some(out.color.rtv.clone()), Some(out.ids.rtv.clone()), Some(out.k.rtv.clone())]), None::<&ID3D11DepthStencilView>);
            ctx.OMSetDepthStencilState(&stt.depth_off, 0);
            ctx.OMSetBlendState(&stt.opaque, None, 0xffff_ffff);
            ctx.PSSetShaderResources(8, Some(&[Some(tg.k.srv.clone()), Some(cur_color.srv.clone()), Some(cur_ids.srv.clone())]));
            viewport(w as u32, h as u32);
            ctx.VSSetShader(&sh.vs_full, None);
            ctx.PSSetShader(&sh.ps_downsample, None);
            ctx.Draw(3, 0);
            ctx.OMSetRenderTargets(None, None::<&ID3D11DepthStencilView>);
            ctx.VSSetShaderResources(0, Some(&none_srv));
            ctx.PSSetShaderResources(0, Some(&none_srv));

            ctx.PSSetShaderResources(13, Some(&[None]));
            ctx.CopyResource(&out.staging[0], &out.color.tex);
            ctx.CopyResource(&out.staging[1], &out.ids.tex);
            ctx.CopyResource(&out.staging[2], &out.k.tex);
        }

        if let (Some(key), Some(sm)) = (shadow_key, self.shadow.as_mut()) {
            sm.key = Some(key);
        }
        let pt_t = t;

        // Read the picture, ids and depths back.
        let (mut bgra, mut ids, mut depth) = match reuse {
            Some(f) => (f.bgra, f.ids, f.depth),
            None => (Vec::new(), Vec::new(), Vec::new()),
        };
        bgra.resize(w * h * 4, 0);
        ids.resize(w * h, u32::MAX);
        depth.resize(w * h, f32::NEG_INFINITY);
        let read = |tex: &ID3D11Texture2D, dst: *mut u8, row_bytes: usize| -> R<()> {
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            unsafe {
                ctx.Map(tex, 0, D3D11_MAP_READ, 0, Some(&mut m)).map_err(err)?;
                let src = m.pData as *const u8;
                for row in 0..h {
                    std::ptr::copy_nonoverlapping(src.add(row * m.RowPitch as usize), dst.add(row * row_bytes), row_bytes);
                }
                ctx.Unmap(tex, 0);
            }
            Ok(())
        };
        read(&out.staging[0], bgra.as_mut_ptr(), w * 4)?;
        read(&out.staging[1], ids.as_mut_ptr() as *mut u8, w * 4)?;
        read(&out.staging[2], depth.as_mut_ptr() as *mut u8, w * 4)?;
        stats.raster_ms = ms(t);

        let t = Instant::now();
        if opts.axes {
            crate::render::draw_axes(&mut bgra, w, h, &b);
        }
        stats.axes_ms = ms(t);
        stats.total_ms = ms(t_start);
        // Keep each path-traced picture near 70 ms, so the window stays lively.
        if let (Some((key, samples)), Some(acc)) = (pt_update, self.pt_accum.as_mut()) {
            let took = ms(pt_t).max(1.0);
            let scale = (70.0 / took).clamp(0.5, 2.0);
            acc.per_call = ((acc.per_call as f32 * scale).round() as u32).clamp(1, 32);
            acc.key = Some(key);
            acc.samples = samples;
        }
        Ok(Frame { w, h, bgra, ids, depth, stats })
    }
}
