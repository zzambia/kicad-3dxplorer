#![cfg_attr(windows, windows_subsystem = "windows")]
//! KiCad 3Dxplorer: a 3D viewer for KiCad boards, with a GPUI-Kit interface.

mod cluster;
mod example;
mod smooth;
mod dialogs;
mod edges;
mod font;
#[cfg(windows)]
mod gpu;
mod hwrt;
mod i18n;
mod mcp;
mod overlay;
mod pcb;
mod render;
mod sample;
mod scene;
mod sexpr;
mod sheet;
mod stack;
mod step;
mod texture;
mod vrml;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::accordion::Accordion;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::scroll::{ScrollableElement, Scrollbar, ScrollbarMode};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme, Disableable, Icon, IconName, Sizable, Theme, ThemeMode, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pcb::Board;
use overlay::Measure;
use render::{v3, Camera, RenderStyle, Scene, V3};
use sheet::SheetLayout;
use scene::{BuildInfo, ModelCache, ModelStatus, SceneOptions};
use gpui_kit::assets::IconName as Lucide;
use texture::{Canvas2D, Detail, LayerMasks, LookOptions, MaskColor, Texture};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Preset {
    Iso,
    Top,
    Bottom,
    Front,
    Back,
    Left,
    Right,
}

impl Preset {
    const ALL: [Preset; 7] = [Preset::Iso, Preset::Top, Preset::Bottom, Preset::Front, Preset::Back, Preset::Left, Preset::Right];
    fn label(self) -> String {
        t!(match self {
            Preset::Iso => "preset-iso",
            Preset::Top => "preset-top",
            Preset::Bottom => "preset-bottom",
            Preset::Front => "preset-front",
            Preset::Back => "preset-back",
            Preset::Left => "preset-left",
            Preset::Right => "preset-right",
        })
    }
    /// (yaw, pitch) in degrees.
    fn angles(self) -> (f32, f32) {
        match self {
            Preset::Iso => (-118.0, 36.0),
            Preset::Top => (-90.0, 90.0),
            Preset::Bottom => (90.0, -90.0),
            Preset::Front => (-90.0, 0.0),
            Preset::Back => (90.0, 0.0),
            Preset::Left => (180.0, 0.0),
            Preset::Right => (0.0, 0.0),
        }
    }
}

const APP_NAME: &str = "KiCad 3Dxplorer";

/// The program icon (drawn by tools/make_icon.py), shown in the title bar.
/// The same picture is in the .exe as the Windows icon (see build.rs).
fn app_icon() -> Arc<gpui::Image> {
    static ICON: std::sync::OnceLock<Arc<gpui::Image>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, include_bytes!("../assets/icon/app.png").to_vec()))
    })
    .clone()
}

/// Colours of the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ThemeChoice {
    System,
    Light,
    Dark,
}

/// Background behind the 3D board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bg3D {
    Auto,
    Light,
    Dark,
}

fn appearance_is_dark(window: &Window) -> bool {
    matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark)
}

/// Switch the window colours; the dark look is a soft slate rather than black.
fn apply_theme(choice: ThemeChoice, window: &mut Window, cx: &mut App) {
    let dark = match choice {
        ThemeChoice::System => appearance_is_dark(window),
        ThemeChoice::Light => false,
        ThemeChoice::Dark => true,
    };
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, Some(window), cx);
    Theme::update(cx, |t| {
        let c = |v: u32| -> Hsla { rgb(v).into() };
        // A friendly blue accent instead of the default black / white one.
        let (accent, hover, active) = if dark { (0x3b82f6, 0x5b9bff, 0x2f6fd6) } else { (0x2563eb, 0x3b76f0, 0x1d4fc4) };
        t.primary = c(accent);
        t.primary_hover = c(hover);
        t.primary_active = c(active);
        t.primary_foreground = c(0xffffff);
        t.button_primary = c(accent);
        t.button_primary_hover = c(hover);
        t.button_primary_active = c(active);
        t.button_primary_foreground = c(0xffffff);
        t.ring = c(accent);
        if dark {
            t.background = c(0x22262d);
            t.sidebar = c(0x1c2026);
            t.title_bar = c(0x1a1d22);
            t.popover = c(0x2a2f37);
            t.border = c(0x353b45);
            t.accordion = c(0x1c2026);
            t.list_hover = c(0x2b313a);
            t.list_active = c(0x2f4058);
        } else {
            t.background = c(0xf7f8fa);
            t.sidebar = c(0xf1f3f6);
            t.title_bar = c(0xe9ecf0);
            t.accordion = c(0xf1f3f6);
            t.list_hover = c(0xe3e7ed);
            t.list_active = c(0xd6e4f7);
        }
    });
    // Scrollbars stay visible so they can be dragged with the mouse.
    Theme::set_scrollbar_mode(ScrollbarMode::Always, cx);
}

#[derive(Clone, Copy, PartialEq)]
struct RenderKey {
    w: usize,
    h: usize,
    cam: Camera,
    version: u64,
    highlight: Option<u32>,
    dark: bool,
    ss: usize,
    axes: bool,
    detail: u64,
    style: RenderStyle,
    /// Version of the components' visibility and opacity.
    vis: u64,
    /// Drawn by the graphics card.
    gpu: bool,
    /// Realistic look.
    realistic: bool,
    /// Path-tracing round: a new number asks for more samples on the same view.
    pt: u32,
    /// The light (kind, strength, position), exactly.
    light: [u32; 4],
}

#[derive(Default)]
struct ViewState {
    bounds: Option<Bounds<Pixels>>,
    scale: f32,
    key: Option<RenderKey>,
    image: Option<Arc<RenderImage>>,
    stale: Vec<Arc<RenderImage>>,
    frame: Option<render::Frame>,
    /// The 3D picture without measurements, so they can be redrawn quickly.
    base: Vec<u8>,
    /// Which version of the measurements is drawn on `image`.
    overlay: Option<u64>,
    last_ms: f32,
    /// Timing of the current frame, for `--profile`.
    prof: FrameTiming,
    /// A picture is being drawn on a worker thread.
    busy: bool,
    /// A finished picture waiting to be shown, with what it was drawn for.
    incoming: Option<(RenderKey, render::Frame)>,
    /// Memory of a picture no longer shown, reused by the next one.
    spare: Option<render::Frame>,
    /// The picture on screen matches the current camera and settings.
    current: bool,
    /// Path tracing: rounds asked for so far, and samples in the picture shown.
    pt_round: u32,
    pt_samples: u32,
}

/// Where one window frame's time went (filled while drawing, read by `--profile`).
#[derive(Clone, Copy, Default)]
struct FrameTiming {
    /// When `Viewer::render` started building the interface.
    start: Option<Instant>,
    /// Building and laying out the interface, up to the 3D view's turn.
    ui_ms: f32,
    /// The 3D picture was drawn again this frame.
    fresh: bool,
    stats: render::RenderStats,
    /// Copying the picture, drawing the measurements and wrapping it as a GPUI image.
    image_ms: f32,
    /// When the 3D view's picture was ready, and when it was painted: in
    /// between GPUI prepares and paints the rest of the interface.
    prepared: Option<Instant>,
    painted: Option<Instant>,
    w: usize,
    h: usize,
    scale: f32,
    ss: usize,
}

/// `--profile <report.txt> [frames]`: turn the board by itself, as if dragged,
/// and write where each frame's time went.
struct Profile {
    path: PathBuf,
    frames: u32,
    seen: u32,
    rows: Vec<(f32, f32, FrameTiming)>,
}

/// Measurements drawn over the 3D view.
#[derive(Clone, Default)]
struct OverlayData {
    measures: Vec<Measure>,
    pending: Option<V3>,
    hover: Option<(V3, bool)>,
}

impl OverlayData {
    fn is_empty(&self) -> bool {
        self.measures.is_empty() && self.pending.is_none() && self.hover.is_none()
    }

    fn draw(&self, buf: &mut [u8], w: usize, h: usize, cam: &Camera, scale: f32) {
        if self.is_empty() {
            return;
        }
        let mut c = overlay::Canvas::new(buf, w, h);
        let ink = overlay::Ink::SCREEN;
        for (i, m) in self.measures.iter().enumerate() {
            let t = format!("{}: {}", i + 1, m.label());
            overlay::draw_measure(&mut c, cam, (w, h), (0.0, 0.0), m, scale, &ink, Some(&t));
        }
        overlay::draw_pending(&mut c, cam, (w, h), self.pending, self.hover, scale, &ink);
    }
}

/// Colour and width of edge lines on screen for a style and background.
fn screen_options(style: RenderStyle, dark: bool, ss: usize, scale: f32) -> render::RenderOptions {
    let (bg_top, bg_bottom) = bg_colors(dark);
    let mut o = render::RenderOptions::new(bg_top, bg_bottom, ss);
    o.style = style;
    o.ink = if dark && style == RenderStyle::Wireframe { [0.86, 0.90, 0.96] } else { [0.07, 0.08, 0.10] };
    o.line_width = scale.max(1.0);
    // Quick pictures (while moving) may use the simplified far-away model parts.
    o.lod = ss == 1;
    o
}

struct Drag {
    button: MouseButton,
    last: Point<Pixels>,
    start: Point<Pixels>,
    moved: bool,
    pan: bool,
}

struct Screenshot {
    path: PathBuf,
    frames: u32,
    /// `--click x,y` / `--hover x,y` (logical pixels): pointer actions sent
    /// before the picture is taken, e.g. to show an open menu.
    actions: Vec<(bool, f32, f32)>,
}

/// The pointer actions of `--click x,y` and `--hover x,y`, in order.
fn arg_pointer_actions() -> Vec<(bool, f32, f32)> {
    let args: Vec<String> = std::env::args().collect();
    let mut out = Vec::new();
    for (i, a) in args.iter().enumerate() {
        let click = match a.as_str() {
            "--click" => true,
            "--hover" => false,
            _ => continue,
        };
        let n: Vec<f32> = args.get(i + 1).map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default();
        if let [x, y] = n[..] {
            out.push((click, x, y));
        }
    }
    out
}

/// Frames between pointer actions in screenshot mode, and before the first.
const ACTION_FRAMES: u32 = 25;

struct Viewer {
    board: Option<Arc<Board>>,
    masks: Option<LayerMasks>,
    textures: Option<(Arc<Texture>, Arc<Texture>)>,
    scene: Arc<Scene>,
    info: Option<BuildInfo>,
    cache: ModelCache,
    look: LookOptions,
    sopts: SceneOptions,
    cam: Camera,
    preset: Option<Preset>,
    bg3d: Bg3D,
    theme_choice: ThemeChoice,
    /// Which sidebar sections are open: view, colour, board, measurements,
    /// components, layer stack, nets.
    open_sections: [bool; 7],
    /// A short message for the status bar (e.g. picture saved) and when it was set.
    notice: Option<(String, Instant)>,
    title: String,
    axes: bool,
    selected: Option<usize>,
    error: Option<String>,
    view: Rc<RefCell<ViewState>>,
    drag: Option<Drag>,
    fast_until: Option<Instant>,
    version: u64,
    shot: Option<Screenshot>,
    profile: Option<Profile>,
    /// Sharper texture patches for the part of the board being looked at (top, bottom).
    detail: [Option<Arc<Detail>>; 2],
    detail_busy: bool,
    /// Bumped whenever the board or its look changes, so stale patches are dropped.
    detail_gen: u64,
    detail_ver: u64,
    /// How the 3D view is drawn (solid, with edges, hidden lines, wireframe).
    style: RenderStyle,
    /// Clicks on the view pick points for measurements.
    measure_mode: bool,
    /// Snap to pads, holes and board corners while measuring.
    snap: bool,
    measures: Vec<Measure>,
    pending: Option<V3>,
    hover: Option<(V3, bool)>,
    /// Points worth snapping to, in scene coordinates.
    snap_points: Vec<(V3, u32)>,
    /// Components hidden by hand (index = footprint).
    hidden: Vec<bool>,
    /// Opacity chosen for each component, 0..1 (kept while it is hidden).
    alpha: Vec<f32>,
    /// What the renderer gets: 0 for hidden, else the opacity.
    opacity: Arc<Vec<f32>>,
    vis_ver: u64,
    /// The opacity slider of the selected component, and which one it shows.
    opacity_slider: Option<Entity<SliderState>>,
    slider_for: Option<usize>,
    /// Bumped whenever the measurements drawn on the view change.
    overlay_ver: u64,
    /// Height of the component list, fitted to the room left in the sidebar.
    list_h: Rc<std::cell::Cell<f32>>,
    /// Footprint indices in list order, and the list's scroll position. Only
    /// the rows in view are built, so a long list costs nothing while turning.
    comp_order: Rc<Vec<usize>>,
    /// Width of the component list's reference column, in pixels.
    ref_w: f32,
    comp_scroll: UniformListScrollHandle,
    /// Bottom edge of the sidebar in the window, measured while drawing.
    sidebar_bottom: Rc<std::cell::Cell<f32>>,
    /// Draw the 3D view with the graphics card (falls back to the processor).
    gpu: bool,
    /// Realistic look on the graphics card (lighting at each pixel, reflections, shadows).
    realistic: bool,
    /// With the realistic look, path-trace the view while it is still.
    pathtrace: bool,
    /// The graphics card failed and the user has been told.
    gpu_failed: bool,
    /// Without the Direct3D renderer (macOS, Linux): a graphics card with
    /// ray-tracing hardware is there, so path tracing is offered.
    hw_rt: bool,
    /// The light of the realistic look and path tracing, set with the
    /// lighting panel over the 3D view.
    light: render::Lighting,
    /// The lighting panel is open.
    light_open: bool,
    light_slider: Option<Entity<SliderState>>,
    /// Where the light position pad is in the window, measured while drawing.
    light_pad: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    /// The light's dot is being dragged.
    light_drag: bool,
    /// AI agents may control this window through the MCP server (`--mcp`).
    mcp_live: Option<mcp::Live>,
    /// Turn agent control on at the first frame (`--mcp-window`).
    mcp_auto: bool,
    /// Draw the board as its layer stack (see stack.rs).
    stack_on: bool,
    /// How far apart the layers are drawn, 0..1.
    explode: f32,
    /// Colour, visibility and opacity of each layer of the stackup.
    layer_looks: Vec<stack::LayerLook>,
    /// The layer picked in the list, and whether only it is shown.
    layer_sel: Option<usize>,
    layer_solo: bool,
    /// Flat shapes of every layer (made when first needed).
    stack_geo: Option<Arc<stack::StackGeo>>,
    explode_slider: Option<Entity<SliderState>>,
    layer_slider: Option<Entity<SliderState>>,
    layer_slider_for: Option<usize>,
    /// The highlighted net (index into the board's nets).
    net: Option<u32>,
    /// Nets in list order, with their pad counts.
    net_order: Rc<Vec<(u32, usize)>>,
    net_scroll: UniformListScrollHandle,
}

/// The component list never gets shorter than this; the sidebar scrolls instead.
const LIST_MIN_H: f32 = 220.0;
/// Height of one row of the component list (all rows are the same height).
const COMP_ROW_H: f32 = 30.0;
/// Side of the light position pad, and of the light's dot on it (pixels).
const LIGHT_PAD: f32 = 112.0;
const LIGHT_DOT: f32 = 16.0;
/// Colours offered for a layer of the stack.
const LAYER_PALETTE: [[f32; 3]; 14] = [
    [0.83, 0.56, 0.30],
    [0.85, 0.70, 0.25],
    [0.80, 0.20, 0.20],
    [0.95, 0.55, 0.15],
    [0.95, 0.85, 0.20],
    [0.20, 0.65, 0.30],
    [0.10, 0.45, 0.20],
    [0.20, 0.75, 0.85],
    [0.20, 0.40, 0.85],
    [0.55, 0.30, 0.80],
    [0.90, 0.40, 0.65],
    [0.78, 0.72, 0.48],
    [0.95, 0.95, 0.95],
    [0.15, 0.15, 0.17],
];
/// Path-traced samples averaged before the window stops refining a still view.
const PT_TARGET: u32 = 256;

/// Which part of a board face needs a sharper texture, and how sharp.
#[derive(Clone, Copy, Debug)]
struct DetailSpec {
    side: usize,
    origin: (f64, f64),
    wmm: f64,
    hmm: f64,
    scale: f64,
}

/// Largest sharper patch, in texels (about 2900 × 2900).
const DETAIL_MAX_TEXELS: f64 = 8.5e6;
/// Sharpest texture density, texels per millimetre.
const DETAIL_MAX_SCALE: f64 = 320.0;

impl Viewer {
    fn new(file: Option<PathBuf>, shot: Option<PathBuf>) -> Self {
        let mut v = Viewer {
            board: None,
            masks: None,
            textures: None,
            scene: Arc::new(Scene::default()),
            info: None,
            cache: ModelCache::default(),
            look: LookOptions { mask: true, silk: true, copper: true, mask_color: MaskColor::Green },
            sopts: SceneOptions { components: true, smd: true, tht: true, models: true, silk: None, solder: !std::env::args().any(|a| a == "--no-solder"), dnp: std::env::args().any(|a| a == "--dnp") },
            cam: Camera { target: v3(0.0, 0.0, 0.0), dist: 100.0, yaw: -118.0, pitch: 36.0, perspective: true, fov: 30.0 },
            preset: Some(Preset::Iso),
            bg3d: Bg3D::Auto,
            theme_choice: ThemeChoice::System,
            open_sections: [true, true, false, false, true, false, false],
            notice: None,
            title: String::new(),
            axes: true,
            selected: None,
            error: None,
            view: Rc::new(RefCell::new(ViewState { scale: 1.0, ..Default::default() })),
            drag: None,
            fast_until: None,
            version: 0,
            shot: shot.map(|path| Screenshot { path, frames: 0, actions: arg_pointer_actions() }),
            profile: None,
            detail: [None, None],
            detail_busy: false,
            detail_gen: 0,
            detail_ver: 0,
            style: RenderStyle::Solid,
            measure_mode: false,
            snap: true,
            measures: Vec::new(),
            pending: None,
            hover: None,
            snap_points: Vec::new(),
            hidden: Vec::new(),
            alpha: Vec::new(),
            opacity: Arc::new(Vec::new()),
            vis_ver: 0,
            opacity_slider: None,
            slider_for: None,
            overlay_ver: 0,
            list_h: Rc::new(std::cell::Cell::new(380.0)),
            comp_order: Rc::new(Vec::new()),
            ref_w: 52.0,
            comp_scroll: UniformListScrollHandle::new(),
            gpu: cfg!(windows) && !std::env::args().any(|a| a == "--cpu"),
            realistic: std::env::args().any(|a| a == "--realistic" || a == "--pathtrace"),
            pathtrace: std::env::args().any(|a| a == "--pathtrace"),
            gpu_failed: false,
            hw_rt: !cfg!(windows) && hwrt::available(),
            // `--light kind,intensity,azimuth,elevation`, `--light-panel`.
            light: std::env::args()
                .skip_while(|a| a != "--light")
                .nth(1)
                .and_then(|l| render::Lighting::parse(&l))
                .unwrap_or_default(),
            light_open: std::env::args().any(|a| a == "--light-panel"),
            light_slider: None,
            light_pad: Rc::new(std::cell::Cell::new(None)),
            light_drag: false,
            mcp_live: None,
            mcp_auto: std::env::args().any(|a| a == "--mcp-window"),
            stack_on: std::env::args().any(|a| a == "--stack"),
            explode: std::env::args().skip_while(|a| a != "--explode").nth(1).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0).clamp(0.0, 1.0),
            layer_looks: Vec::new(),
            layer_sel: None,
            layer_solo: false,
            stack_geo: None,
            explode_slider: None,
            layer_slider: None,
            layer_slider_for: None,
            net: None,
            net_order: Rc::new(Vec::new()),
            net_scroll: UniformListScrollHandle::new(),
            sidebar_bottom: Rc::new(std::cell::Cell::new(0.0)),
        };
        match file {
            Some(p) => v.load_path(p),
            None => v.load_sample(),
        }
        // `--net <name>`: highlight that net from the start.
        if let Some(name) = std::env::args().skip_while(|a| a != "--net").nth(1) {
            let found = v.board.as_ref().and_then(|b| b.nets.iter().position(|n| n.eq_ignore_ascii_case(&name)));
            if let Some(i) = found {
                v.set_net(Some(i as u32));
            }
        }
        v
    }

    /// The example board (Tiny Tapeout demo board, see example.rs); if it cannot be
    /// unpacked, the small board drawn by sample.rs.
    fn load_sample(&mut self) {
        if let Some(path) = example::board_path() {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if let Ok(bytes) = std::fs::read(&path) {
                if let Ok(mut b) = pcb::parse_board(&String::from_utf8_lossy(&bytes), &name) {
                    b.path = Some(path);
                    self.error = None;
                    self.set_board(b);
                    return;
                }
            }
        }
        match pcb::parse_board(&sample::board_text(), &t!("sample-board-name")) {
            Ok(b) => self.set_board(b),
            Err(e) => self.error = Some(e),
        }
    }

    fn load_path(&mut self, path: PathBuf) {
        // A KiCad project opens the board that goes with it.
        let path = dialogs::board_for(&path);
        // Absolute, so models found through the board's folder (${KIPRJMOD})
        // resolve the same whatever the current folder is.
        let path = std::path::absolute(&path).unwrap_or(path);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let text = match std::fs::read(&path) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) => {
                self.error = Some(t!("error-open", name = name, error = e));
                if self.board.is_none() {
                    self.load_sample();
                }
                return;
            }
        };
        match pcb::parse_board(&text, &name) {
            Ok(mut b) => {
                b.path = Some(path);
                self.error = None;
                self.set_board(b);
            }
            Err(e) => {
                self.error = Some(t!("error-board", name = name, error = e));
                if self.board.is_none() {
                    self.load_sample();
                }
            }
        }
    }

    fn set_board(&mut self, board: Board) {
        self.masks = Some(LayerMasks::build(&board));
        self.snap_points = snap_points(&board);
        self.hidden = vec![false; board.footprints.len()];
        self.alpha = vec![1.0; board.footprints.len()];
        self.slider_for = None;
        self.update_opacity();
        // The component list's order (R1, R2, R10…), sorted once per board.
        // Artwork placed as a footprint (logos, text labels) has no pads and
        // no 3D model: it is part of the board's printing, not a component.
        let mut order: Vec<usize> = (0..board.footprints.len()).filter(|&i| {
            let f = &board.footprints[i];
            !(f.pads.is_empty() && f.models.is_empty())
        }).collect();
        order.sort_by_cached_key(|&i| natural_key(&board.footprints[i].reference));
        // Reference column: wide enough for this board's references (within
        // limits); longer ones end in an ellipsis.
        let longest = order.iter().map(|&i| board.footprints[i].reference.chars().count()).max().unwrap_or(0);
        self.ref_w = (longest as f32 * 8.2 + 6.0).clamp(52.0, 104.0);
        self.comp_order = Rc::new(order);
        // Layers and nets of the new board.
        let (mask, _) = self.look.mask_color.rgb();
        self.layer_looks = stack::default_looks(&board, mask.map(|c| c as f32 / 255.0));
        self.layer_sel = None;
        self.layer_solo = false;
        self.layer_slider_for = None;
        self.stack_geo = None;
        self.net = None;
        let mut pads = vec![0usize; board.nets.len()];
        for p in board.footprints.iter().flat_map(|f| &f.pads) {
            if let Some(c) = pads.get_mut(p.net as usize) {
                *c += 1;
            }
        }
        let mut nets: Vec<(u32, usize)> = (1..board.nets.len() as u32).map(|i| (i, pads[i as usize])).collect();
        nets.sort_by_cached_key(|(i, _)| {
            let name = &board.nets[*i as usize];
            (name.starts_with("unconnected") || name.starts_with("Net-("), natural_key(name))
        });
        self.net_order = Rc::new(nets);
        self.board = Some(Arc::new(board));
        self.selected = None;
        self.measures.clear();
        self.pending = None;
        self.hover = None;
        self.overlay_ver += 1;
        self.rebuild_textures();
        self.apply_preset(Preset::Iso);
    }

    fn rebuild_textures(&mut self) {
        let Some(m) = &self.masks else { return };
        self.detail = [None, None];
        self.detail_gen += 1;
        self.detail_ver += 1;
        self.textures = Some((Arc::new(texture::compose(m, 0, &self.look)), Arc::new(texture::compose(m, 1, &self.look))));
        self.rebuild_scene();
    }

    fn rebuild_scene(&mut self) {
        let silk = self.look.mask_color.silk();
        self.sopts.silk = self.look.silk.then(|| [silk[0] as f32 / 255.0, silk[1] as f32 / 255.0, silk[2] as f32 / 255.0]);
        let (Some(board), Some(m), Some((top, bottom))) = (&self.board, &self.masks, &self.textures) else { return };
        if (self.stack_on || self.net.is_some()) && self.stack_geo.is_none() {
            self.stack_geo = Some(Arc::new(stack::build(board)));
        }
        let layers = scene::Layers {
            geo: self.stack_geo.clone(),
            stack: self.stack_on.then(|| stack::StackView {
                explode: self.explode,
                looks: self.layer_looks.clone(),
                net: self.net,
                obj_base: board.footprints.len() as u32 + 1,
            }),
            net: self.net,
        };
        let (scene, info) = scene::build(board, m, top.clone(), bottom.clone(), &self.sopts, &mut self.cache, &layers);
        self.scene = Arc::new(scene);
        self.info = Some(info);
        self.version += 1;
    }

    fn fit_distance(&self) -> f32 {
        self.scene.radius / (self.cam.fov.to_radians() / 2.0).sin() * 0.92
    }

    fn apply_preset(&mut self, p: Preset) {
        let (yaw, pitch) = p.angles();
        self.cam.yaw = yaw;
        self.cam.pitch = pitch;
        self.cam.target = self.scene.center;
        self.cam.dist = self.fit_distance();
        self.preset = Some(p);
    }

    /// `--profile`: note the frame that just ended, turn the board a little as if
    /// it were being dragged, and write the report when enough frames are in.
    fn profile_step(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &mut self.profile else { return };
        let prev = self.view.borrow().prof;
        p.seen += 1;
        // The first frames load the board and fill caches: leave them out.
        if p.seen > 20 {
            if let (Some(start), Some(painted)) = (prev.start, prev.painted) {
                let ms = |a: Instant, b: Instant| b.saturating_duration_since(a).as_secs_f32() * 1000.0;
                p.rows.push((ms(start, now), ms(painted, now), prev));
            }
        }
        if p.rows.len() as u32 >= p.frames {
            let report = profile_report(&p.rows, self.scene.tris.len());
            if let Some(dir) = p.path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Err(e) = std::fs::write(&p.path, report) {
                eprintln!("{e}");
            }
            cx.quit();
            return;
        }
        self.cam.yaw += 1.5;
        self.preset = None;
        self.fast_until = Some(now + Duration::from_millis(220));
        window.request_animation_frame();
    }

    fn quality(&self) -> usize {
        let interacting = self.drag.as_ref().map(|d| d.moved).unwrap_or(false)
            || self.fast_until.map(|t| Instant::now() < t).unwrap_or(false);
        if interacting || std::env::var_os("KV_MOVING").is_some() {
            1
        } else {
            2
        }
    }

    /// The part of the visible board face that would look soft with the normal
    /// texture, or None when the normal texture is sharp enough.
    fn wanted_detail(&self) -> Option<DetailSpec> {
        let board = self.board.as_ref()?;
        let base = self.masks.as_ref()?.cv;
        let (w, h) = {
            let vs = self.view.borrow();
            let b = vs.bounds?;
            (f32::from(b.size.width) * vs.scale, f32::from(b.size.height) * vs.scale)
        };
        if w < 2.0 || h < 2.0 {
            return None;
        }
        let cam = &self.cam;
        let b = cam.basis();
        let t = board.thickness as f32;
        let side = if b.eye.z >= t * 0.5 { 0 } else { 1 };
        let plane_z = if side == 0 { t } else { 0.0 };
        let half = (cam.fov.to_radians() / 2.0).tan();
        let aspect = w / h;
        // Where a ray through the screen point (nx, ny in -1..1) meets the face.
        let hit = |nx: f32, ny: f32| -> (V3, bool) {
            let (o, d) = if cam.perspective {
                (b.eye, (b.fwd + b.right * (nx * half * aspect) + b.up * (ny * half)).norm())
            } else {
                (b.eye + b.right * (nx * half * aspect * cam.dist) + b.up * (ny * half * cam.dist), b.fwd)
            };
            let far = cam.dist * 30.0;
            if d.z.abs() > 1e-6 {
                let s = (plane_z - o.z) / d.z;
                if s > 0.0 && s < far {
                    return (o + d * s, true);
                }
            }
            let p = o + d * far;
            (v3(p.x, p.y, plane_z), false)
        };
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for j in 0..=6 {
            for i in 0..=6 {
                let (p, _) = hit(i as f32 / 3.0 - 1.0, j as f32 / 3.0 - 1.0);
                // Back to board millimetres (board y points down).
                let (bx, by) = (p.x as f64, -p.y as f64);
                x0 = x0.min(bx);
                x1 = x1.max(bx);
                y0 = y0.min(by);
                y1 = y1.max(by);
            }
        }
        let (centre, centre_hit) = hit(0.0, 0.0);
        if !centre_hit {
            return None;
        }
        // Texels per millimetre that match the sharp (2× supersampled) picture.
        let focal = (h * 2.0 / 2.0) / half;
        let ppm = if cam.perspective { focal / (centre - b.eye).len().max(1e-3) } else { focal / cam.dist.max(1e-3) } as f64;
        let need = (ppm * 0.8).min(DETAIL_MAX_SCALE);
        if need <= base.scale * 1.25 {
            return None;
        }
        let mx = (x1 - x0) * 0.08;
        let my = (y1 - y0) * 0.08;
        let (bx0, by0) = base.origin;
        let (bx1, by1) = (bx0 + base.width_mm(), by0 + base.height_mm());
        let (mut rx0, mut ry0, mut rx1, mut ry1) = ((x0 - mx).max(bx0), (y0 - my).max(by0), (x1 + mx).min(bx1), (y1 + my).min(by1));
        if rx1 - rx0 < 0.05 || ry1 - ry0 < 0.05 {
            return None;
        }
        // Too big for the budget: keep a square around the centre of the view.
        let side_mm = DETAIL_MAX_TEXELS.sqrt() / need;
        let (cx, cy) = (centre.x as f64, -centre.y as f64);
        if rx1 - rx0 > side_mm {
            let a = (cx - side_mm / 2.0).clamp(rx0, rx1 - side_mm);
            (rx0, rx1) = (a, a + side_mm);
        }
        if ry1 - ry0 > side_mm {
            let a = (cy - side_mm / 2.0).clamp(ry0, ry1 - side_mm);
            (ry0, ry1) = (a, a + side_mm);
        }
        Some(DetailSpec { side, origin: (rx0, ry0), wmm: rx1 - rx0, hmm: ry1 - ry0, scale: need })
    }

    /// Start painting a sharper patch in the background when the view needs one.
    fn update_detail(&mut self, cx: &mut Context<Self>) {
        if self.detail_busy || self.quality() < 2 {
            return;
        }
        let Some(want) = self.wanted_detail() else { return };
        if let Some(d) = &self.detail[want.side] {
            let eps = 0.02;
            let covers = d.origin.0 <= want.origin.0 + eps
                && d.origin.1 <= want.origin.1 + eps
                && d.origin.0 + d.wmm >= want.origin.0 + want.wmm - eps
                && d.origin.1 + d.hmm >= want.origin.1 + want.hmm - eps;
            if covers && d.scale >= want.scale * 0.8 && d.scale <= want.scale * 2.5 {
                return;
            }
        }
        let (Some(board), Some(m)) = (self.board.clone(), self.masks.as_ref()) else { return };
        let base: Canvas2D = m.cv;
        let look = self.look;
        let gen = self.detail_gen;
        self.detail_busy = true;
        cx.spawn(async move |this, cx| {
            let d = cx
                .background_executor()
                .spawn(async move { Detail::build(&board, &base, want.side, &look, want.origin, want.wmm, want.hmm, want.scale) })
                .await;
            let _ = this.update(cx, |v, cx| {
                v.detail_busy = false;
                if v.detail_gen == gen {
                    v.detail[want.side] = Some(Arc::new(d));
                    v.detail_ver += 1;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pick(&self, pos: Point<Pixels>) -> Option<u32> {
        let vs = self.view.borrow();
        let b = vs.bounds?;
        let f = vs.frame.as_ref()?;
        let x = (f32::from(pos.x - b.origin.x) * vs.scale) as isize;
        let y = (f32::from(pos.y - b.origin.y) * vs.scale) as isize;
        if x < 0 || y < 0 {
            return None;
        }
        f.id_at(x as usize, y as usize)
    }

    /// The 3D point under the mouse, snapped to a nearby pad, hole or board
    /// corner when snapping is on. The flag tells whether it snapped.
    fn pick3d(&self, pos: Point<Pixels>) -> Option<(V3, bool)> {
        let vs = self.view.borrow();
        let b = vs.bounds?;
        let f = vs.frame.as_ref()?;
        let cam = vs.key.as_ref()?.cam;
        let x = f32::from(pos.x - b.origin.x) * vs.scale;
        let y = f32::from(pos.y - b.origin.y) * vs.scale;
        if x < 0.0 || y < 0.0 || x >= f.w as f32 || y >= f.h as f32 {
            return None;
        }
        let hit = f.point_at(&cam, x as usize, y as usize);
        if self.snap {
            let radius = 14.0 * vs.scale;
            let eye = cam.basis().eye;
            let tol = 0.4 + cam.units_per_pixel(f.h as f32) * 3.0;
            let mut best: Option<(f32, V3)> = None;
            for &(p, obj) in &self.snap_points {
                if obj > 0 && self.opacity.get(obj as usize - 1).map(|&a| a <= 0.005).unwrap_or(false) {
                    continue;
                }
                let Some((sx, sy)) = render::project(&cam, f.w, f.h, p) else { continue };
                let d2 = (sx - x).powi(2) + (sy - y).powi(2);
                if d2 > radius * radius || best.map(|(bd, _)| d2 >= bd).unwrap_or(false) {
                    continue;
                }
                // Skip points hidden behind something else.
                if sx >= 0.0 && sy >= 0.0 {
                    if let Some(q) = f.point_at(&cam, sx as usize, sy as usize) {
                        if (q - p).len() > tol && (q - eye).len() < (p - eye).len() {
                            continue;
                        }
                    }
                }
                best = Some((d2, p));
            }
            if let Some((_, p)) = best {
                return Some((p, true));
            }
        }
        hit.map(|p| (p, false))
    }

    /// A click while measuring: first point, then second point of a measurement.
    fn measure_click(&mut self, pos: Point<Pixels>) {
        let Some((p, _)) = self.pick3d(pos) else { return };
        match self.pending.take() {
            None => self.pending = Some(p),
            Some(a) => {
                if (p - a).len() > 1e-4 {
                    self.measures.push(Measure { a, b: p });
                } else {
                    self.pending = Some(a);
                }
            }
        }
        self.overlay_ver += 1;
    }

    fn set_measure_mode(&mut self, on: bool) {
        self.measure_mode = on;
        self.pending = None;
        self.hover = None;
        self.overlay_ver += 1;
        if on {
            self.open_sections[3] = true;
        }
    }

    /// Recompute what the renderer gets from the hidden flags and opacities.
    fn update_opacity(&mut self) {
        // One layer alone: the components step aside too.
        let solo = self.stack_on && self.layer_solo && self.layer_sel.is_some();
        let mut v: Vec<f32> = self.alpha.iter().zip(&self.hidden).map(|(&a, &h)| if h || solo { 0.0 } else { a }).collect();
        // The layers of the stack come after the components (their object ids
        // follow the components').
        if self.stack_on {
            for (i, l) in self.layer_looks.iter().enumerate() {
                let on = l.visible && (!self.layer_solo || self.layer_sel == Some(i));
                v.push(if on { l.opacity.clamp(0.0, 1.0) } else { 0.0 });
            }
        }
        self.opacity = Arc::new(v);
        self.vis_ver += 1;
        // Measuring hover may have snapped to a part that is now hidden.
        self.overlay_ver += 1;
    }

    fn toggle_hidden(&mut self, i: usize) {
        if let Some(h) = self.hidden.get_mut(i) {
            *h = !*h;
            // Showing a part that was faded all the way out brings it back solid.
            if !*h && self.alpha[i] <= 0.005 {
                self.alpha[i] = 1.0;
                self.slider_for = None;
            }
            self.update_opacity();
        }
    }

    /// Show only component `i` (and the board).
    fn isolate(&mut self, i: usize) {
        for (k, h) in self.hidden.iter_mut().enumerate() {
            *h = k != i;
        }
        if self.alpha.get(i).map(|&a| a <= 0.005).unwrap_or(false) {
            self.alpha[i] = 1.0;
            self.slider_for = None;
        }
        self.update_opacity();
    }

    fn set_all_hidden(&mut self, hidden: bool) {
        self.hidden.iter_mut().for_each(|h| *h = hidden);
        self.update_opacity();
    }

    fn all_solid(&mut self) {
        self.alpha.iter_mut().for_each(|a| *a = 1.0);
        self.hidden.iter_mut().for_each(|h| *h = false);
        self.slider_for = None;
        self.update_opacity();
    }

    /// Draw at the quick quality for a moment (while a slider moves), then sharp again.
    fn quick_preview(&mut self, cx: &mut Context<Self>) {
        self.fast_until = Some(Instant::now() + Duration::from_millis(220));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(260)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    fn clear_measures(&mut self) {
        self.measures.clear();
        self.pending = None;
        self.overlay_ver += 1;
    }

    fn overlay_data(&self) -> OverlayData {
        OverlayData {
            measures: self.measures.clone(),
            pending: if self.measure_mode { self.pending } else { None },
            hover: if self.measure_mode { self.hover } else { None },
        }
    }

    fn viewport_height(&self) -> f32 {
        self.view.borrow().bounds.map(|b| f32::from(b.size.height)).unwrap_or(600.0)
    }

    fn on_down(&mut self, ev: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let pan = ev.button != MouseButton::Left || ev.modifiers.shift;
        self.drag = Some(Drag { button: ev.button, last: ev.position, start: ev.position, moved: false, pan });
        if ev.button == MouseButton::Left && ev.click_count == 2 && !self.measure_mode {
            // Double click: centre on a component, or fit the board.
            match self.pick(ev.position) {
                Some(id) if id > 0 => {
                    if let Some(fp) = self.board.as_ref().and_then(|b| b.footprints.get(id as usize - 1)) {
                        let z = if fp.back { 0.0 } else { self.board.as_ref().map(|b| b.thickness as f32).unwrap_or(1.6) };
                        self.cam.target = v3(fp.pos.0 as f32, -fp.pos.1 as f32, z);
                        self.cam.dist = (self.fit_distance() * 0.35).max(8.0);
                        self.selected = Some(id as usize - 1);
                    }
                }
                _ => {
                    self.cam.target = self.scene.center;
                    self.cam.dist = self.fit_distance();
                }
            }
            self.drag = None;
            cx.notify();
        }
    }

    fn on_move(&mut self, ev: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        // The light's dot, dragged beyond its pad.
        if self.light_drag {
            if ev.pressed_button == Some(MouseButton::Left) {
                self.light_from(ev.position, cx);
            } else {
                self.light_drag = false;
            }
            return;
        }
        if self.measure_mode && self.drag.as_ref().map(|d| !d.moved).unwrap_or(true) {
            let hover = self.pick3d(ev.position);
            if hover != self.hover {
                self.hover = hover;
                self.overlay_ver += 1;
                cx.notify();
            }
        }
        let Some(d) = &mut self.drag else { return };
        if ev.pressed_button != Some(d.button) {
            self.end_drag(cx);
            return;
        }
        let dx = f32::from(ev.position.x - d.last.x);
        let dy = f32::from(ev.position.y - d.last.y);
        let total = (f32::from(ev.position.x - d.start.x)).abs() + (f32::from(ev.position.y - d.start.y)).abs();
        if total > 3.0 {
            d.moved = true;
        }
        d.last = ev.position;
        let pan = d.pan;
        if pan {
            let upp = self.cam.units_per_pixel(self.viewport_height());
            let b = self.cam.basis();
            self.cam.target = self.cam.target - b.right * (dx * upp) + b.up * (dy * upp);
        } else {
            self.cam.yaw -= dx * 0.4;
            self.cam.pitch = (self.cam.pitch + dy * 0.4).clamp(-90.0, 90.0);
            self.preset = None;
        }
        cx.notify();
    }

    fn end_drag(&mut self, cx: &mut Context<Self>) {
        self.light_drag = false;
        if let Some(d) = self.drag.take() {
            if !d.moved && self.measure_mode {
                match d.button {
                    MouseButton::Left => self.measure_click(d.start),
                    _ if self.pending.is_some() => {
                        self.pending = None;
                        self.overlay_ver += 1;
                    }
                    _ => {}
                }
            } else if !d.moved && d.button == MouseButton::Left {
                let n_fp = self.board.as_ref().map(|b| b.footprints.len()).unwrap_or(0);
                let id = self.pick(d.start);
                self.selected = match id {
                    Some(id) if id > 0 && (id as usize) <= n_fp => Some(id as usize - 1),
                    _ => None,
                };
                if let Some(i) = self.selected {
                    self.reveal_in_list(i);
                } else {
                    // Copper of the board or of a layer: highlight its net.
                    let net = self.net_under(d.start, id.unwrap_or(0));
                    self.set_net(net);
                }
            }
            cx.notify();
        }
    }

    fn on_scroll(&mut self, ev: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let dy = f32::from(ev.delta.pixel_delta(px(24.0)).y);
        let factor = (-dy * 0.0025).exp();
        let r = self.scene.radius.max(1.0);
        self.cam.dist = (self.cam.dist / factor).clamp(r * 0.03, r * 30.0);
        self.fast_until = Some(Instant::now() + Duration::from_millis(220));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(260)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
        cx.notify();
    }

    fn board_dir(&self) -> Option<PathBuf> {
        self.board.as_ref().and_then(|b| b.path.as_ref()).and_then(|p| p.parent()).map(|p| p.to_path_buf())
    }

    /// Open a board or project, with the Windows dialog filtered to KiCad files.
    fn open_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if cfg!(windows) {
            let owner = window_handle(window);
            let dir = self.board_dir();
            let task = cx.background_executor().spawn(async move { dialogs::open_board(owner, dir.as_deref()) });
            cx.spawn(async move |this, cx| {
                if let Some(p) = task.await {
                    let _ = this.update(cx, |v, cx| {
                        v.load_path(p);
                        cx.notify();
                    });
                }
            })
            .detach();
            return;
        }
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("dlg-open-title").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(p) = paths.into_iter().next() {
                    let _ = this.update(cx, |v, cx| {
                        v.load_path(p);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn bg_dark(&self, cx: &App) -> bool {
        match self.bg3d {
            Bg3D::Auto => cx.theme().is_dark(),
            Bg3D::Light => false,
            Bg3D::Dark => true,
        }
    }

    fn set_theme(&mut self, choice: ThemeChoice, window: &mut Window, cx: &mut Context<Self>) {
        self.theme_choice = choice;
        apply_theme(choice, window, cx);
        cx.notify();
    }

    /// Switch the interface language and remember the choice for the next run.
    fn set_language(&mut self, choice: i18n::LangChoice, cx: &mut Context<Self>) {
        i18n::set_choice(choice);
        i18n::save_choice(choice);
        // The sample board's name is written in the interface language.
        if self.board.as_ref().map(|b| b.path.is_none()).unwrap_or(false) {
            if let Some(b) = self.board.as_mut().and_then(Arc::get_mut) {
                b.name = t!("sample-board-name");
                b.title = b.name.clone();
            }
        }
        cx.notify();
    }

    fn notify_user(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.notice = Some((text.into(), Instant::now()));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(7)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
        cx.notify();
    }

    /// Save a picture of the current 3D view as PNG or JPEG. `factor` enlarges
    /// it beyond the window size.
    fn save_picture(&mut self, factor: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (w, h) = {
            let vs = self.view.borrow();
            match vs.bounds {
                Some(b) => ((f32::from(b.size.width) * vs.scale).round() as usize, (f32::from(b.size.height) * vs.scale).round() as usize),
                None => (1600, 1000),
            }
        };
        let (w, h) = (w.max(16) * factor, h.max(16) * factor);
        let stem = self
            .board
            .as_ref()
            .map(|b| b.name.trim_end_matches(".kicad_pcb").to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| t!("default-stem"));
        let name = t!("file-view-name", stem = stem);
        let owner = window_handle(window);
        let dir = self.board_dir();
        let dark = self.bg_dark(cx);
        let ui_scale = self.view.borrow().scale.max(1.0) * factor as f32;
        let mut opts = screen_options(self.style, dark, if factor > 1 { 2 } else { 3 }, ui_scale);
        opts.highlight = self.selected.map(|i| i as u32 + 1);
        opts.axes = self.axes;
        opts.opacity = Some(self.opacity.clone());
        // With the realistic look on, the saved picture has it too (it needs
        // the graphics card; without one the usual look is saved).
        opts.realistic = (self.gpu || self.hw_rt) && self.realistic;
        opts.light = self.light;
        // Path tracing on: the saved picture is refined to the full sample count.
        opts.path_trace = opts.realistic && self.pathtrace;
        let (scene, details, cam) = (self.scene.clone(), self.detail.clone(), self.cam);
        let marks = OverlayData { measures: self.measures.clone(), ..Default::default() };
        let task = cx.background_executor().spawn(async move {
            let (path, kind) = dialogs::save_image(owner, dir.as_deref(), &name)?;
            let gpu_frame = if opts.path_trace {
                path_traced(&scene, &details, &cam, w, h, &opts, PT_TARGET, Duration::from_secs(120))
            } else if opts.realistic {
                #[cfg(windows)]
                let f = gpu::render(&scene, &details, &cam, w, h, &opts, None).ok();
                #[cfg(not(windows))]
                let f: Option<render::Frame> = None;
                f
            } else {
                None
            };
            let mut frame = gpu_frame.unwrap_or_else(|| render::render(&scene, &details, &cam, w, h, &opts));
            marks.draw(&mut frame.bgra, w, h, &cam, ui_scale);
            Some((path.clone(), write_picture(&path, kind, frame)))
        });
        cx.spawn(async move |this, cx| {
            if let Some((path, result)) = task.await {
                let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let _ = this.update(cx, |v, cx| match result {
                    Ok(()) => v.notify_user(t!("notice-image-saved", file = file, w = w, h = h), cx),
                    Err(e) => v.notify_user(t!("notice-save-failed", error = e), cx),
                });
            }
        })
        .detach();
    }

    /// Make an A4 drawing sheet with a title block and save it as PDF, PNG or JPG.
    fn export_sheet(&mut self, layout: SheetLayout, window: &mut Window, cx: &mut Context<Self>) {
        let stem = self
            .board
            .as_ref()
            .map(|b| b.name.trim_end_matches(".kicad_pcb").to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| t!("default-stem"));
        let name = t!("file-sheet-name", stem = stem);
        let owner = window_handle(window);
        let dir = self.board_dir();
        let job = sheet::SheetJob {
            scene: self.scene.clone(),
            details: self.detail.to_vec(),
            opacity: Some(self.opacity.clone()),
            cam: self.cam,
            layout,
            style: self.style,
            measures: self.measures.clone(),
            highlight: self.selected.map(|i| i as u32 + 1),
            info: sheet_info(self.board.as_deref()),
        };
        let task = cx.background_executor().spawn(async move {
            let (path, kind) = dialogs::save_sheet(owner, dir.as_deref(), &name)?;
            let page = sheet::compose(&job);
            Some((path.clone(), sheet::save(page, &path, kind)))
        });
        self.notify_user(t!("notice-sheet-preparing"), cx);
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |v, cx| match result {
                Some((path, Ok(()))) => {
                    let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    v.notify_user(t!("notice-sheet-saved", file = file), cx)
                }
                Some((_, Err(e))) => v.notify_user(t!("notice-save-failed", error = e), cx),
                None => {
                    v.notice = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn reload(&mut self) {
        match self.board.as_ref().and_then(|b| b.path.clone()) {
            Some(p) => self.load_path(p),
            None => self.load_sample(),
        }
    }
}

/// Points a measurement can snap to: pad and via centres on each copper
/// face, and the corners of the board outline (scene coordinates: y up).
/// Each point comes with its owner: 0 for the board, n for footprint n-1.
fn snap_points(board: &Board) -> Vec<(V3, u32)> {
    let t = board.thickness as f32;
    let at = |p: pcb::P, z: f32| v3(p.0 as f32, -p.1 as f32, z);
    let mut pts = Vec::new();
    for (i, fp) in board.footprints.iter().enumerate() {
        let obj = i as u32 + 1;
        for pad in &fp.pads {
            let all = pad.on("*.Cu") || pad.drill.is_some();
            if all || pad.on("F.Cu") {
                pts.push((at(pad.pos, t), obj));
            }
            if all || pad.on("B.Cu") {
                pts.push((at(pad.pos, 0.0), obj));
            }
        }
    }
    for via in &board.vias {
        pts.push((at(via.pos, t), 0));
        pts.push((at(via.pos, 0.0), 0));
    }
    for ring in &board.outline {
        for &p in ring {
            pts.push((at(p, t), 0));
            pts.push((at(p, 0.0), 0));
        }
    }
    pts
}

/// Facts about the board for the title block of a drawing sheet.
fn sheet_info(board: Option<&Board>) -> sheet::SheetInfo {
    let Some(b) = board else {
        return sheet::SheetInfo { date: sheet::today(), thickness: 1.6, ..Default::default() };
    };
    let name = b.name.clone();
    sheet::SheetInfo {
        title: if b.title.is_empty() { name.trim_end_matches(".kicad_pcb").to_string() } else { b.title.clone() },
        file: name,
        rev: b.rev.clone(),
        date: if b.date.is_empty() { sheet::today() } else { b.date.clone() },
        company: b.company.clone(),
        comment: b.comments.iter().find(|c| !c.is_empty()).cloned().unwrap_or_default(),
        board_size: (b.bbox.w() as f32, b.bbox.h() as f32),
        board_min: (b.bbox.min.0 as f32, -b.bbox.max.1 as f32),
        board_max: (b.bbox.max.0 as f32, -b.bbox.min.1 as f32),
        thickness: b.thickness as f32,
    }
}

fn bg_colors(dark: bool) -> ([f32; 3], [f32; 3]) {
    if dark {
        ([0.25, 0.28, 0.34], [0.10, 0.11, 0.14])
    } else {
        ([0.93, 0.94, 0.97], [0.66, 0.70, 0.78])
    }
}

/// Write a rendered frame (BGRA) as PNG or JPEG.
fn write_picture(path: &std::path::Path, kind: dialogs::ImageKind, frame: render::Frame) -> Result<(), String> {
    let mut rgba = frame.bgra;
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let img = image::RgbaImage::from_raw(frame.w as u32, frame.h as u32, rgba).ok_or_else(|| t!("error-bad-image"))?;
    match kind {
        dialogs::ImageKind::Png => img.save_with_format(path, image::ImageFormat::Png).map_err(|e| e.to_string()),
        dialogs::ImageKind::Jpeg => {
            let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
            let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), 92);
            enc.encode_image(&rgb).map_err(|e| e.to_string())
        }
        dialogs::ImageKind::Pdf => Err(t!("error-pdf-use-sheet")),
    }
}

/// A path-traced picture, refined until `target` samples are averaged or
/// `limit` has passed; None when path tracing is not available. On Windows
/// the Direct3D 11 renderer path-traces (with the ray-tracing hardware when
/// there is one); elsewhere the ray-tracing hardware colours a picture from
/// the processor renderer.
#[allow(clippy::too_many_arguments)]
fn path_traced(scene: &Arc<render::Scene>, details: &[Option<Arc<texture::Detail>>], cam: &render::Camera, w: usize, h: usize, opts: &render::RenderOptions, target: u32, limit: Duration) -> Option<render::Frame> {
    let start = Instant::now();
    #[cfg(windows)]
    {
        let mut frame = gpu::render(scene, details, cam, w, h, opts, None).ok();
        while start.elapsed() < limit {
            let n = frame.as_ref().map(|f| f.stats.pt_samples).unwrap_or(0);
            if n == 0 || n >= target {
                break;
            }
            frame = gpu::render(scene, details, cam, w, h, opts, frame.take()).ok();
        }
        frame
    }
    #[cfg(not(windows))]
    {
        let mut o = opts.clone();
        o.supersample = 1;
        let mut frame = render::render(scene, details, cam, w, h, &o);
        let mut pix = Vec::new();
        let mut n = 0;
        while n < target && start.elapsed() < limit {
            match hwrt::trace(scene, cam, w, h, opts, pix) {
                Ok((p, k)) => (pix, n) = (p, k),
                Err(e) => {
                    eprintln!("hardware ray tracing: {e}");
                    return None;
                }
            }
        }
        frame.bgra = pix;
        frame.stats.pt_samples = n;
        frame.stats.hw_rt = true;
        frame.stats.gpu = true;
        if opts.axes {
            render::draw_axes(&mut frame.bgra, w, h, &cam.basis());
        }
        Some(frame)
    }
}

/// Without the Direct3D renderer (macOS, Linux): more path-traced samples
/// from the ray-tracing hardware, in place of the processor renderer's
/// colours (its object ids and depths stay, for picking and measuring).
#[cfg(not(windows))]
fn hw_colour(frame: &mut render::Frame, scene: &Arc<render::Scene>, cam: &render::Camera, opts: &render::RenderOptions) {
    match hwrt::trace(scene, cam, frame.w, frame.h, opts, Vec::new()) {
        Ok((pix, n)) => {
            frame.bgra = pix;
            frame.stats.pt_samples = n;
            frame.stats.hw_rt = true;
            frame.stats.gpu = true;
            if opts.axes {
                render::draw_axes(&mut frame.bgra, frame.w, frame.h, &cam.basis());
            }
        }
        Err(e) => eprintln!("hardware ray tracing: {e}"),
    }
}

/// The native window handle, for making file dialogs belong to the window.
fn window_handle(window: &Window) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        #[cfg(windows)]
        Ok(RawWindowHandle::Win32(w)) => w.hwnd.get(),
        _ => 0,
    }
}

#[cfg(windows)]
fn send_to_back(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, HWND_BOTTOM, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};
    if let Ok(h) = HasWindowHandle::window_handle(window) {
        if let RawWindowHandle::Win32(w) = h.as_raw() {
            unsafe {
                SetWindowPos(w.hwnd.get() as _, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }
}

#[cfg(not(windows))]
fn send_to_back(_: &Window) {}

fn info_row(label: impl Into<SharedString>, value: impl Into<SharedString>, cx: &App) -> Div {
    h_flex()
        .justify_between()
        .gap_2()
        .text_sm()
        .child(div().flex_none().text_color(cx.theme().muted_foreground).child(label.into()))
        // Long values (footprint and model names) end in "…" instead of leaving the panel.
        .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(value.into()))
}

fn mask_swatch(c: MaskColor) -> Hsla {
    let (a, _) = c.rgb();
    rgb(((a[0] as u32) << 16) | ((a[1] as u32) << 8) | a[2] as u32).into()
}

impl Viewer {
    /// The classic Windows-style menu row: File, Vista, Aspetto, Aiuto.
    fn render_menubar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let view = cx.entity().downgrade();
        // Wrap a viewer action as a menu click handler.
        fn act(view: &WeakEntity<Viewer>, f: impl Fn(&mut Viewer, &mut Window, &mut Context<Viewer>) + 'static) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
            let view = view.clone();
            move |_, window, cx| {
                let _ = view.update(cx, |v, cx| {
                    f(v, window, cx);
                    cx.notify();
                });
            }
        }
        let has_board = self.board.is_some();
        let (preset, persp, axes, tc, bg) = (self.preset, self.cam.perspective, self.axes, self.theme_choice, self.bg3d);
        let (style, measuring, snap, n_measures) = (self.style, self.measure_mode, self.snap, self.measures.len());
        let mcp_on = self.mcp_live.is_some();

        let file = {
            let view = view.clone();
            Button::new("menu-file").label(t!("menu-file")).small().ghost().dropdown_menu(move |menu, _, _| {
                menu.min_w(px(280.0))
                    .item(PopupMenuItem::new(t!("file-open")).icon(IconName::FolderOpen).on_click(act(&view, |v, w, cx| v.open_dialog(w, cx))))
                    .item(PopupMenuItem::new(t!("file-reload")).icon(IconName::RefreshCw).on_click(act(&view, |v, _, _| v.reload())))
                    .item(PopupMenuItem::new(t!("file-sample")).icon(IconName::File).on_click(act(&view, |v, _, _| {
                        v.error = None;
                        v.load_sample();
                    })))
                    .separator()
                    .item(PopupMenuItem::new(t!("file-save-image")).icon(IconName::Frame).disabled(!has_board).on_click(act(&view, |v, w, cx| v.save_picture(1, w, cx))))
                    .item(PopupMenuItem::new(t!("file-save-image-2x")).disabled(!has_board).on_click(act(&view, |v, w, cx| v.save_picture(2, w, cx))))
                    .separator()
                    .label(t!("file-sheet-header"))
                    .item(PopupMenuItem::new(t!("file-sheet-current")).icon(Lucide::Printer).disabled(!has_board).on_click(act(&view, |v, w, cx| v.export_sheet(SheetLayout::CurrentView, w, cx))))
                    .item(PopupMenuItem::new(t!("file-sheet-four")).icon(Lucide::LayoutGrid).disabled(!has_board).on_click(act(&view, |v, w, cx| v.export_sheet(SheetLayout::FourViews, w, cx))))
                    .separator()
                    .item(PopupMenuItem::new(t!("file-quit")).icon(IconName::WindowClose).on_click(|_, _, cx| cx.quit()))
            })
        };
        // Long lists (preset views, styles, themes, languages) are submenus, so
        // no menu is ever taller than the window and none has to scroll.
        let vista = {
            let view = view.clone();
            Button::new("menu-view").label(t!("menu-view")).small().ghost().dropdown_menu(move |menu, window, cx| {
                let (v1, v2, v3) = (view.clone(), view.clone(), view.clone());
                let preset_label = preset.map(|p| p.label()).unwrap_or_default();
                menu.min_w(px(240.0))
                    .submenu_with_icon(Some(Icon::new(Lucide::Cuboid)), t!("view-presets", current = preset_label), window, cx, move |m, _, _| {
                        let mut m = m.min_w(px(180.0));
                        for p in Preset::ALL {
                            m = m.item(PopupMenuItem::new(p.label()).checked(preset == Some(p)).on_click(act(&v1, move |v, _, _| v.apply_preset(p))));
                        }
                        m
                    })
                    .item(PopupMenuItem::new(t!("view-fit")).icon(IconName::Maximize).on_click(act(&view, |v, _, _| {
                        v.cam.target = v.scene.center;
                        v.cam.dist = v.fit_distance();
                    })))
                    .separator()
                    .item(PopupMenuItem::new(t!("view-perspective")).checked(persp).on_click(act(&view, |v, _, _| v.cam.perspective = !v.cam.perspective)))
                    .item(PopupMenuItem::new(t!("view-axes")).checked(axes).on_click(act(&view, |v, _, _| v.axes = !v.axes)))
                    .submenu(t!("view-style-sub", current = style.label()), window, cx, move |m, _, _| {
                        let mut m = m.min_w(px(200.0));
                        for st in RenderStyle::ALL {
                            m = m.item(PopupMenuItem::new(st.label()).checked(style == st).on_click(act(&v2, move |v, _, _| v.style = st)));
                        }
                        m
                    })
                    .separator()
                    .submenu_with_icon(Some(Icon::new(Lucide::Ruler)), t!("view-measures-header"), window, cx, move |m, _, _| {
                        m.min_w(px(240.0))
                            .item(PopupMenuItem::new(t!("measure-mode")).icon(Lucide::Ruler).checked(measuring).on_click(act(&v3, move |v, _, _| v.set_measure_mode(!measuring))))
                            .item(PopupMenuItem::new(t!("measure-snap-menu")).icon(Lucide::Magnet).checked(snap).on_click(act(&v3, |v, _, _| v.snap = !v.snap)))
                            .item(PopupMenuItem::new(t!("measure-clear-all-menu")).icon(Lucide::Trash).disabled(n_measures == 0).on_click(act(&v3, |v, _, _| v.clear_measures())))
                    })
                    .separator()
                    .item(PopupMenuItem::new(t!("view-mcp")).icon(Lucide::Bot).checked(mcp_on).on_click(act(&view, |v, _, cx| v.toggle_mcp(cx))))
            })
        };
        let aspetto = {
            let view = view.clone();
            Button::new("menu-look").label(t!("menu-look")).small().ghost().dropdown_menu(move |menu, window, cx| {
                let (v1, v2, v3) = (view.clone(), view.clone(), view.clone());
                let themes = [(t!("theme-system"), ThemeChoice::System, IconName::Settings), (t!("theme-light"), ThemeChoice::Light, IconName::Sun), (t!("theme-dark"), ThemeChoice::Dark, IconName::Moon)];
                let theme_now = themes.iter().find(|t| t.1 == tc).map(|t| t.0.clone()).unwrap_or_default();
                let bgs = [(t!("bg-auto"), Bg3D::Auto), (t!("theme-light"), Bg3D::Light), (t!("theme-dark"), Bg3D::Dark)];
                let bg_now = bgs.iter().find(|b| b.1 == bg).map(|b| b.0.clone()).unwrap_or_default();
                // Interface language: follow the system, or pick one by hand (remembered).
                let chosen = i18n::choice();
                let system_name = i18n::LANGUAGES[i18n::system_language()].1;
                let lang_now = match chosen {
                    i18n::LangChoice::System => t!("language-system", name = system_name),
                    i18n::LangChoice::Fixed(i) => i18n::LANGUAGES[i].1.to_string(),
                };
                menu.min_w(px(260.0))
                    .submenu_with_icon(Some(Icon::new(IconName::Palette)), t!("look-theme-sub", current = theme_now), window, cx, move |m, _, _| {
                        let mut m = m.min_w(px(200.0));
                        for (label, c, icon) in themes.clone() {
                            m = m.item(PopupMenuItem::new(label).icon(icon).checked(tc == c).on_click(act(&v1, move |v, w, cx| v.set_theme(c, w, cx))));
                        }
                        m
                    })
                    .submenu(t!("look-bg-sub", current = bg_now), window, cx, move |m, _, _| {
                        let mut m = m.min_w(px(200.0));
                        for (label, b) in bgs.clone() {
                            m = m.item(PopupMenuItem::new(label).checked(bg == b).on_click(act(&v2, move |v, _, _| v.bg3d = b)));
                        }
                        m
                    })
                    .submenu_with_icon(Some(Icon::new(Lucide::Languages)), t!("look-language-sub", current = lang_now), window, cx, move |m, _, _| {
                        let mut m = m.min_w(px(220.0)).item(
                            PopupMenuItem::new(t!("language-system", name = system_name))
                                .checked(chosen == i18n::LangChoice::System)
                                .on_click(act(&v3, |v, _, cx| v.set_language(i18n::LangChoice::System, cx))),
                        );
                        m = m.separator();
                        for (i, (_, name)) in i18n::LANGUAGES.iter().enumerate() {
                            let c = i18n::LangChoice::Fixed(i);
                            m = m.item(PopupMenuItem::new(*name).checked(chosen == c).on_click(act(&v3, move |v, _, cx| v.set_language(c, cx))));
                        }
                        m
                    })
            })
        };
        let aiuto = Button::new("menu-help").label(t!("menu-help")).small().ghost().dropdown_menu(move |menu, _, _| {
            menu.min_w(px(300.0))
                .label(t!("help-mouse"))
                .item(PopupMenuItem::new(t!("help-left")).disabled(true))
                .item(PopupMenuItem::new(t!("help-right")).disabled(true))
                .item(PopupMenuItem::new(t!("help-wheel")).disabled(true))
                .item(PopupMenuItem::new(t!("help-double")).disabled(true))
                .label(t!("measure-mode"))
                .item(PopupMenuItem::new(t!("help-measure-click")).disabled(true))
                .item(PopupMenuItem::new(t!("help-measure-cancel")).disabled(true))
                .separator()
                .item(PopupMenuItem::new(t!("help-example-credit")).disabled(true))
                .item(PopupMenuItem::new(t!("help-example-licence")).disabled(true))
                .separator()
                .label(format!("{APP_NAME} {}", env!("CARGO_PKG_VERSION")))
        });

        let name = self.board.as_ref().map(|b| b.name.clone()).unwrap_or_default();
        // The window has no system title bar: this row is the title bar, can be
        // dragged to move the window, and ends with minimise, maximise and close.
        let row = h_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .pr_2()
            .gap_0p5()
            .items_center()
            .child(
                h_flex()
                    .gap_1p5()
                    .px_2()
                    .mr_2()
                    .items_center()
                    .child(img(app_icon()).size(px(18.0)).flex_none())
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(APP_NAME)),
            )
            .child(file)
            .child(vista)
            .child(aspetto)
            .child(aiuto)
            .child(div().flex_1())
            .child(div().text_xs().text_color(theme.muted_foreground).overflow_hidden().whitespace_nowrap().text_ellipsis().child(name));
        TitleBar::new().child(row)
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let mut views = h_flex().gap_0p5().p_0p5().rounded_md().bg(theme.secondary);
        for p in Preset::ALL {
            let active = self.preset == Some(p);
            views = views.child(
                Button::new(SharedString::from(format!("view-{p:?}")))
                    .label(p.label())
                    .small()
                    .when(active, |b| b.primary())
                    .when(!active, |b| b.ghost())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.apply_preset(p);
                        cx.notify();
                    })),
            );
        }
        let border = theme.border;
        let sep = move || div().w(px(1.0)).h(px(22.0)).mx_1().bg(border);
        h_flex()
            .h(px(44.0))
            .px_3()
            .gap_1()
            .items_center()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(
                Button::new("open")
                    .icon(IconName::FolderOpen)
                    .label(t!("tb-open"))
                    .small()
                    .primary()
                    .tooltip(t!("tb-open-tip"))
                    .on_click(cx.listener(|this, _, window, cx| this.open_dialog(window, cx))),
            )
            .child(
                Button::new("reload")
                    .icon(IconName::RefreshCw)
                    .small()
                    .ghost()
                    .tooltip(t!("tb-reload-tip"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.reload();
                        cx.notify();
                    })),
            )
            .child(
                Button::new("snap")
                    .icon(IconName::Frame)
                    .label(t!("tb-save"))
                    .small()
                    .ghost()
                    .tooltip(t!("tb-save-tip"))
                    .on_click(cx.listener(|this, _, window, cx| this.save_picture(1, window, cx))),
            )
            .child(sep())
            .child(views)
            .child(sep())
            .child(
                Button::new("fit")
                    .icon(IconName::Maximize)
                    .label(t!("tb-fit"))
                    .small()
                    .ghost()
                    .tooltip(t!("tb-fit-tip"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.cam.target = this.scene.center;
                        this.cam.dist = this.fit_distance();
                        cx.notify();
                    })),
            )
            .child(sep())
            .child({
                let view = cx.entity().downgrade();
                let current = self.style;
                Button::new("style")
                    .icon(Lucide::Cuboid)
                    .label(current.label())
                    .small()
                    .ghost()
                    .tooltip(t!("tb-style-tip"))
                    .dropdown_menu(move |menu, _, _| {
                        let mut m = menu.min_w(px(200.0));
                        for s in RenderStyle::ALL {
                            let view = view.clone();
                            m = m.item(PopupMenuItem::new(s.label()).checked(current == s).on_click(move |_, _, cx| {
                                let _ = view.update(cx, |v, cx| {
                                    v.style = s;
                                    cx.notify();
                                });
                            }));
                        }
                        m
                    })
            })
            .child(
                Button::new("measure")
                    .icon(Lucide::Ruler)
                    .label(t!("tb-measure"))
                    .small()
                    .when(self.measure_mode, |b| b.primary())
                    .when(!self.measure_mode, |b| b.ghost())
                    .tooltip(t!("tb-measure-tip"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_measure_mode(!this.measure_mode);
                        cx.notify();
                    })),
            )
            .child({
                let view = cx.entity().downgrade();
                Button::new("sheet")
                    .icon(Lucide::Printer)
                    .label(t!("tb-sheet"))
                    .small()
                    .ghost()
                    .tooltip(t!("tb-sheet-tip"))
                    .dropdown_menu(move |menu, _, _| {
                        let (v1, v2) = (view.clone(), view.clone());
                        menu.min_w(px(240.0))
                            .item(PopupMenuItem::new(t!("tb-sheet-current")).on_click(move |_, w, cx| {
                                let _ = v1.update(cx, |v, cx| v.export_sheet(SheetLayout::CurrentView, w, cx));
                            }))
                            .item(PopupMenuItem::new(t!("tb-sheet-four")).on_click(move |_, w, cx| {
                                let _ = v2.update(cx, |v, cx| v.export_sheet(SheetLayout::FourViews, w, cx));
                            }))
                    })
            })
            .child(div().flex_1())
            .when_some(self.error.clone(), |el, e| el.child(Tag::danger().child(e)))
    }

    /// The rows `range` of the component list (in list order). Called by the
    /// list for the rows in view only.
    fn component_rows(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(b) = self.board.clone() else { return Vec::new() };
        let theme = cx.theme().clone();
        let eye_tip: SharedString = t!("comp-eye-tip").into();
        let bottom: SharedString = t!("tag-bottom").into();
        let dnp: SharedString = t!("tag-dnp").into();
        let order = self.comp_order.clone();
        let ref_w = self.ref_w;
        order[range.start.min(order.len())..range.end.min(order.len())]
            .iter()
            .map(|&i| {
                let fp = &b.footprints[i];
                let sel = self.selected == Some(i);
                let hidden = self.hidden.get(i).copied().unwrap_or(false);
                let alpha = self.alpha.get(i).copied().unwrap_or(1.0);
                let eye_tip = eye_tip.clone();
                h_flex()
                    .id(("fp", i))
                    .w_full()
                    .h(px(COMP_ROW_H))
                    .px_2()
                    .gap_2()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .when(sel, |d| d.bg(theme.list_active))
                    .hover(|d| d.bg(theme.list_hover))
                    .when(hidden, |d| d.opacity(0.45))
                    .child(
                        div()
                            .w(px(ref_w))
                            .flex_none()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(fp.reference.clone()),
                    )
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_color(theme.muted_foreground).child(fp.value.clone()))
                    .when(fp.dnp, |d| d.child(Tag::secondary().xsmall().child(dnp.clone())))
                    .when(fp.back, |d| d.child(Tag::secondary().xsmall().child(bottom.clone())))
                    .when(!hidden && alpha < 0.995, |d| d.child(div().text_xs().text_color(theme.muted_foreground).child(format!("{:.0}%", alpha * 100.0))))
                    .child(
                        Button::new(("eye", i))
                            .icon(if hidden { Lucide::EyeOff } else { Lucide::Eye })
                            .xsmall()
                            .ghost()
                            .tooltip(eye_tip)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_hidden(i);
                                cx.notify();
                            })),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = if this.selected == Some(i) { None } else { Some(i) };
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// Bring a component's row into view in the list (after picking it in 3D).
    fn reveal_in_list(&self, i: usize) {
        if let Some(row) = self.comp_order.iter().position(|&k| k == i) {
            self.comp_scroll.scroll_to_item(row, ScrollStrategy::Center);
        }
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let look = self.look;
        let so = self.sopts;

        let toggles = v_flex()
            .gap_2()
            .child(Switch::new("sw-comp").label(t!("sw-components")).checked(so.components).small().on_click(cx.listener(|this, v: &bool, _, cx| {
                this.sopts.components = *v;
                this.rebuild_scene();
                cx.notify();
            })))
            .child(Switch::new("sw-smd").label(t!("sw-smd")).checked(so.smd).small().on_click(cx.listener(|this, v: &bool, _, cx| {
                this.sopts.smd = *v;
                this.rebuild_scene();
                cx.notify();
            })))
            .child(Switch::new("sw-tht").label(t!("sw-tht")).checked(so.tht).small().on_click(cx.listener(|this, v: &bool, _, cx| {
                this.sopts.tht = *v;
                this.rebuild_scene();
                cx.notify();
            })))
            .child(Switch::new("sw-models").label(t!("sw-models")).checked(so.models).small().on_click(cx.listener(|this, v: &bool, _, cx| {
                this.sopts.models = *v;
                this.rebuild_scene();
                cx.notify();
            })))
            .child(Switch::new("sw-dnp").label(t!("sw-dnp")).checked(so.dnp).small().tooltip(t!("sw-dnp-tip")).on_click(cx.listener(|this, v: &bool, _, cx| {
                this.sopts.dnp = *v;
                this.rebuild_scene();
                cx.notify();
            })))
            .child(Switch::new("sw-solder").label(t!("sw-solder")).checked(so.solder).small().tooltip(t!("sw-solder-tip")).on_click(cx.listener(|this, v: &bool, _, cx| {
                this.sopts.solder = *v;
                this.rebuild_scene();
                cx.notify();
            })))
            .child(Switch::new("sw-silk").label(t!("sw-silk")).checked(look.silk).small().on_click(cx.listener(|this, v: &bool, _, cx| {
                this.look.silk = *v;
                this.rebuild_textures();
                cx.notify();
            })))
            .child(Switch::new("sw-mask").label(t!("sw-mask")).checked(look.mask).small().on_click(cx.listener(|this, v: &bool, _, cx| {
                this.look.mask = *v;
                this.rebuild_textures();
                cx.notify();
            })))
            .child(Switch::new("sw-cu").label(t!("sw-copper")).checked(look.copper).small().on_click(cx.listener(|this, v: &bool, _, cx| {
                this.look.copper = *v;
                this.rebuild_textures();
                cx.notify();
            })))
            .child(Switch::new("sw-persp").label(t!("view-perspective")).checked(self.cam.perspective).small().on_click(cx.listener(|this, v: &bool, _, cx| {
                this.cam.perspective = *v;
                cx.notify();
            })))
            .child(Switch::new("sw-axes").label(t!("sw-axes")).checked(self.axes).small().on_click(cx.listener(|this, v: &bool, _, cx| {
                this.axes = *v;
                cx.notify();
            })))
            .when(cfg!(windows), |el| {
                el.child(
                    Switch::new("sw-gpu")
                        .label(t!("sw-gpu"))
                        .checked(self.gpu)
                        .small()
                        .tooltip(t!("sw-gpu-tip"))
                        .on_click(cx.listener(|this, v: &bool, _, cx| {
                            this.gpu = *v;
                            cx.notify();
                        })),
                )
                .child(
                    Switch::new("sw-real")
                        .label(t!("sw-real"))
                        .checked(self.realistic && self.gpu)
                        .disabled(!self.gpu)
                        .small()
                        .tooltip(t!("sw-real-tip"))
                        .on_click(cx.listener(|this, v: &bool, _, cx| {
                            this.realistic = *v;
                            cx.notify();
                        })),
                )
                .child(
                    Switch::new("sw-pt")
                        .label(t!("sw-pt"))
                        .checked(self.pathtrace && self.realistic && self.gpu)
                        .disabled(!(self.gpu && self.realistic))
                        .small()
                        .tooltip(t!("sw-pt-tip"))
                        .on_click(cx.listener(|this, v: &bool, _, cx| {
                            this.pathtrace = *v;
                            cx.notify();
                        })),
                )
            })
            // Without the Direct3D renderer (macOS, Linux): path tracing on the
            // ray-tracing hardware, when the graphics card has it.
            .when(!cfg!(windows) && self.hw_rt, |el| {
                el.child(
                    Switch::new("sw-pt")
                        .label(t!("sw-pt"))
                        .checked(self.pathtrace && self.realistic)
                        .small()
                        .tooltip(t!("sw-pt-tip"))
                        .on_click(cx.listener(|this, v: &bool, _, cx| {
                            this.pathtrace = *v;
                            this.realistic = *v;
                            cx.notify();
                        })),
                )
            });

        let mut swatches = h_flex().gap_1p5().flex_wrap();
        for c in MaskColor::ALL {
            let active = look.mask_color == c;
            swatches = swatches.child(
                div()
                    .id(SharedString::from(format!("mask-{c:?}")))
                    .size(px(28.0))
                    .rounded_full()
                    .bg(mask_swatch(c))
                    .border_2()
                    .border_color(if active { theme.primary } else { theme.border })
                    .when(active, |d| d.shadow_md())
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.look.mask_color = c;
                        this.rebuild_textures();
                        cx.notify();
                    })),
            );
        }
        let colors = v_flex().gap_2().child(swatches).child(div().text_xs().text_color(theme.muted_foreground).child(look.mask_color.label()));

        let mut info = v_flex().gap_1p5();
        if let Some(b) = &self.board {
            let holes: usize = b.footprints.iter().map(|f| f.pads.iter().filter(|p| p.drill.is_some()).count()).sum::<usize>() + b.vias.len();
            let (loaded, with_models) = self
                .info
                .as_ref()
                .map(|i| (i.models_loaded, i.status.iter().filter(|s| matches!(s, ModelStatus::Loaded(_) | ModelStatus::Missing)).count()))
                .unwrap_or((0, 0));
            info = info
                .child(info_row(t!("info-title"), if b.title.is_empty() { b.name.clone() } else { b.title.clone() }, cx))
                .child(info_row(t!("info-size"), format!("{:.1} × {:.1} mm", b.bbox.w(), b.bbox.h()), cx))
                .child(info_row(t!("info-thickness"), format!("{:.2} mm", b.thickness), cx))
                .child(info_row(t!("info-layers"), b.copper_layers.max(1).to_string(), cx))
                .child(info_row(t!("info-components"), self.comp_order.len().to_string(), cx))
                .child(info_row(t!("info-tracks"), b.track_count.to_string(), cx))
                .child(info_row(t!("info-vias"), format!("{} / {}", b.vias.len(), holes), cx))
                .child(info_row(t!("info-models"), t!("info-models-value", loaded = loaded, total = with_models), cx));
            if b.outline_estimated {
                info = info.child(div().text_xs().text_color(theme.warning).child(t!("info-outline-estimated")));
            }
        }

        let count = self.comp_order.len();
        // Only the rows in view are built (see `component_rows`).
        let list = uniform_list("components", self.comp_order.len(), cx.processor(|this: &mut Viewer, range: std::ops::Range<usize>, _window, cx| this.component_rows(range, cx)))
            .track_scroll(&self.comp_scroll)
            .size_full()
            .pr_3();
        let list = div()
            .relative()
            .size_full()
            .child(list)
            .child(div().absolute().top_0().right_0().bottom_0().w(Scrollbar::width()).child(Scrollbar::vertical(&self.comp_scroll)));
        // The component list scrolls on its own, with a scrollbar that can be dragged.
        // It is as tall as the room left at the bottom of the sidebar: a probe
        // measures where the list starts and resizes it on the next frame.
        let list_h = self.list_h.clone();
        let sidebar_bottom = self.sidebar_bottom.clone();
        let weak = cx.entity().downgrade();
        let probe = canvas(
            |bounds, _, _| bounds,
            move |_, bounds: Bounds<Pixels>, window, _| {
                let bottom = sidebar_bottom.get();
                if bottom <= 0.0 {
                    return;
                }
                // Room under the list for the panel padding and the item border.
                let target = (bottom - f32::from(bounds.origin.y) - 14.0).max(LIST_MIN_H).floor();
                if (target - list_h.get()).abs() > 1.0 {
                    list_h.set(target);
                    let weak = weak.clone();
                    window.on_next_frame(move |_, cx| {
                        let _ = weak.update(cx, |_, cx| cx.notify());
                    });
                }
            },
        )
        .absolute()
        .size_full();
        let list = div().relative().w_full().h(px(self.list_h.get())).child(probe).child(
            div()
                .id("component-list")
                .size_full()
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .p_1()
                .child(list),
        );
        // Show, hide or make solid every component at once, above the list.
        let n_hidden = self.hidden.iter().filter(|h| **h).count();
        let n_faded = self.alpha.iter().zip(&self.hidden).filter(|(a, h)| !**h && **a < 0.995).count();
        let components = v_flex()
            .gap_1p5()
            .child(
                h_flex()
                    .gap_1()
                    .flex_wrap()
                    .child(Button::new("show-all").icon(Lucide::Eye).label(t!("comp-show-all")).xsmall().outline().disabled(n_hidden == 0).on_click(cx.listener(|this, _, _, cx| {
                        this.set_all_hidden(false);
                        cx.notify();
                    })))
                    .child(Button::new("hide-all").icon(Lucide::EyeOff).label(t!("comp-hide-all")).xsmall().outline().disabled(n_hidden == self.hidden.len()).on_click(cx.listener(|this, _, _, cx| {
                        this.set_all_hidden(true);
                        cx.notify();
                    })))
                    .child(Button::new("all-solid").label(t!("comp-all-solid")).xsmall().outline().disabled(n_faded == 0 && n_hidden == 0).on_click(cx.listener(|this, _, _, cx| {
                        this.all_solid();
                        cx.notify();
                    }))),
            )
            .when(n_hidden + n_faded > 0, |el| {
                el.child(div().text_xs().text_color(theme.muted_foreground).child(t!("comp-status", hidden = n_hidden, faded = n_faded)))
            })
            .child(list);

        // Measurements: mode switches, the list with steps along each axis, delete buttons.
        let mut mlist = v_flex().gap_1();
        for (i, m) in self.measures.iter().enumerate() {
            let (dx, dy, dz) = m.deltas();
            mlist = mlist.child(
                h_flex()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(theme.background)
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        v_flex()
                            .flex_1()
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(format!("{}.  {}", i + 1, m.label())))
                            .child(div().text_xs().text_color(theme.muted_foreground).child(format!("ΔX {dx:.2}  ΔY {dy:.2}  ΔZ {dz:.2}"))),
                    )
                    .child(Button::new(("del-measure", i)).icon(Lucide::Trash).xsmall().ghost().tooltip(t!("measure-delete-tip")).on_click(cx.listener(move |this, _, _, cx| {
                        if i < this.measures.len() {
                            this.measures.remove(i);
                            this.overlay_ver += 1;
                        }
                        cx.notify();
                    }))),
            );
        }
        let hint_text = if !self.measure_mode {
            t!("measure-hint-off")
        } else if self.pending.is_some() {
            t!("measure-hint-second")
        } else {
            t!("measure-hint-first")
        };
        let measures = v_flex()
            .gap_2()
            .child(Switch::new("sw-measure").label(t!("measure-mode")).checked(self.measure_mode).small().on_click(cx.listener(|this, v: &bool, _, cx| {
                this.set_measure_mode(*v);
                cx.notify();
            })))
            .child(Switch::new("sw-snap").label(t!("measure-snap")).checked(self.snap).small().on_click(cx.listener(|this, v: &bool, _, cx| {
                this.snap = *v;
                cx.notify();
            })))
            .child(div().text_xs().text_color(theme.muted_foreground).child(hint_text))
            .child(mlist)
            .when(!self.measures.is_empty(), |el| {
                el.child(Button::new("clear-measures").icon(Lucide::Trash).label(t!("measure-clear-all")).small().outline().on_click(cx.listener(|this, _, _, cx| {
                    this.clear_measures();
                    cx.notify();
                })))
            });
        let n_measures = self.measures.len();
        let layers_panel = self.render_layers_panel(cx);
        let nets_panel = self.render_nets_panel(cx);
        let n_nets = self.net_order.len();

        let view = cx.entity().downgrade();
        let open = self.open_sections;
        let title = |icon: Icon, text: String| h_flex().gap_2().items_center().child(icon.small()).child(div().font_weight(FontWeight::SEMIBOLD).child(text));
        let accordion = Accordion::new("sidebar-sections")
            .multiple(true)
            .bordered(false)
            .w_full()
            .h_auto()
            .item(|it| it.open(open[0]).accessibility_label(t!("sec-view")).title(title(Icon::new(IconName::Eye), t!("sec-view"))).child(toggles))
            .item(|it| it.open(open[1]).accessibility_label(t!("sec-mask")).title(title(Icon::new(IconName::Palette), t!("sec-mask"))).child(colors))
            .item(|it| it.open(open[2]).accessibility_label(t!("sec-board")).title(title(Icon::new(IconName::Info), t!("sec-board"))).child(info))
            .item(|it| it.open(open[5]).accessibility_label(t!("sec-layers")).title(title(Icon::from(Lucide::Layers), t!("sec-layers"))).child(layers_panel))
            .item(|it| it.open(open[6]).accessibility_label(t!("sec-nets-plain")).title(title(Icon::from(Lucide::Waypoints), t!("sec-nets", n = n_nets))).child(nets_panel))
            .item(|it| it.open(open[3]).accessibility_label(t!("view-measures-header")).title(title(Icon::from(Lucide::Ruler), t!("sec-measures", n = n_measures))).child(measures))
            .item(|it| it.open(open[4]).accessibility_label(t!("info-components")).title(title(Icon::new(IconName::Cpu), t!("sec-components", n = count))).child(components))
            .on_toggle_click(move |indices, _, cx| {
                let _ = view.update(cx, |v, cx| {
                    // Sections by position in the sidebar -> by meaning (see `open_sections`).
                    let pos = [0usize, 1, 2, 5, 6, 3, 4];
                    v.open_sections = [0, 1, 2, 3, 4, 5, 6].map(|k| indices.contains(&pos[k]));
                    cx.notify();
                });
            });

        v_flex()
            .w(px(300.0))
            .h_full()
            .flex_none()
            .border_r_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child({
                        // Remembers where the sidebar ends, for sizing the component list.
                        let bottom = self.sidebar_bottom.clone();
                        canvas(move |bounds, _, _| bottom.set(f32::from(bounds.origin.y + bounds.size.height)), |_, _, _, _| {})
                            .absolute()
                            .size_full()
                    })
                    .child(div().id("sidebar-scroll").size_full().px_1().overflow_y_scrollbar().child(accordion)),
            )
    }

    /// The layer stack section: the switch, how far apart the layers are, a
    /// row per layer (eye, colour, name, thickness) and the picked layer's
    /// colour, opacity and stepping buttons.
    fn render_layers_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let Some(b) = self.board.clone() else { return div().into_any_element() };
        let mut panel = v_flex().gap_2().child(
            Switch::new("sw-stack").label(t!("sw-stack")).checked(self.stack_on).small().tooltip(t!("sw-stack-tip")).on_click(cx.listener(|this, v: &bool, _, cx| {
                this.set_stack(*v);
                cx.notify();
            })),
        );
        if !self.stack_on {
            return panel.child(div().text_xs().text_color(theme.muted_foreground).child(t!("layers-off-hint"))).into_any_element();
        }
        if let Some(sl) = self.explode_slider.clone() {
            panel = panel.child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .text_sm()
                    .child(div().text_color(theme.muted_foreground).child(t!("layers-explode")))
                    .child(div().flex_1().child(Slider::new(&sl).accessibility_label(t!("layers-explode"))))
                    .child(div().w(px(40.0)).text_right().child(format!("{:.0}%", self.explode * 100.0))),
            );
        }
        let swatch = |c: [f32; 3]| -> Hsla { rgb(((c[0].clamp(0.0, 1.0) * 255.0) as u32) << 16 | ((c[1].clamp(0.0, 1.0) * 255.0) as u32) << 8 | (c[2].clamp(0.0, 1.0) * 255.0) as u32).into() };
        let mut rows = v_flex().gap_0p5();
        for (i, (l, look)) in b.stackup.iter().zip(&self.layer_looks).enumerate() {
            let sel = self.layer_sel == Some(i);
            let shown = look.visible && (!self.layer_solo || sel);
            let name = if l.label.is_empty() { l.name.clone() } else { format!("{} ({})", l.name, l.label) };
            let thick = if l.thickness > 0.0 { format!("{:.3} mm", l.thickness) } else { String::new() };
            let kind = t!(match l.kind {
                pcb::LayerKind::Copper => "kind-copper",
                pcb::LayerKind::Dielectric => "kind-dielectric",
                pcb::LayerKind::Mask => "kind-mask",
                pcb::LayerKind::Silk => "kind-silk",
                pcb::LayerKind::Paste => "kind-paste",
            });
            let tip = if l.material.is_empty() { kind.clone() } else { format!("{kind}: {}", l.material) };
            rows = rows.child(
                h_flex()
                    .id(("layer", i))
                    .w_full()
                    .h(px(26.0))
                    .px_1()
                    .gap_2()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .when(sel, |d| d.bg(theme.list_active))
                    .hover(|d| d.bg(theme.list_hover))
                    .when(!shown, |d| d.opacity(0.45))
                    .child(
                        Button::new(("layer-eye", i))
                            .icon(if look.visible { Lucide::Eye } else { Lucide::EyeOff })
                            .xsmall()
                            .ghost()
                            .tooltip(t!("layer-visible-tip"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.set_layer_look(i, |l| l.visible = !l.visible);
                                cx.notify();
                            })),
                    )
                    .child(div().flex_none().size(px(14.0)).rounded_sm().border_1().border_color(theme.border).bg(swatch(look.color)).opacity(look.opacity.max(0.25)))
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(name))
                    .child(div().flex_none().text_xs().text_color(theme.muted_foreground).child(thick))
                    .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let next = if this.layer_sel == Some(i) && !this.layer_solo { None } else { Some(i) };
                        this.select_layer(next);
                        cx.notify();
                    })),
            );
        }
        panel = panel.child(rows);
        let n = self.layer_looks.len();
        if let Some(i) = self.layer_sel {
            let look = self.layer_looks[i];
            let step = |d: isize| move |this: &mut Viewer, _: &ClickEvent, _: &mut Window, cx: &mut Context<Viewer>| {
                let cur = this.layer_sel.unwrap_or(0) as isize;
                let next = (cur + d).rem_euclid(this.layer_looks.len().max(1) as isize) as usize;
                this.select_layer(Some(next));
                cx.notify();
            };
            let mut palette = h_flex().gap_1().flex_wrap();
            for (k, c) in LAYER_PALETTE.iter().enumerate() {
                let c = *c;
                let active = (0..3).all(|j| (look.color[j] - c[j]).abs() < 0.01);
                palette = palette.child(
                    div()
                        .id(("layer-color", k))
                        .size(px(20.0))
                        .rounded_full()
                        .bg(swatch(c))
                        .border_2()
                        .border_color(if active { theme.primary } else { theme.border })
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(i) = this.layer_sel {
                                this.set_layer_look(i, |l| l.color = c);
                            }
                            cx.notify();
                        })),
                );
            }
            panel = panel.child(
                v_flex()
                    .gap_2()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(Button::new("layer-prev").icon(IconName::ChevronUp).xsmall().outline().tooltip(t!("layer-prev")).on_click(cx.listener(step(-1))))
                            .child(Button::new("layer-next").icon(IconName::ChevronDown).xsmall().outline().tooltip(t!("layer-next")).on_click(cx.listener(step(1))))
                            .child({
                                let b = Button::new("layer-solo").icon(Lucide::Focus).label(t!("layer-solo")).xsmall().on_click(cx.listener(|this, _, _, cx| {
                                    this.layer_solo = !this.layer_solo;
                                    this.update_opacity();
                                    cx.notify();
                                }));
                                if self.layer_solo { b.primary() } else { b.outline() }
                            })
                            .child(div().flex_1())
                            .child(div().text_xs().text_color(theme.muted_foreground).child(format!("{}/{}", i + 1, n))),
                    )
                    .when_some(self.layer_slider.clone(), |el, sl| {
                        el.child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .text_sm()
                                .child(div().text_color(theme.muted_foreground).child(t!("layer-opacity")))
                                .child(div().flex_1().child(Slider::new(&sl).accessibility_label(t!("layer-opacity"))))
                                .child(div().w(px(40.0)).text_right().child(format!("{:.0}%", look.opacity * 100.0))),
                        )
                    })
                    .child(div().text_xs().text_color(theme.muted_foreground).child(t!("layer-color")))
                    .child(palette),
            );
        } else {
            panel = panel.child(div().text_xs().text_color(theme.muted_foreground).child(t!("layers-hint")));
        }
        let all_shown = self.layer_looks.iter().all(|l| l.visible) && !self.layer_solo;
        panel
            .child(Button::new("layers-show-all").icon(Lucide::Eye).label(t!("layers-show-all")).xsmall().outline().disabled(all_shown).on_click(cx.listener(|this, _, _, cx| {
                this.layer_solo = false;
                for l in &mut this.layer_looks {
                    l.visible = true;
                }
                this.update_opacity();
                cx.notify();
            })))
            .into_any_element()
    }

    /// The nets section: what the highlighted net is, and every net of the
    /// board (only the rows in view are built).
    fn render_nets_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let Some(b) = self.board.clone() else { return div().into_any_element() };
        if self.net_order.is_empty() {
            return div().text_xs().text_color(theme.muted_foreground).child(t!("nets-none")).into_any_element();
        }
        let list = uniform_list("nets", self.net_order.len(), cx.processor(|this: &mut Viewer, range: std::ops::Range<usize>, _window, cx| this.net_rows(range, cx)))
            .track_scroll(&self.net_scroll)
            .size_full()
            .pr_3();
        let list = div()
            .relative()
            .w_full()
            .h(px(220.0))
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .p_1()
            .child(list)
            .child(div().absolute().top_0().right_0().bottom_0().w(Scrollbar::width()).child(Scrollbar::vertical(&self.net_scroll)));
        v_flex()
            .gap_2()
            .child(div().text_xs().text_color(theme.muted_foreground).child(t!("nets-hint")))
            .when_some(self.net, |el, n| {
                let info = stack::net_info(&b, n);
                el.child(
                    v_flex()
                        .gap_1()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background)
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(div().size(px(12.0)).rounded_full().bg(rgb(0xffdb1f)))
                                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().font_weight(FontWeight::SEMIBOLD).child(b.nets.get(n as usize).cloned().unwrap_or_default()))
                                .child(Button::new("net-clear").icon(IconName::Close).xsmall().ghost().tooltip(t!("net-clear")).on_click(cx.listener(|this, _, _, cx| {
                                    this.set_net(None);
                                    cx.notify();
                                }))),
                        )
                        .child(div().text_xs().child(t!("net-info", pads = info.pads, vias = info.vias, len = format!("{:.1}", info.length))))
                        .when(!info.layers.is_empty(), |el| el.child(div().text_xs().text_color(theme.muted_foreground).child(t!("net-layers", layers = info.layers.join(", "))))),
                )
            })
            .child(list)
            .into_any_element()
    }

    fn net_rows(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(b) = self.board.clone() else { return Vec::new() };
        let theme = cx.theme().clone();
        let order = self.net_order.clone();
        order[range.start.min(order.len())..range.end.min(order.len())]
            .iter()
            .map(|&(n, pads)| {
                let sel = self.net == Some(n);
                h_flex()
                    .id(("net", n as usize))
                    .w_full()
                    .h(px(COMP_ROW_H))
                    .px_2()
                    .gap_2()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .when(sel, |d| d.bg(theme.list_active))
                    .hover(|d| d.bg(theme.list_hover))
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().when(sel, |d| d.font_weight(FontWeight::SEMIBOLD)).child(b.nets.get(n as usize).cloned().unwrap_or_default()))
                    .child(div().flex_none().text_xs().text_color(theme.muted_foreground).child(t!("net-pads", n = pads)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let next = if this.net == Some(n) { None } else { Some(n) };
                        this.set_net(next);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// The highlighted net's name over the 3D view, with a button to stop.
    fn render_net_pill(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let n = self.net?;
        let b = self.board.as_ref()?;
        let theme = cx.theme();
        let info = stack::net_info(b, n);
        Some(
            h_flex()
                .id("net-pill")
                .absolute()
                .top_3()
                .left(relative(0.5))
                .ml(px(-170.0))
                .w(px(340.0))
                .px_3()
                .py_1p5()
                .gap_2()
                .items_center()
                .rounded_full()
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover.opacity(0.94))
                .shadow_md()
                .text_sm()
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(div().flex_none().size(px(12.0)).rounded_full().bg(rgb(0xffdb1f)))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().overflow_hidden().whitespace_nowrap().text_ellipsis().font_weight(FontWeight::SEMIBOLD).child(b.nets.get(n as usize).cloned().unwrap_or_default()))
                        .child(div().text_xs().text_color(theme.muted_foreground).child(t!("net-info", pads = info.pads, vias = info.vias, len = format!("{:.1}", info.length)))),
                )
                .child(Button::new("net-pill-clear").icon(IconName::Close).xsmall().ghost().tooltip(t!("net-clear")).on_click(cx.listener(|this, _, _, cx| {
                    this.set_net(None);
                    cx.notify();
                })))
                .into_any_element(),
        )
    }

    /// The net of the copper under the mouse: on the layer clicked in the
    /// layer stack, or on the outer copper of the ordinary board.
    fn net_under(&mut self, pos: Point<Pixels>, id: u32) -> Option<u32> {
        let b = self.board.clone()?;
        let p = {
            let vs = self.view.borrow();
            let bounds = vs.bounds?;
            let f = vs.frame.as_ref()?;
            let cam = vs.key.as_ref()?.cam;
            let x = f32::from(pos.x - bounds.origin.x) * vs.scale;
            let y = f32::from(pos.y - bounds.origin.y) * vs.scale;
            if x < 0.0 || y < 0.0 || x >= f.w as f32 || y >= f.h as f32 {
                return None;
            }
            f.point_at(&cam, x as usize, y as usize)?
        };
        if self.stack_geo.is_none() {
            self.stack_geo = Some(Arc::new(stack::build(&b)));
        }
        let geo = self.stack_geo.clone()?;
        let base = b.footprints.len() as u32 + 1;
        let layer = if self.stack_on && id >= base {
            (id - base) as usize
        } else if id == 0 && !self.stack_on {
            let side = if p.z > b.thickness as f32 / 2.0 { b.copper_names.first() } else { b.copper_names.last() };
            b.stackup.iter().position(|l| Some(&l.name) == side)?
        } else {
            return None;
        };
        (b.stackup.get(layer)?.kind == pcb::LayerKind::Copper).then_some(())?;
        stack::net_at(&geo, layer, (p.x as f64, -p.y as f64))
    }

    /// Highlight a net (None: none).
    fn set_net(&mut self, net: Option<u32>) {
        if net == self.net {
            return;
        }
        self.net = net;
        self.rebuild_scene();
        if let Some(n) = net {
            if let Some(row) = self.net_order.iter().position(|(i, _)| *i == n) {
                self.net_scroll.scroll_to_item(row, ScrollStrategy::Center);
            }
        }
    }

    /// Show the board as its layer stack, or as the ordinary board.
    fn set_stack(&mut self, on: bool) {
        if on == self.stack_on {
            return;
        }
        self.stack_on = on;
        self.update_opacity();
        self.rebuild_scene();
    }

    /// Change one layer's look; colour changes rebuild the scene, the rest only
    /// the opacities.
    fn set_layer_look(&mut self, i: usize, f: impl FnOnce(&mut stack::LayerLook)) {
        let Some(l) = self.layer_looks.get_mut(i) else { return };
        let before = *l;
        f(l);
        let after = *l;
        if before.color != after.color {
            self.rebuild_scene();
        }
        self.update_opacity();
    }

    /// Pick a layer in the list (and show only it, when showing one at a time).
    fn select_layer(&mut self, i: Option<usize>) {
        self.layer_sel = i.filter(|&i| i < self.layer_looks.len());
        self.update_opacity();
    }

    /// Let AI agents control this window (MCP), or stop letting them.
    fn toggle_mcp(&mut self, cx: &mut Context<Self>) {
        if self.mcp_live.take().is_some() {
            self.notify_user(t!("notice-mcp-off"), cx);
            return;
        }
        match mcp::start_live(cx) {
            Ok(l) => {
                self.mcp_live = Some(l);
                self.notify_user(t!("notice-mcp-on"), cx);
            }
            Err(e) => self.notify_user(t!("notice-mcp-failed", error = e), cx),
        }
    }

    /// A new light: the realistic look comes on (the light is its own), and
    /// the view is redrawn quickly while it keeps changing.
    fn set_light(&mut self, n: render::Lighting, cx: &mut Context<Self>) {
        if n == self.light {
            return;
        }
        self.light = n;
        if !self.realistic {
            self.realistic = true;
            if !cfg!(windows) {
                self.pathtrace = true;
            }
        }
        self.quick_preview(cx);
        cx.notify();
    }

    /// Place the light from a point on the position pad: the angle round the
    /// centre gives the direction (bottom = the viewer's side), the distance
    /// from the centre the height (centre = overhead, rim = low).
    fn light_from(&mut self, p: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(b) = self.light_pad.get() else { return };
        let c = b.center();
        let half = (f32::from(b.size.width) / 2.0 - LIGHT_DOT / 2.0).max(1.0);
        let (x, y) = (f32::from(p.x - c.x), f32::from(p.y - c.y));
        let r = (x * x + y * y).sqrt();
        let mut n = self.light;
        n.elevation = (90.0 * (1.0 - (r / half).min(1.0))).max(3.0).round();
        if r > 2.0 {
            n.azimuth = (self.cam.yaw + x.atan2(y).to_degrees()).rem_euclid(360.0).round();
        }
        self.set_light(n, cx);
    }

    /// The lighting controls over the 3D view: a button that opens a small
    /// panel with the kind of light, its strength and a pad for its position.
    fn render_light_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !(self.gpu || self.hw_rt) {
            return None;
        }
        let theme = cx.theme();
        // Clicks, drags and the wheel on the panel stay off the 3D view.
        let base = div()
            .id("light-panel")
            .absolute()
            .top_3()
            .left_3()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation());
        if !self.light_open {
            return Some(
                base.child(
                    Button::new("light-open")
                        .icon(Lucide::Lightbulb)
                        .label(t!("light-title"))
                        .small()
                        .tooltip(t!("light-tip"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.light_open = true;
                            cx.notify();
                        })),
                )
                .into_any_element(),
            );
        }
        let l = self.light;
        let (lit, active) = (self.realistic, theme.primary);
        let mut kinds = h_flex().gap_1().flex_wrap();
        for (i, src) in render::LightSource::ALL.into_iter().enumerate() {
            let (id, icon, label) = match src {
                render::LightSource::Studio => ("light-studio", Lucide::LampDesk, t!("light-studio")),
                render::LightSource::Sun => ("light-sun", Lucide::Sun, t!("light-sun")),
                render::LightSource::Softbox => ("light-softbox", Lucide::Lightbulb, t!("light-softbox")),
                render::LightSource::Overcast => ("light-overcast", Lucide::Cloud, t!("light-overcast")),
            };
            let _ = i;
            let b = Button::new(id).icon(icon).label(label).xsmall().on_click(cx.listener(move |this, _, _, cx| {
                let mut n = this.light;
                n.source = src;
                this.set_light(n, cx);
            }));
            kinds = kinds.child(if l.source == src { b.primary() } else { b.ghost() });
        }

        // The position pad: the board seen from above, turned with the view.
        let size = LIGHT_PAD;
        let c = size / 2.0;
        let reach = c - LIGHT_DOT / 2.0;
        let rel = (l.azimuth - self.cam.yaw).to_radians();
        let r = (90.0 - l.elevation).clamp(0.0, 90.0) / 90.0 * reach;
        let (dx, dy) = (rel.sin() * r, rel.cos() * r);
        let ring = |frac: f32| {
            let rr = reach * frac;
            div().absolute().left(px(c - rr)).top(px(c - rr)).size(px(2.0 * rr)).rounded_full().border_1().border_color(theme.border)
        };
        let cell = self.light_pad.clone();
        let pad = div()
            .id("light-pad")
            .relative()
            .flex_none()
            .size(px(size))
            .rounded_full()
            .border_1()
            .border_color(theme.border)
            .bg(theme.muted)
            .cursor_pointer()
            .child(canvas(move |b, _, _| cell.set(Some(b)), |_, _, _, _| {}).absolute().size_full())
            .child(ring(2.0 / 3.0))
            .child(ring(1.0 / 3.0))
            // The board in the middle, and the viewer at the bottom.
            .child(div().absolute().left(px(c - 9.0)).top(px(c - 6.0)).w(px(18.0)).h(px(12.0)).rounded_sm().bg(gpui_kit::rgb(0x2f7d46)).border_1().border_color(theme.border))
            .child(div().absolute().left(px(c - 7.0)).bottom(px(2.0)).child(Icon::new(Lucide::Eye).xsmall().text_color(theme.muted_foreground)))
            // The light.
            .child(
                div()
                    .absolute()
                    .left(px(c + dx - LIGHT_DOT / 2.0))
                    .top(px(c + dy - LIGHT_DOT / 2.0))
                    .size(px(LIGHT_DOT))
                    .rounded_full()
                    .bg(gpui_kit::rgb(0xffc83d))
                    .border_2()
                    .border_color(gpui_kit::white())
                    .shadow_md(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.light_drag = true;
                    this.light_from(ev.position, cx);
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.light_drag {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.light_from(ev.position, cx);
                    } else {
                        this.light_drag = false;
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.light_drag = false;
                    cx.notify();
                }),
            );

        let panel = v_flex()
            .w(px(250.0))
            .p_3()
            .gap_2()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover.opacity(0.94))
            .shadow_lg()
            .text_sm()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(h_flex().gap_1p5().items_center().child(Icon::new(Lucide::Lightbulb).small().text_color(if lit { active } else { theme.muted_foreground })).child(div().font_weight(FontWeight::SEMIBOLD).child(t!("light-title"))))
                    .child(
                        h_flex()
                            .gap_1()
                            .child(Button::new("light-reset").icon(Lucide::RotateCcw).xsmall().ghost().tooltip(t!("light-reset")).on_click(cx.listener(|this, _, window, cx| {
                                if let Some(s) = this.light_slider.clone() {
                                    s.update(cx, |s, cx| s.set_value(100.0, window, cx));
                                }
                                this.set_light(render::Lighting::default(), cx);
                            })))
                            .child(Button::new("light-close").icon(Lucide::Close).xsmall().ghost().tooltip(t!("light-close")).on_click(cx.listener(|this, _, _, cx| {
                                this.light_open = false;
                                cx.notify();
                            }))),
                    ),
            )
            .child(kinds)
            .when_some(self.light_slider.clone(), |el, s| {
                el.child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().text_color(theme.muted_foreground).child(t!("light-intensity")))
                        .child(div().flex_1().child(Slider::new(&s).accessibility_label(t!("light-intensity"))))
                        .child(div().w(px(40.0)).text_right().child(format!("{:.0}%", l.intensity * 100.0))),
                )
            })
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(pad)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .text_xs()
                            .child(div().text_color(theme.muted_foreground).child(t!("light-position")))
                            .child(div().child(t!("light-angles", az = format!("{:.0}", l.azimuth), el = format!("{:.0}", l.elevation)))),
                    ),
            )
            .child(div().text_xs().text_color(theme.muted_foreground).child(t!("light-pad-hint")));
        Some(base.child(panel).into_any_element())
    }

    fn render_selection(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let i = self.selected?;
        let b = self.board.as_ref()?;
        let fp = b.footprints.get(i)?;
        let theme = cx.theme();
        let model = match self.info.as_ref().and_then(|inf| inf.status.get(i)) {
            Some(ModelStatus::Loaded(p)) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            Some(ModelStatus::Missing) => t!("model-missing"),
            Some(ModelStatus::Box) => t!("model-box"),
            _ => t!("model-none"),
        };
        let lib = fp.lib.split(':').next_back().unwrap_or(&fp.lib).to_string();
        Some(
            v_flex()
                .absolute()
                .top_3()
                .right_3()
                .w(px(300.0))
                .p_3()
                .gap_1p5()
                .rounded_lg()
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .shadow_lg()
                .child(
                    h_flex()
                        .justify_between()
                        .gap_2()
                        .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_lg().font_weight(FontWeight::BOLD).child(fp.reference.clone()))
                        .child(Button::new("close-sel").label(t!("sel-close")).xsmall().ghost().on_click(cx.listener(|this, _, _, cx| {
                            this.selected = None;
                            cx.notify();
                        }))),
                )
                .child(info_row(t!("sel-value"), fp.value.clone(), cx))
                .child(info_row(t!("sel-footprint"), lib, cx))
                .child(info_row(t!("sel-side"), fp.side_name(), cx))
                .child(info_row(t!("sel-position"), format!("{:.2}, {:.2} mm", fp.pos.0, fp.pos.1), cx))
                .child(info_row(t!("sel-rotation"), format!("{:.1}°", fp.angle), cx))
                .child(info_row(t!("sel-pads"), fp.pads.len().to_string(), cx))
                .child(info_row(t!("sel-mounting"), if fp.through_hole { t!("mount-tht") } else { t!("mount-smd") }, cx))
                .child(info_row(t!("sel-model"), model, cx))
                .child(div().h(px(1.0)).my_1().bg(theme.border))
                .child(
                    h_flex()
                        .justify_between()
                        .child(Switch::new("sel-visible").label(t!("sel-visible")).checked(!self.hidden.get(i).copied().unwrap_or(false)).small().on_click(cx.listener(move |this, v: &bool, _, cx| {
                            if this.hidden.get(i).copied().unwrap_or(false) == *v {
                                this.toggle_hidden(i);
                            }
                            cx.notify();
                        })))
                        .child(Button::new("sel-isolate").icon(Lucide::Focus).label(t!("sel-isolate")).xsmall().ghost().on_click(cx.listener(move |this, _, _, cx| {
                            this.isolate(i);
                            cx.notify();
                        }))),
                )
                .when_some(self.opacity_slider.clone(), |el, s| {
                    let pct = self.alpha.get(i).copied().unwrap_or(1.0) * 100.0;
                    el.child(
                        h_flex()
                            .gap_3()
                            .items_center()
                            .child(div().text_sm().text_color(theme.muted_foreground).child(t!("sel-opacity")))
                            .child(div().flex_1().child(Slider::new(&s).accessibility_label(t!("sel-opacity"))))
                            .child(div().w(px(40.0)).text_sm().text_right().child(format!("{pct:.0}%"))),
                    )
                }),
        )
    }
}

fn natural_key(s: &str) -> (String, u64, String) {
    let p: String = s.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let rest = &s[p.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    (p, digits.parse().unwrap_or(0), rest[digits.len()..].to_string())
}

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame_start = Instant::now();
        self.profile_step(frame_start, window, cx);
        self.view.borrow_mut().prof = FrameTiming { start: Some(frame_start), ..Default::default() };

        // Screenshot mode: draw ~120 frames, save the window picture, quit.
        // The 3D picture is drawn in the background, so also wait until the
        // one on screen is up to date (at most ~3000 frames).
        if let Some(shot) = &mut self.shot {
            shot.frames += 1;
            if shot.frames == 1 || shot.frames == 10 {
                send_to_back(window);
            }
            let current = self.view.borrow().current;
            // Pointer actions (`--click`, `--hover`), one every ACTION_FRAMES frames.
            let n = shot.actions.len() as u32;
            if shot.frames % ACTION_FRAMES == 0 && shot.frames / ACTION_FRAMES >= 1 && shot.frames / ACTION_FRAMES <= n {
                let (click, x, y) = shot.actions[(shot.frames / ACTION_FRAMES - 1) as usize];
                let position = point(px(x), px(y));
                window.defer(cx, move |window, cx| {
                    window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::default() }), cx);
                    if click {
                        window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }), cx);
                        window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::default(), click_count: 1 }), cx);
                    }
                });
            }
            let ready = shot.frames >= 120.max((n + 2) * ACTION_FRAMES);
            if shot.frames >= 3000 || (ready && current) {
                let path = shot.path.clone();
                match window.render_to_image() {
                    Ok(img) => {
                        if let Some(dir) = path.parent() {
                            let _ = std::fs::create_dir_all(dir);
                        }
                        if let Err(e) = img.save(&path) {
                            eprintln!("salvataggio non riuscito: {e}");
                        }
                    }
                    Err(e) => eprintln!("cattura non riuscita: {e}"),
                }
                cx.quit();
            } else {
                window.request_animation_frame();
            }
        }

        // The opacity slider of the selected component: made once, then kept in step.
        if self.opacity_slider.is_none() {
            let s = cx.new(|_| SliderState::new().min(0.0).max(100.0).step(1.0).default_value(100.0));
            cx.subscribe(&s, |this, _, ev: &SliderEvent, cx| {
                let (SliderEvent::Change(v) | SliderEvent::Release(v)) = ev;
                if let Some(i) = this.selected {
                    let a = (v.start() / 100.0).clamp(0.0, 1.0);
                    if this.alpha.get(i).map(|&old| (old - a).abs() > 1e-4).unwrap_or(false) {
                        this.alpha[i] = a;
                        this.hidden[i] = false;
                        this.update_opacity();
                        this.quick_preview(cx);
                        cx.notify();
                    }
                }
            })
            .detach();
            self.opacity_slider = Some(s);
        }
        if self.slider_for != self.selected {
            self.slider_for = self.selected;
            if let (Some(s), Some(i)) = (self.opacity_slider.clone(), self.selected) {
                let a = self.alpha.get(i).copied().unwrap_or(1.0) * 100.0;
                s.update(cx, |s, cx| s.set_value(a, window, cx));
            }
        }

        // The layer stack's sliders: made once, the opacity one kept in step
        // with the picked layer.
        if self.explode_slider.is_none() {
            let start = self.explode * 100.0;
            let s = cx.new(|_| SliderState::new().min(0.0).max(100.0).step(1.0).default_value(start));
            cx.subscribe(&s, |this, _, ev: &SliderEvent, cx| {
                // The layers are laid out again when the slider is let go.
                match ev {
                    SliderEvent::Change(v) => this.explode = (v.start() / 100.0).clamp(0.0, 1.0),
                    SliderEvent::Release(v) => {
                        this.explode = (v.start() / 100.0).clamp(0.0, 1.0);
                        this.rebuild_scene();
                    }
                }
                cx.notify();
            })
            .detach();
            self.explode_slider = Some(s);
        }
        if self.layer_slider.is_none() {
            let s = cx.new(|_| SliderState::new().min(0.0).max(100.0).step(1.0).default_value(100.0));
            cx.subscribe(&s, |this, _, ev: &SliderEvent, cx| {
                let (SliderEvent::Change(v) | SliderEvent::Release(v)) = ev;
                if let Some(i) = this.layer_sel {
                    let a = (v.start() / 100.0).clamp(0.0, 1.0);
                    if this.layer_looks.get(i).map(|l| (l.opacity - a).abs() > 1e-4).unwrap_or(false) {
                        this.set_layer_look(i, |l| l.opacity = a);
                        this.quick_preview(cx);
                        cx.notify();
                    }
                }
            })
            .detach();
            self.layer_slider = Some(s);
        }
        if self.layer_slider_for != self.layer_sel {
            self.layer_slider_for = self.layer_sel;
            if let (Some(s), Some(i)) = (self.layer_slider.clone(), self.layer_sel) {
                let a = self.layer_looks.get(i).map(|l| l.opacity).unwrap_or(1.0) * 100.0;
                s.update(cx, |s, cx| s.set_value(a, window, cx));
            }
        }

        // `--mcp-window`: agents may control this window from the start.
        if self.mcp_auto {
            self.mcp_auto = false;
            self.toggle_mcp(cx);
        }

        // The lighting panel's strength slider: made once.
        if self.light_slider.is_none() {
            let start = self.light.intensity * 100.0;
            let s = cx.new(|_| SliderState::new().min(0.0).max(200.0).step(5.0).default_value(start));
            cx.subscribe(&s, |this, _, ev: &SliderEvent, cx| {
                let (SliderEvent::Change(v) | SliderEvent::Release(v)) = ev;
                let mut n = this.light;
                n.intensity = (v.start() / 100.0).clamp(0.0, 2.0);
                this.set_light(n, cx);
            })
            .detach();
            self.light_slider = Some(s);
        }

        // Follow the system colours while the theme is "Same as system".
        if self.theme_choice == ThemeChoice::System && appearance_is_dark(window) != cx.theme().is_dark() {
            apply_theme(ThemeChoice::System, window, cx);
        }
        let title = match &self.board {
            Some(b) => format!("{} — {APP_NAME}", b.name),
            None => APP_NAME.to_string(),
        };
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }

        let theme = cx.theme().clone();
        let scene = self.scene.clone();
        let cam = self.cam;
        let vis = self.vis_ver;
        let opacity = self.opacity.clone();
        let state = self.view.clone();
        let state_paint = self.view.clone();
        let highlight = self.selected.map(|i| i as u32 + 1);
        let dark = self.bg_dark(cx);
        let axes = self.axes;
        let ss = self.quality();
        let version = self.version;
        self.update_detail(cx);
        let details = self.detail.clone();
        let detail = self.detail_ver;
        let style = self.style;
        let marks = self.overlay_data();
        let overlay_ver = self.overlay_ver;
        // The graphics card, unless it failed: then say so once and stay on the processor.
        #[cfg(windows)]
        if self.gpu && !self.gpu_failed {
            if let Some(e) = gpu::failure() {
                self.gpu_failed = true;
                self.gpu = false;
                eprintln!("{e}");
                self.notice = Some((t!("notice-gpu-failed"), Instant::now()));
            }
        }
        let use_gpu = self.gpu;
        let realistic = (self.gpu || self.hw_rt) && self.realistic;
        let light = self.light;
        // Path tracing only while the view is still (quality 2); moving uses
        // the quick rasterised realistic look.
        let pt_on = realistic && self.pathtrace && ss > 1;

        let weak = cx.entity().downgrade();
        let viewport = canvas(
            move |bounds, window, cx| {
                let scale = window.scale_factor();
                let w = (f32::from(bounds.size.width) * scale).round().max(1.0) as usize;
                let h = (f32::from(bounds.size.height) * scale).round().max(1.0) as usize;
                let mut key = RenderKey { w, h, cam, version, highlight, dark, ss, axes, detail, style, vis, gpu: use_gpu, realistic, pt: 0, light: light.bits() };
                let mut guard = state.borrow_mut();
                let st = &mut *guard;
                st.bounds = Some(bounds);
                st.scale = scale;
                if let Some(t) = st.prof.start {
                    st.prof.ui_ms = t.elapsed().as_secs_f32() * 1000.0;
                }
                (st.prof.w, st.prof.h, st.prof.scale, st.prof.ss) = (w, h, scale, ss);

                // A picture finished in the background: show it. The one it
                // replaces lends its memory to the next picture.
                let mut fresh = false;
                if let Some((k, mut frame)) = st.incoming.take() {
                    let old_base = std::mem::replace(&mut st.base, std::mem::take(&mut frame.bgra));
                    st.prof.fresh = true;
                    st.prof.stats = frame.stats;
                    st.last_ms = frame.stats.total_ms;
                    if let Some(mut old) = st.frame.replace(frame) {
                        old.bgra = old_base;
                        st.spare = Some(old);
                    }
                    st.key = Some(k);
                    fresh = true;
                    // Path tracing: while the view stays the same, ask for more
                    // samples until the picture is clean.
                    st.pt_samples = st.frame.as_ref().map(|f| f.stats.pt_samples).unwrap_or(0);
                    if pt_on && k.pt == st.pt_round && st.pt_samples > 0 && st.pt_samples < PT_TARGET {
                        st.pt_round += 1;
                    }
                }
                if pt_on {
                    key.pt = st.pt_round;
                }

                // The 3D picture is drawn on a worker thread, so the window
                // never waits for it: while one is being drawn the last one stays
                // on screen, and the next starts as soon as it is done, with the
                // newest camera.
                st.current = st.key.as_ref() == Some(&key) && !st.busy;
                if st.key.as_ref() != Some(&key) && !st.busy {
                    st.busy = true;
                    let spare = st.spare.take();
                    let (scene, details, opacity) = (scene.clone(), details.clone(), opacity.clone());
                    let job = cx.background_spawn(async move {
                        let mut opts = screen_options(style, dark, ss, scale);
                        opts.realistic = realistic;
                        opts.path_trace = pt_on;
                        opts.light = light;
                        opts.highlight = highlight;
                        opts.axes = axes;
                        opts.opacity = Some(opacity);
                        // The graphics card when chosen; the processor when it
                        // is not, or when the card fails.
                        #[cfg(windows)]
                        let spare = if use_gpu {
                            match gpu::render(&scene, &details, &cam, w, h, &opts, spare) {
                                Ok(f) => return f,
                                Err(e) => {
                                    eprintln!("{e}");
                                    None
                                }
                            }
                        } else {
                            spare
                        };
                        #[cfg(not(windows))]
                        if pt_on {
                            opts.supersample = 1;
                        }
                        #[allow(unused_mut)]
                        let mut frame = render::render_into(&scene, &details, &cam, w, h, &opts, spare);
                        #[cfg(not(windows))]
                        if pt_on {
                            hw_colour(&mut frame, &scene, &cam, &opts);
                        }
                        frame
                    });
                    let (state, weak) = (state.clone(), weak.clone());
                    cx.spawn(async move |cx| {
                        let frame = job.await;
                        {
                            let mut st = state.borrow_mut();
                            st.busy = false;
                            st.incoming = Some((key, frame));
                        }
                        let _ = weak.update(cx, |_, cx| cx.notify());
                    })
                    .detach();
                }

                let shown = st.key;
                if let Some(k) = shown.filter(|_| fresh || st.overlay != Some(overlay_ver) || st.image.is_none()) {
                    let t0 = Instant::now();
                    // Measurements go on a copy, so moving the mouse never redraws
                    // the 3D; they use the camera the picture was drawn with.
                    let (w, h, cam) = (k.w, k.h, k.cam);
                    let mut buf = st.base.clone();
                    marks.draw(&mut buf, w, h, &cam, scale);
                    if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, buf) {
                        let img = Arc::new(RenderImage::new(vec![image::Frame::new(buf)]));
                        if let Some(old) = st.image.replace(img) {
                            st.stale.push(old);
                        }
                    }
                    st.overlay = Some(overlay_ver);
                    st.prof.image_ms = t0.elapsed().as_secs_f32() * 1000.0;
                }
                st.prof.prepared = Some(Instant::now());
                st.image.clone()
            },
            move |bounds, image, window, _cx| {
                if let Some(img) = image {
                    let _ = window.paint_image(bounds, bounds, Corners::default(), img, 0, false);
                }
                state_paint.borrow_mut().prof.painted = Some(Instant::now());
            },
        )
        .size_full();

        // Free images of earlier frames.
        {
            let mut st = self.view.borrow_mut();
            for old in st.stale.drain(..) {
                let _ = window.drop_image(old);
            }
        }

        let hint = div()
            .absolute()
            .bottom_3()
            .right_3()
            .px_2()
            .py_1()
            .rounded_md()
            .text_xs()
            .bg(theme.background.opacity(0.75))
            .text_color(theme.muted_foreground)
            .when(self.measure_mode, |d| d.text_color(theme.primary))
            .child(if self.measure_mode {
                if self.pending.is_some() {
                    t!("hint-measure-second")
                } else {
                    t!("hint-measure-first")
                }
            } else {
                t!("hint-default")
            });

        let measuring = self.measure_mode;
        let viewport = div()
            .id("viewport")
            .relative()
            .flex_1()
            .h_full()
            .overflow_hidden()
            .when(measuring, |d| d.cursor_crosshair())
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !*hovered && this.hover.is_some() {
                    this.hover = None;
                    this.overlay_ver += 1;
                    cx.notify();
                }
            }))
            .child(viewport)
            .child(hint)
            .children(self.render_selection(cx))
            .children(self.render_light_panel(cx))
            .children(self.render_net_pill(cx))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_down))
            .on_mouse_move(cx.listener(Self::on_move))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_drag(cx)))
            .on_mouse_up(MouseButton::Right, cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_drag(cx)))
            .on_mouse_up(MouseButton::Middle, cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_drag(cx)))
            .on_scroll(cx.listener(Self::on_scroll));

        let last_ms = self.view.borrow().last_ms;
        let pt_samples = self.view.borrow().pt_samples;
        let drawn_by = self
            .view
            .borrow()
            .frame
            .as_ref()
            .map(|f| match (f.stats.hw_rt, f.stats.gpu) {
                (true, _) => format!("GPU · RT · {}", hwrt::describe().unwrap_or_default()),
                (false, true) => "GPU".to_string(),
                (false, false) => "CPU".to_string(),
            })
            .unwrap_or_default();
        let tris = self.info.as_ref().map(|i| i.triangles).unwrap_or(0);
        let sel_text = self
            .selected
            .and_then(|i| self.board.as_ref()?.footprints.get(i).map(|f| t!("status-selected", reference = f.reference, value = f.value)))
            .unwrap_or_else(|| t!("status-idle"));
        let notice = self.notice.as_ref().filter(|(_, t)| t.elapsed() < Duration::from_secs(6)).map(|(m, _)| m.clone());
        let status = h_flex()
            .h(px(26.0))
            .px_3()
            .gap_4()
            .items_center()
            .text_xs()
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.title_bar)
            .text_color(theme.muted_foreground)
            .child(div().flex_1().child(sel_text))
            .when_some(notice, |el, n| el.child(div().text_color(theme.success).child(n)))
            .child(t!("status-view", yaw = format!("{:.0}", self.cam.yaw.rem_euclid(360.0)), pitch = format!("{:.0}", self.cam.pitch), dist = format!("{:.0}", self.cam.dist)))
            .child(t!("status-stats", tris = tris, ms = format!("{last_ms:.0}")))
            .when(pt_samples > 0, |el| el.child(t!("status-pt", n = pt_samples)))
            .when(self.mcp_live.is_some(), |el| el.child(div().id("status-mcp").text_color(theme.success).child("MCP").tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new(t!("status-mcp-tip")).build(window, cx))))
            .child(div().text_color(theme.primary).child(drawn_by));

        v_flex()
            .id("root")
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(self.render_menubar(cx))
            .child(self.render_toolbar(cx))
            .child(h_flex().flex_1().min_h_0().child(self.render_sidebar(cx)).child(viewport))
            .child(status)
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                if let Some(p) = paths.0.first() {
                    this.load_path(p.clone());
                    cx.notify();
                }
            }))
    }
}

/// `--bench <board|-> <report.txt>`: time the 3D drawing without opening a window.
fn bench(argv: &[String]) -> bool {
    let Some(i) = argv.iter().position(|a| a == "--bench") else { return false };
    let board = argv.get(i + 1).filter(|b| b.as_str() != "-").map(PathBuf::from);
    let out = argv.get(i + 2).cloned().unwrap_or_else(|| "bench.txt".into());
    let t0 = Instant::now();
    let mut v = Viewer::new(board, None);
    let mut log = format!("load {:.0} ms, {} triangles\n", t0.elapsed().as_secs_f32() * 1000.0, v.scene.tris.len());
    // Fixed costs paid on every frame, before any drawing.
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let t = Instant::now();
    for _ in 0..20 {
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| std::hint::black_box(0));
            }
        });
    }
    log += &format!("starting and joining {threads} threads: {:.2} ms each time (twice per frame)\n", t.elapsed().as_secs_f32() * 1000.0 / 20.0);
    let t = Instant::now();
    for _ in 0..10 {
        let b = vec![0u8; 1600 * 1100 * 12];
        std::hint::black_box(&b);
        let _ = std::hint::black_box(b.iter().step_by(4096).map(|&x| x as u32).sum::<u32>());
    }
    log += &format!("new 1600x1100 output buffers (21 MB, touched): {:.2} ms each\n", t.elapsed().as_secs_f32() * 1000.0 / 10.0);
    let t = Instant::now();
    let cl = v.scene.clusters();
    log += &format!(
        "triangle groups: {} ({} simplified triangles) in {:.0} ms\n",
        cl.list.len(),
        cl.lod_tris.len(),
        t.elapsed().as_secs_f32() * 1000.0
    );
    let t = Instant::now();
    let n_edges = v.scene.edges().len();
    log += &format!("edges: {n_edges} in {:.0} ms\n", t.elapsed().as_secs_f32() * 1000.0);
    for (label, w, h, ss, style) in [
        ("moving 1600x1100", 1600, 1100, 1, RenderStyle::Solid),
        ("moving reduced 800x550", 800, 550, 1, RenderStyle::Solid),
        ("still 1600x1100 x2", 1600, 1100, 2, RenderStyle::Solid),
        ("moving edges 1600x1100", 1600, 1100, 1, RenderStyle::SolidEdges),
        ("moving hidden 1600x1100", 1600, 1100, 1, RenderStyle::HiddenLine),
        ("moving wire 1600x1100", 1600, 1100, 1, RenderStyle::Wireframe),
        ("still hidden x2", 1600, 1100, 2, RenderStyle::HiddenLine),
    ] {
        let mut times = Vec::new();
        let mut last = render::RenderStats::default();
        let mut prev: Option<render::Frame> = None;
        for _ in 0..12 {
            v.cam.yaw += 4.0;
            let mut opts = screen_options(style, true, ss, 1.0);
            opts.axes = true;
            let t = Instant::now();
            // Like the window: each picture reuses the buffers of the one before.
            let f = render::render_into(&v.scene, &[], &v.cam, w, h, &opts, prev.take());
            times.push(t.elapsed().as_secs_f32() * 1000.0);
            last = f.stats;
            prev = Some(f);
        }
        let mut sorted = times.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        log += &format!("{label}: median {:.1} ms, {:?}\n", sorted[sorted.len() / 2], times.iter().map(|t| t.round() as i32).collect::<Vec<_>>());
        let s = last;
        log += &format!(
            "    last: groups {}/{} ({} simplified, {:.1} ms), edges {:.1}, project {:.1} ({} tris), alloc {:.1}, raster {:.1} (cpu: clear {:.1}, tris {:.1}, ghost {:.1}, lines {:.1}, down {:.1}; busiest {:.1} vs avg {:.1}), kept {} of {}\n",
            s.groups_drawn, s.groups, s.groups_simplified, s.cull_ms, s.edges_ms, s.project_ms, s.tris_projected, s.alloc_ms, s.raster_ms, s.cpu_clear_ms, s.cpu_tris_ms, s.cpu_ghost_ms, s.cpu_lines_ms, s.cpu_down_ms, s.busiest_ms, s.average_ms, s.tris_kept, s.tris_in
        );
        // The same pictures drawn by the graphics card.
        #[cfg(windows)]
        if gpu::available() {
            let mut times = Vec::new();
            let mut prev: Option<render::Frame> = None;
            let mut last = render::RenderStats::default();
            for _ in 0..12 {
                v.cam.yaw += 4.0;
                let mut opts = screen_options(style, true, ss, 1.0);
                opts.axes = true;
                let t = Instant::now();
                match gpu::render(&v.scene, &[], &v.cam, w, h, &opts, prev.take()) {
                    Ok(f) => {
                        times.push(t.elapsed().as_secs_f32() * 1000.0);
                        last = f.stats;
                        prev = Some(f);
                    }
                    Err(e) => {
                        log += &format!("    GPU failed: {e}\n");
                        break;
                    }
                }
            }
            if !times.is_empty() {
                let mut sorted = times.clone();
                sorted.sort_by(|a, b| a.total_cmp(b));
                log += &format!(
                    "{label} GPU: median {:.1} ms, {:?}\n    last: upload {:.1}, draw + read back {:.1}\n",
                    sorted[sorted.len() / 2],
                    times.iter().map(|t| t.round() as i32).collect::<Vec<_>>(),
                    last.project_ms,
                    last.raster_ms
                );
            }
        } else {
            log += &format!("    GPU not available: {}\n", gpu::failure().unwrap_or_default());
        }
    }
    // How much do the simplified far-away model parts (quick pictures) change the picture?
    {
        let mut opts = screen_options(RenderStyle::Solid, true, 1, 1.0);
        let (w, h) = (1200, 800);
        opts.lod = false;
        let exact = render::render(&v.scene, &[], &v.cam, w, h, &opts);
        opts.lod = true;
        let quick = render::render(&v.scene, &[], &v.cam, w, h, &opts);
        let n = w * h;
        let differ = (0..n)
            .filter(|&i| (0..3).any(|c| (exact.bgra[i * 4 + c] as i32 - quick.bgra[i * 4 + c] as i32).abs() > 24))
            .count();
        log += &format!(
            "simplified vs exact {w}x{h}: {:.2}% of pixels differ visibly, {} vs {} triangles projected\n",
            100.0 * differ as f32 / n as f32,
            quick.stats.tris_projected,
            exact.stats.tris_projected
        );
    }
    // Do the graphics card's ids and depths (used for picking and measuring)
    // agree with the processor's?
    #[cfg(windows)]
    if gpu::available() {
        let mut opts = screen_options(RenderStyle::Solid, true, 1, 1.0);
        opts.lod = false;
        let (w, h) = (1200, 800);
        let a = render::render(&v.scene, &[], &v.cam, w, h, &opts);
        if let Ok(g) = gpu::render(&v.scene, &[], &v.cam, w, h, &opts, None) {
            let n = w * h;
            let same = (0..n).filter(|&i| a.ids[i] == g.ids[i]).count();
            let mut rel: Vec<f32> = (0..n)
                .filter(|&i| a.ids[i] != u32::MAX && a.ids[i] == g.ids[i])
                .map(|i| ((a.depth[i] - g.depth[i]) / a.depth[i].abs().max(1e-9)).abs())
                .collect();
            rel.sort_by(|x, y| x.total_cmp(y));
            let p = |q: f32| rel.get(((rel.len().max(1) - 1) as f32 * q) as usize).copied().unwrap_or(0.0);
            log += &format!(
                "GPU vs CPU {w}x{h}: ids agree on {:.2}% of pixels; depth difference median {:.1e}, p99 {:.1e}\n",
                100.0 * same as f32 / n as f32,
                p(0.5),
                p(0.99)
            );
        }
    }
    if let (Some(b), Some(m)) = (&v.board, &v.masks) {
        let t = Instant::now();
        let (o, side) = (m.cv.origin, (DETAIL_MAX_TEXELS.sqrt() / 200.0));
        let d = Detail::build(b, &m.cv, 0, &v.look, (o.0 + 20.0, o.1 + 20.0), side, side, 200.0);
        log += &format!("sharp patch {}x{} texels: {:.0} ms\n", d.tex.w, d.tex.h, t.elapsed().as_secs_f32() * 1000.0);
    }
    let _ = std::fs::write(out, log);
    true
}

/// The `--profile` report: mean, median and 90th percentile of each part of a
/// window frame, and of the 3D pictures drawn in the background meanwhile.
fn profile_report(rows: &[(f32, f32, FrameTiming)], tris: usize) -> String {
    use std::fmt::Write as _;
    type Row = (f32, f32, FrameTiming);
    let mut out = String::new();
    let pics: Vec<Row> = rows.iter().copied().filter(|r| r.2.fresh).collect();
    let (Some(first), Some(pic)) = (rows.first().map(|r| r.2), pics.first().map(|r| r.2)) else { return "no frames\n".into() };
    let secs: f32 = rows.iter().map(|r| r.0).sum::<f32>() / 1000.0;
    let s = pic.stats;
    let _ = writeln!(out, "KiCad 3Dxplorer {} frame profile ({} window frames while turning the board)", env!("CARGO_PKG_VERSION"), rows.len());
    let _ = writeln!(
        out,
        "3D view {}x{} px (scale {:.2}, supersampling {}x), drawn by the {}, {} triangles",
        first.w,
        first.h,
        first.scale,
        first.ss,
        if s.gpu { "graphics card (Direct3D 11)" } else { "processor" },
        tris
    );
    if !s.gpu {
        let _ = writeln!(out, "{} threads, {} bands, {} triangle groups", s.threads, s.bands, s.groups);
    }
    let _ = writeln!(
        out,
        "window: {:.0} frames/s; new 3D pictures: {:.0}/s ({} in {:.1} s)\n",
        rows.len() as f32 / secs.max(1e-3),
        pics.len() as f32 / secs.max(1e-3),
        pics.len(),
        secs
    );
    let line = |out: &mut String, set: &[Row], name: &str, f: &dyn Fn(&Row) -> f32| {
        let mut v: Vec<f32> = set.iter().map(f).collect();
        if v.is_empty() {
            return;
        }
        v.sort_by(|a, b| a.total_cmp(b));
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        let at = |q: f32| v[((v.len() - 1) as f32 * q).round() as usize];
        let _ = writeln!(out, "{name:<56} {mean:>8.2} {:>8.2} {:>8.2}", at(0.5), at(0.9));
    };
    let st = |r: &Row| r.2.stats;
    let _ = writeln!(out, "{:<56} {:>8} {:>8} {:>8}", "WINDOW FRAME (ms)", "mean", "median", "p90");
    line(&mut out, rows, "whole frame (time between frames)", &|r| r.0);
    line(&mut out, rows, "  interface build + layout (before the 3D view)", &|r| r.2.ui_ms);
    line(&mut out, rows, "  show a new 3D picture (copy + measurements + image)", &|r| r.2.image_ms);
    line(&mut out, rows, "  rest of the interface: GPUI prepaint + paint", &|r| match (r.2.prepared, r.2.painted) {
        (Some(a), Some(b)) => b.saturating_duration_since(a).as_secs_f32() * 1000.0,
        _ => 0.0,
    });
    line(&mut out, rows, "  after painting: GPU upload, present, next frame", &|r| r.1);
    let _ = writeln!(out, "\n{:<56} {:>8} {:>8} {:>8}", "3D PICTURE, on a worker thread (ms)", "mean", "median", "p90");
    line(&mut out, &pics, "whole picture", &|r| st(r).total_ms);
    if s.gpu {
        line(&mut out, &pics, "  upload (new scene, textures, opacity)", &|r| st(r).project_ms);
        line(&mut out, &pics, "  draw on the graphics card + read back", &|r| st(r).raster_ms);
        line(&mut out, &pics, "  axes", &|r| st(r).axes_ms);
        return out;
    }
    line(&mut out, &pics, "  skip hidden groups, pick simplified, sort near first", &|r| st(r).cull_ms);
    line(&mut out, &pics, "  edge lines (line styles only)", &|r| st(r).edges_ms);
    line(&mut out, &pics, "  project + sort triangles into bands", &|r| st(r).project_ms);
    line(&mut out, &pics, "  output buffers (reused)", &|r| st(r).alloc_ms);
    line(&mut out, &pics, "  raster stage (wall clock)", &|r| st(r).raster_ms);
    line(&mut out, &pics, "  axes", &|r| st(r).axes_ms);
    let _ = writeln!(out, "\n{:<56} {:>8} {:>8} {:>8}", "raster stage, summed over all workers (CPU ms)", "mean", "median", "p90");
    line(&mut out, &pics, "  clear to background", &|r| st(r).cpu_clear_ms);
    line(&mut out, &pics, "  triangles (depth test, texture sampling)", &|r| st(r).cpu_tris_ms);
    line(&mut out, &pics, "  see-through pass", &|r| st(r).cpu_ghost_ms);
    line(&mut out, &pics, "  edge lines", &|r| st(r).cpu_lines_ms);
    line(&mut out, &pics, "  downsample + copy out", &|r| st(r).cpu_down_ms);
    line(&mut out, &pics, "  busiest worker (wall)", &|r| st(r).busiest_ms);
    line(&mut out, &pics, "  average worker (wall)", &|r| st(r).average_ms);
    let _ = writeln!(out, "\n{:<56} {:>8} {:>8} {:>8}", "triangles per picture", "mean", "median", "p90");
    line(&mut out, &pics, "  groups on screen", &|r| st(r).groups_drawn as f32);
    line(&mut out, &pics, "  of which simplified", &|r| st(r).groups_simplified as f32);
    line(&mut out, &pics, "  triangles projected", &|r| st(r).tris_projected as f32);
    line(&mut out, &pics, "  triangles reaching the raster stage", &|r| st(r).tris_kept as f32);
    out
}

/// `--export <board|-> <picture.png|jpg>`: save a picture of the 3D view without a window.
/// `--dump-triangles <board|-> <file>` (developer tool, for comparing ray
/// tracers): the scene's triangles as little-endian f32 (9 per triangle),
/// after a header of the camera for a 1600 x 1000 picture: eye, right, up,
/// forward (3 f32 each), focal length in pixels, triangle count (u32).
fn dump_triangles(argv: &[String]) -> bool {
    let Some(i) = argv.iter().position(|a| a == "--dump-triangles") else { return false };
    let board = argv.get(i + 1).filter(|b| b.as_str() != "-").map(PathBuf::from);
    let Some(out) = argv.get(i + 2) else { return true };
    let mut v = Viewer::new(board, None);
    apply_view_args(&mut v, argv);
    let b = v.cam.basis();
    let focal = 500.0 / (v.cam.fov.to_radians() / 2.0).tan();
    let mut bytes = Vec::with_capacity(v.scene.tris.len() * 36 + 64);
    for x in [b.eye, b.right, b.up, b.fwd] {
        for c in [x.x, x.y, x.z] {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
    }
    bytes.extend_from_slice(&focal.to_le_bytes());
    bytes.extend_from_slice(&(v.scene.tris.len() as u32).to_le_bytes());
    for t in &v.scene.tris {
        for p in t.p {
            for c in [p.x, p.y, p.z] {
                bytes.extend_from_slice(&c.to_le_bytes());
            }
        }
    }
    if let Err(e) = std::fs::write(out, bytes) {
        eprintln!("{e}");
    }
    true
}

fn export(argv: &[String]) -> bool {
    let Some(i) = argv.iter().position(|a| a == "--export") else { return false };
    let board = argv.get(i + 1).filter(|b| b.as_str() != "-").map(PathBuf::from);
    let out = PathBuf::from(argv.get(i + 2).cloned().unwrap_or_else(|| "view.png".into()));
    let mut v = Viewer::new(board, None);
    apply_view_args(&mut v, argv);
    // `--moving`: the quick picture drawn while the board is being turned.
    let ss = if argv.iter().any(|a| a == "--moving") { 1 } else { 3 };
    let mut opts = screen_options(arg_style(argv).unwrap_or(RenderStyle::Solid), false, ss, 1.0);
    opts.axes = true;
    opts.realistic = argv.iter().any(|a| a == "--realistic");
    if let Some(l) = argv.iter().position(|a| a == "--light").and_then(|i| argv.get(i + 1)).and_then(|l| render::Lighting::parse(l)) {
        opts.light = l;
    }
    opts.opacity = Some(v.opacity.clone());
    // `--gpu`: draw it with the graphics card instead (for comparing the two).
    // `--pathtrace [samples]`: the path-traced realistic look (graphics card),
    // drawn until that many samples are averaged (default 128).
    let pt_target = argv.iter().position(|a| a == "--pathtrace").map(|i| argv.get(i + 1).and_then(|n| n.parse::<u32>().ok()).unwrap_or(128));
    if pt_target.is_some() {
        opts.realistic = true;
        opts.path_trace = true;
    }
    let gpu_frame = if let Some(target) = pt_target {
        let t = Instant::now();
        let frame = path_traced(&v.scene, &[], &v.cam, 1600, 1000, &opts, target, Duration::from_secs(300));
        if let Some(f) = &frame {
            let engine = if f.stats.hw_rt { format!("ray-tracing hardware, {}", hwrt::describe().unwrap_or_default()) } else { "Direct3D 11 compute".to_string() };
            println!("path traced: {} samples in {:.1} s ({engine})", f.stats.pt_samples, t.elapsed().as_secs_f32());
        }
        frame
    } else if argv.iter().any(|a| a == "--gpu") {
        #[cfg(windows)]
        let f = gpu::render(&v.scene, &[], &v.cam, 1600, 1000, &opts, None).map_err(|e| eprintln!("{e}")).ok();
        #[cfg(not(windows))]
        let f: Option<render::Frame> = None;
        f
    } else {
        None
    };
    let mut frame = gpu_frame.unwrap_or_else(|| render::render(&v.scene, &[], &v.cam, 1600, 1000, &opts));
    let marks = OverlayData { measures: arg_measures(argv), ..Default::default() };
    marks.draw(&mut frame.bgra, 1600, 1000, &v.cam, 1.0);
    let kind = dialogs::ImageKind::of(&out).unwrap_or(dialogs::ImageKind::Png);
    if let Err(e) = write_picture(&out, kind, frame) {
        eprintln!("{e}");
    }
    true
}

/// `--part-boxes <board|-> <out.json>`: the box each component's 3D model
/// fills on the board (KiCad coordinates, mm: x, y down, z up), for checking
/// model placement against KiCad's own export. Add `--no-solder` to leave
/// the solder joints out.
fn part_boxes(argv: &[String]) -> bool {
    let Some(i) = argv.iter().position(|a| a == "--part-boxes") else { return false };
    let board = argv.get(i + 1).filter(|b| b.as_str() != "-").map(PathBuf::from);
    let out = PathBuf::from(argv.get(i + 2).cloned().unwrap_or_else(|| "parts.json".into()));
    let v = Viewer::new(board, None);
    let Some(b) = v.board.as_ref() else { return true };
    let mut boxes: Vec<Option<[f32; 6]>> = vec![None; b.footprints.len()];
    for t in &v.scene.tris {
        let Some(slot) = (t.obj as usize).checked_sub(1).and_then(|k| boxes.get_mut(k)) else { continue };
        for p in &t.p {
            let (x, y, z) = (p.x, -p.y, p.z);
            let bx = slot.get_or_insert([x, x, y, y, z, z]);
            *bx = [bx[0].min(x), bx[1].max(x), bx[2].min(y), bx[3].max(y), bx[4].min(z), bx[5].max(z)];
        }
    }
    let map: serde_json::Map<String, serde_json::Value> = b
        .footprints
        .iter()
        .zip(&boxes)
        .filter_map(|(f, bx)| bx.map(|bx| (f.reference.clone(), serde_json::json!(bx))))
        .collect();
    if let Err(e) = std::fs::write(&out, serde_json::Value::Object(map).to_string()) {
        eprintln!("{e}");
    }
    true
}

/// `--model-info <file.step|wrl>`: load a 3D model and print its size and
/// where it sits, in millimetres (for checking model placement).
fn model_info(argv: &[String]) -> bool {
    let Some(i) = argv.iter().position(|a| a == "--model-info") else { return false };
    let Some(path) = argv.get(i + 1) else { return true };
    let t = Instant::now();
    match vrml::load_any(std::path::Path::new(path)) {
        Some(m) => {
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for (tri, _) in &m.tris {
                for v in tri {
                    for (k, c) in [v.x, v.y, v.z].into_iter().enumerate() {
                        lo[k] = lo[k].min(c * m.unit);
                        hi[k] = hi[k].max(c * m.unit);
                    }
                }
            }
            println!("{path}: {} triangles, loaded in {:.0} ms", m.tris.len(), t.elapsed().as_secs_f32() * 1000.0);
            println!("  x {:.3} .. {:.3}  (size {:.3})", lo[0], hi[0], hi[0] - lo[0]);
            println!("  y {:.3} .. {:.3}  (size {:.3})", lo[1], hi[1], hi[1] - lo[1]);
            println!("  z {:.3} .. {:.3}  (size {:.3})", lo[2], hi[2], hi[2] - lo[2]);
        }
        None => println!("{path}: could not be read"),
    }
    true
}

/// `--sheet <board|-> <out.pdf|png|jpg> [current|four]`: make an A4 drawing sheet without a window.
fn export_sheet_cli(argv: &[String]) -> bool {
    let Some(i) = argv.iter().position(|a| a == "--sheet") else { return false };
    let board = argv.get(i + 1).filter(|b| b.as_str() != "-").map(PathBuf::from);
    let out = PathBuf::from(argv.get(i + 2).cloned().unwrap_or_else(|| "sheet.pdf".into()));
    let layout = match argv.get(i + 3).map(|s| s.as_str()) {
        Some("current") | Some("attuale") => SheetLayout::CurrentView,
        _ => SheetLayout::FourViews,
    };
    let mut v = Viewer::new(board, None);
    apply_view_args(&mut v, argv);
    let job = sheet::SheetJob {
        scene: v.scene.clone(),
        details: Vec::new(),
        opacity: Some(v.opacity.clone()),
        cam: v.cam,
        layout,
        style: arg_style(argv).unwrap_or(RenderStyle::HiddenLine),
        measures: arg_measures(argv),
        highlight: None,
        info: sheet_info(v.board.as_deref()),
    };
    let t = Instant::now();
    let page = sheet::compose(&job);
    let ms = t.elapsed().as_secs_f32() * 1000.0;
    let kind = dialogs::ImageKind::of(&out).unwrap_or(dialogs::ImageKind::Pdf);
    match sheet::save(page, &out, kind) {
        Ok(()) => println!("sheet {ms:.0} ms"),
        Err(e) => eprintln!("{e}"),
    }
    true
}

/// `--style solid|edges|hidden|wire`
fn arg_style(argv: &[String]) -> Option<RenderStyle> {
    let i = argv.iter().position(|a| a == "--style")?;
    Some(match argv.get(i + 1)?.to_ascii_lowercase().as_str() {
        "edges" | "spigoli" => RenderStyle::SolidEdges,
        "hidden" | "nascoste" => RenderStyle::HiddenLine,
        "wire" | "wireframe" => RenderStyle::Wireframe,
        _ => RenderStyle::Solid,
    })
}

/// `--measure x1,y1,z1,x2,y2,z2` (board millimetres, y down as in KiCad), repeatable.
fn arg_measures(argv: &[String]) -> Vec<Measure> {
    let mut out = Vec::new();
    for (i, a) in argv.iter().enumerate() {
        if a != "--measure" {
            continue;
        }
        let Some(list) = argv.get(i + 1) else { continue };
        let n: Vec<f32> = list.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        if n.len() == 6 {
            out.push(Measure { a: v3(n[0], -n[1], n[2]), b: v3(n[3], -n[4], n[5]) });
        }
    }
    out
}

/// `--view`, `--zoom` and `--camera` for the commands without a window.
/// `--hide R1,C3` and `--opacity U1=0.3,J2=0.5`: component visibility for pictures made from the command line.
fn apply_component_args(v: &mut Viewer, argv: &[String]) {
    let Some(b) = v.board.clone() else { return };
    let find = |r: &str| b.footprints.iter().position(|f| f.reference.eq_ignore_ascii_case(r.trim()));
    for (i, a) in argv.iter().enumerate() {
        let Some(list) = argv.get(i + 1) else { continue };
        if a == "--hide" {
            for r in list.split(',') {
                if let Some(k) = find(r) {
                    v.hidden[k] = true;
                }
            }
        } else if a == "--opacity" {
            for item in list.split(',') {
                if let Some((r, val)) = item.split_once('=') {
                    if let (Some(k), Ok(x)) = (find(r), val.trim().parse::<f32>()) {
                        v.alpha[k] = x.clamp(0.0, 1.0);
                    }
                }
            }
        }
    }
    v.update_opacity();
}

fn apply_view_args(v: &mut Viewer, argv: &[String]) {
    apply_component_args(v, argv);
    let get = |name: &str| argv.iter().position(|a| a == name).and_then(|i| argv.get(i + 1));
    if let Some(name) = get("--view") {
        let name = name.to_ascii_lowercase();
        if let Some(p) = Preset::ALL.into_iter().find(|p| p.label().to_ascii_lowercase() == name || format!("{p:?}").to_ascii_lowercase() == name) {
            v.apply_preset(p);
        }
    }
    if let Some(z) = get("--zoom").and_then(|z| z.parse::<f32>().ok()) {
        v.cam.dist /= z.max(0.1);
    }
    if let Some(c) = get("--camera") {
        let c: Vec<f32> = c.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        if c.len() >= 5 {
            v.cam.yaw = c[0];
            v.cam.pitch = c[1];
            v.cam.dist = c[2];
            v.cam.target = v3(c[3], -c[4], v.board.as_ref().map(|b| b.thickness as f32).unwrap_or(1.6));
        }
    }
    if argv.iter().any(|a| a == "--ortho") {
        v.cam.perspective = false;
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    // Interface language: `--lang xx` for this run only, else the saved choice
    // (which by default follows the operating system).
    let lang_arg = argv.iter().position(|a| a == "--lang").and_then(|i| argv.get(i + 1)).and_then(|c| i18n::find(c));
    i18n::set_choice(match lang_arg {
        Some(i) => i18n::LangChoice::Fixed(i),
        None => i18n::load_choice(),
    });
    // `--rt auto|vulkan|dx12|metal|off`: which graphics interface hardware ray tracing uses.
    if let Some(p) = argv.iter().position(|a| a == "--rt").and_then(|i| argv.get(i + 1)) {
        hwrt::set_preference(p);
    }
    // `--mcp [board]`: the MCP server for AI agents, on standard input and output.
    if mcp::serve(&argv) {
        return;
    }
    if model_info(&argv) || part_boxes(&argv) || bench(&argv) || dump_triangles(&argv) || export(&argv) || export_sheet_cli(&argv) {
        return;
    }
    let style = arg_style(&argv);
    let cli_measures = arg_measures(&argv);
    let measure_mode = argv.iter().any(|a| a == "--measure-mode");
    let ortho = argv.iter().any(|a| a == "--ortho");
    let argv_all = argv.clone();
    let mut shot: Option<PathBuf> = None;
    let mut file: Option<PathBuf> = None;
    let mut view: Option<Preset> = None;
    let mut select: Option<String> = None;
    let mut zoom: f32 = 1.0;
    let mut camera: Option<Vec<f32>> = None;
    let mut theme = ThemeChoice::System;
    let mut profile: Option<(PathBuf, u32)> = None;
    let mut win_size = (1360.0f32, 860.0f32);
    // Sidebar sections to open (numbers 0..3), for pictures of the window.
    let mut open: Option<Vec<usize>> = None;
    let mut args = std::env::args().skip(1).peekable();
    while let Some(a) = args.next() {
        if a == "--theme" {
            theme = match args.next().unwrap_or_default().to_ascii_lowercase().as_str() {
                "light" | "chiaro" => ThemeChoice::Light,
                "dark" | "scuro" => ThemeChoice::Dark,
                _ => ThemeChoice::System,
            };
        } else if a == "--open" {
            open = args.next().map(|c| c.split(',').filter_map(|v| v.trim().parse().ok()).collect());
        } else if a == "--camera" {
            // yaw,pitch,distance,x,y (board millimetres)
            camera = args.next().map(|c| c.split(',').filter_map(|v| v.trim().parse().ok()).collect());
        } else if a == "--zoom" {
            zoom = args.next().and_then(|z| z.parse().ok()).unwrap_or(1.0);
        } else if a == "--select" {
            select = args.next();
        } else if a == "--view" {
            let v = args.next().unwrap_or_default().to_ascii_lowercase();
            view = Preset::ALL.into_iter().find(|p| p.label().to_ascii_lowercase() == v || format!("{p:?}").to_ascii_lowercase() == v);
        } else if a == "--screenshot" {
            shot = args.next().map(PathBuf::from);
        } else if let Some(v) = a.strip_prefix("--screenshot=") {
            shot = Some(PathBuf::from(v));
        } else if a == "--profile" {
            // --profile <report.txt> [frames]
            let path = PathBuf::from(args.next().unwrap_or_else(|| "profile.txt".into()));
            let mut frames = 150;
            if let Some(n) = args.peek().and_then(|n| n.parse::<u32>().ok()) {
                frames = n.clamp(10, 5000);
                args.next();
            }
            profile = Some((path, frames));
        } else if a == "--size" {
            // --size 1920x1080 (window size in logical pixels)
            if let Some((w, h)) = args.next().and_then(|s| s.split_once(['x', 'X']).map(|(w, h)| (w.trim().parse().ok(), h.trim().parse().ok()))) {
                if let (Some(w), Some(h)) = (w, h) {
                    win_size = (f32::max(w, 800.0), f32::max(h, 500.0));
                }
            }
        } else if a == "--style" || a == "--measure" || a == "--lang" || a == "--hide" || a == "--opacity" || a == "--rt" || a == "--light" || a == "--explode" || a == "--net" {
            args.next();
        } else if a == "--pathtrace" {
            // Optional sample count (used by --export).
            if args.peek().map(|n| n.parse::<u32>().is_ok()).unwrap_or(false) {
                args.next();
            }
        } else if a.starts_with("--") {
            // Other switches (--cpu, --realistic, --dnp, ...) are read where they are used.
        } else {
            file = Some(PathBuf::from(a));
        }
    }

    gpui_kit::application().with_assets(AppAssets).run(move |cx| {
        gpui_kit::init(cx);
        // Screenshots and profiles run in the background, without taking the focus.
        let shooting = shot.is_some() || profile.is_some();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(win_size.0), px(win_size.1)), cx))),
            // No system title bar: the app draws its own, with the window buttons.
            titlebar: Some(TitlebarOptions { title: Some(APP_NAME.into()), ..TitleBar::title_bar_options() }),
            focus: !shooting,
            show: true,
            inactive_frame_interval: if shooting { None } else { WindowOptions::default().inactive_frame_interval },
            window_min_size: Some(size(px(800.0), px(500.0))),
            ..TitleBar::window_options()
        };
        let (file, shot, profile) = (file.clone(), shot.clone(), profile.clone());
        gpui_kit::open_window(options, cx, move |window, cx| {
            apply_theme(theme, window, cx);
            if profile.is_some() {
                send_to_back(window);
            }
            cx.new(|_| {
            let mut v = Viewer::new(file, shot);
            v.profile = profile.map(|(path, frames)| Profile { path, frames, seen: 0, rows: Vec::new() });
            if let Some(p) = view {
                v.apply_preset(p);
            }
            v.cam.dist /= zoom.max(0.1);
            if let Some(c) = &camera {
                if c.len() >= 5 {
                    v.cam.yaw = c[0];
                    v.cam.pitch = c[1];
                    v.cam.dist = c[2];
                    v.cam.target = v3(c[3], -c[4], v.board.as_ref().map(|b| b.thickness as f32).unwrap_or(1.6));
                    v.preset = None;
                }
            }
            if let (Some(r), Some(b)) = (&select, &v.board) {
                v.selected = b.footprints.iter().position(|f| f.reference.eq_ignore_ascii_case(r));
            }
            v.theme_choice = theme;
            if let Some(o) = &open {
                v.open_sections = [0, 1, 2, 3, 4, 5, 6].map(|i| o.contains(&(i as usize)));
            }
            if let Some(s) = style {
                v.style = s;
            }
            v.measures = cli_measures.clone();
            if measure_mode {
                v.measure_mode = true;
                // A first point and a mouse position, to show how picking looks.
                if let Some(m) = v.measures.pop() {
                    v.pending = Some(m.a);
                    v.hover = Some((m.b, true));
                }
            }
            if ortho {
                v.cam.perspective = false;
            }
            v.overlay_ver += 1;
            apply_component_args(&mut v, &argv_all);
            v
            })
        })
        .detach_and_log_err(cx);
    });
}

// The standard component icons, plus the few extra ones used by measuring and drawing sheets.
gpui_kit::assets::icon_assets!(ExtraIcons, [Ruler, Printer, LayoutGrid, Magnet, Trash, Cuboid, Languages, Eye, EyeOff, Focus, Lightbulb, Cloud, LampDesk, RotateCcw, Bot, Layers, Waypoints]);

struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if let Ok(Some(bytes)) = gpui_kit::assets::Assets.load(path) {
            return Ok(Some(bytes));
        }
        ExtraIcons.load(path)
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut all = gpui_kit::assets::Assets.list(path).unwrap_or_default();
        all.extend(ExtraIcons.list(path)?);
        Ok(all)
    }
}
