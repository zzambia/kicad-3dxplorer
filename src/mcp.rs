//! The built-in MCP server (Model Context Protocol): AI agents such as Claude
//! open boards, look up components, set the view, the look and the light,
//! measure, and render pictures or drawing sheets.
//!
//! `kicad-3dxplorer --mcp [board]` speaks MCP (JSON-RPC 2.0, one message per
//! line) on standard input and output. It works on its own, without a window.
//! When an open window has **View → Let AI agents control this window** on,
//! the same tools act on that window instead, so the person sees what the
//! agent does: the window listens on 127.0.0.1 only, on a port written with a
//! random key to `mcp-window.json` in the settings folder, and every call
//! must carry that key.
//!
//! The tools work on a `Viewer`, the same state the window shows; slow work
//! (pictures, sheets) is returned as a `Job` so the window can do it away
//! from its interface thread.

use super::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

/// What a tool call gives back: text at once, or work still to do.
pub enum Outcome {
    Text(String),
    Job(Job),
}

/// Slow work, done off the window's interface thread.
pub enum Job {
    Render(RenderJob),
    Sheet { job: sheet::SheetJob, path: PathBuf },
}

pub struct RenderJob {
    scene: Arc<Scene>,
    cam: Camera,
    w: usize,
    h: usize,
    opts: render::RenderOptions,
    samples: u32,
    measures: Vec<Measure>,
    jpeg: bool,
    save_to: Option<PathBuf>,
    send_image: bool,
    /// Draw with the graphics card (Direct3D 11, Windows).
    #[allow(dead_code)]
    gpu: bool,
}

/// An MCP tool result.
fn result(content: Vec<Value>, error: bool) -> Value {
    json!({ "content": content, "isError": error })
}

fn text(t: impl Into<String>) -> Value {
    json!({ "type": "text", "text": t.into() })
}

pub fn text_result(t: impl Into<String>) -> Value {
    result(vec![text(t)], false)
}

pub fn error_result(t: impl Into<String>) -> Value {
    result(vec![text(t)], true)
}

impl Job {
    /// Do the work and give the MCP result.
    pub fn run(self) -> Value {
        match self {
            Job::Render(r) => r.run(),
            Job::Sheet { job, path } => {
                let kind = dialogs::ImageKind::of(&path).unwrap_or(dialogs::ImageKind::Pdf);
                let page = sheet::compose(&job);
                match sheet::save(page, &path, kind) {
                    Ok(()) => text_result(format!("Drawing sheet saved to {}", path.display())),
                    Err(e) => error_result(format!("Could not save the sheet: {e}")),
                }
            }
        }
    }
}

impl RenderJob {
    fn run(self) -> Value {
        let start = Instant::now();
        let (w, h) = (self.w, self.h);
        let pt = self.opts.path_trace && self.samples > 0;
        let frame = if pt { path_traced(&self.scene, &[], &self.cam, w, h, &self.opts, self.samples, Duration::from_secs(180)) } else { None };
        #[cfg(windows)]
        let frame = frame.or_else(|| if self.gpu { gpu::render(&self.scene, &[], &self.cam, w, h, &self.opts, None).ok() } else { None });
        let mut frame = frame.unwrap_or_else(|| render::render(&self.scene, &[], &self.cam, w, h, &self.opts));
        let marks = OverlayData { measures: self.measures, ..Default::default() };
        marks.draw(&mut frame.bgra, w, h, &self.cam, 1.0);
        let engine = match (frame.stats.pt_samples, frame.stats.hw_rt, frame.stats.gpu) {
            (n, true, _) if n > 0 => format!("path traced, {n} samples, ray-tracing hardware ({})", hwrt::describe().unwrap_or_default()),
            (n, false, _) if n > 0 => format!("path traced, {n} samples, Direct3D 11 compute"),
            (_, _, true) => "graphics card".to_string(),
            _ => "processor".to_string(),
        };
        let mut note = format!("Picture {w}×{h}, {engine}, {:.1} s.", start.elapsed().as_secs_f32());
        let mut content = Vec::new();
        if let Some(path) = &self.save_to {
            let kind = dialogs::ImageKind::of(path).unwrap_or(dialogs::ImageKind::Png);
            let f = render::Frame { w, h, bgra: frame.bgra.clone(), ids: Vec::new(), depth: Vec::new(), stats: frame.stats };
            match write_picture(path, kind, f) {
                Ok(()) => note += &format!(" Saved to {}.", path.display()),
                Err(e) => return error_result(format!("Could not save {}: {e}", path.display())),
            }
        }
        if self.send_image {
            match encode(&frame.bgra, w, h, self.jpeg) {
                Ok(bytes) => content.push(json!({ "type": "image", "data": base64(&bytes), "mimeType": if self.jpeg { "image/jpeg" } else { "image/png" } })),
                Err(e) => return error_result(format!("Could not encode the picture: {e}")),
            }
        }
        content.insert(0, text(note));
        result(content, false)
    }
}

/// A BGRA picture as PNG or JPEG bytes.
fn encode(bgra: &[u8], w: usize, h: usize, jpeg: bool) -> Result<Vec<u8>, String> {
    let mut rgba = bgra.to_vec();
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba).ok_or("bad picture size")?;
    let mut out = std::io::Cursor::new(Vec::new());
    if jpeg {
        let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88).encode_image(&rgb).map_err(|e| e.to_string())?;
    } else {
        img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    }
    Ok(out.into_inner())
}

fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(A[(n >> 18) as usize & 63] as char);
        s.push(A[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { A[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { A[n as usize & 63] as char } else { '=' });
    }
    s
}

// ---------------------------------------------------------------- the tools

/// The tools, with their input schemas (JSON Schema).
pub fn tools() -> Value {
    let xyz = json!({ "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 });
    let point = json!({ "description": "A component reference (its centre on its side of the board), or [x, y, z] in board millimetres (KiCad coordinates, y down; z = height above the bottom face)", "oneOf": [{ "type": "string" }, xyz] });
    json!([
        {
            "name": "open_board",
            "description": "Open a KiCad board (.kicad_pcb) or project (.kicad_pro). Without a path, opens the built-in example board (Tiny Tapeout 4+ demo board). Returns a summary of the board.",
            "inputSchema": { "type": "object", "properties": { "path": { "type": "string", "description": "Full path of the .kicad_pcb or .kicad_pro file" } } }
        },
        {
            "name": "board_info",
            "description": "Summary of the open board (title, size, thickness, layers, component counts, 3D models found or missing) and of the current view, look and light.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "list_components",
            "description": "List the board's components: reference, value, footprint, side, position (mm), rotation, mounting, not-fitted (DNP) flag and 3D model status.",
            "inputSchema": { "type": "object", "properties": {
                "filter": { "type": "string", "description": "Only components whose reference, value or footprint contains this text (case-insensitive)" },
                "side": { "type": "string", "enum": ["top", "bottom"] },
                "missing_models": { "type": "boolean", "description": "Only components whose 3D model was not found" },
                "offset": { "type": "integer", "minimum": 0 },
                "limit": { "type": "integer", "minimum": 1, "maximum": 2000, "description": "Default 200" }
            } }
        },
        {
            "name": "component_info",
            "description": "Everything known about one component: value, footprint, side, position, rotation, pads, mounting, DNP, 3D model file, visibility and opacity.",
            "inputSchema": { "type": "object", "properties": { "reference": { "type": "string" } }, "required": ["reference"] }
        },
        {
            "name": "set_view",
            "description": "Move the camera and choose the drawing style. Give a preset, or angles and distance, or a component to look at. Angles in degrees: yaw turns round the board, pitch is the height (90 = from above).",
            "inputSchema": { "type": "object", "properties": {
                "preset": { "type": "string", "enum": ["iso", "top", "bottom", "front", "back", "left", "right"] },
                "focus": { "type": "string", "description": "Centre on this component and come close" },
                "fit": { "type": "boolean", "description": "Centre the board and fit it in the picture" },
                "yaw": { "type": "number" },
                "pitch": { "type": "number", "minimum": -90, "maximum": 90 },
                "distance": { "type": "number", "exclusiveMinimum": 0, "description": "Camera distance from the target, mm" },
                "target": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 3, "description": "Point looked at: [x, y] or [x, y, z], board mm (KiCad coordinates)" },
                "zoom": { "type": "number", "exclusiveMinimum": 0, "description": "Come closer by this factor (2 = twice as close)" },
                "perspective": { "type": "boolean", "description": "false = parallel projection" },
                "style": { "type": "string", "enum": ["solid", "edges", "hidden", "wire"] }
            } }
        },
        {
            "name": "set_look",
            "description": "What the board shows and how it is drawn. Realistic look: lighting at each pixel, reflections, shadows; path tracing refines it into a physically lit picture (graphics card).",
            "inputSchema": { "type": "object", "properties": {
                "realistic": { "type": "boolean" },
                "path_tracing": { "type": "boolean" },
                "components": { "type": "boolean" },
                "smd": { "type": "boolean" },
                "through_hole": { "type": "boolean" },
                "models": { "type": "boolean", "description": "3D models (STEP/VRML); false = simple blocks" },
                "dnp": { "type": "boolean", "description": "Also show parts marked do-not-populate" },
                "solder": { "type": "boolean", "description": "Solder joints on the pads" },
                "silkscreen": { "type": "boolean" },
                "solder_mask": { "type": "boolean" },
                "copper": { "type": "boolean" },
                "mask_color": { "type": "string", "enum": ["green", "red", "blue", "black", "white", "purple"] },
                "axes": { "type": "boolean" },
                "background": { "type": "string", "enum": ["auto", "light", "dark"] }
            } }
        },
        {
            "name": "set_light",
            "description": "The light of the realistic look and path tracing (turns the realistic look on). Azimuth: direction round the board in degrees from +x towards +y (KiCad y up on screen); elevation: height above the board, 90 = overhead.",
            "inputSchema": { "type": "object", "properties": {
                "kind": { "type": "string", "enum": ["studio", "sun", "softbox", "overcast"] },
                "strength": { "type": "number", "minimum": 0, "maximum": 2, "description": "1 = normal" },
                "azimuth": { "type": "number" },
                "elevation": { "type": "number", "minimum": 2, "maximum": 90 },
                "reset": { "type": "boolean", "description": "Back to the usual studio light first" }
            } }
        },
        {
            "name": "set_components",
            "description": "Show, hide, fade, isolate or select components.",
            "inputSchema": { "type": "object", "properties": {
                "show_all": { "type": "boolean" },
                "hide_all": { "type": "boolean" },
                "hide": { "type": "array", "items": { "type": "string" } },
                "show": { "type": "array", "items": { "type": "string" } },
                "isolate": { "type": "string", "description": "Show only this component" },
                "opacity": { "type": "object", "additionalProperties": { "type": "number", "minimum": 0, "maximum": 1 }, "description": "Reference → opacity (0 invisible, 1 solid)" },
                "select": { "type": "string", "description": "Highlight this component; empty text clears the selection" }
            } }
        },
        {
            "name": "list_nets",
            "description": "The board's nets (electrical connections) with their pad counts, vias, track length and copper layers.",
            "inputSchema": { "type": "object", "properties": {
                "filter": { "type": "string", "description": "Only nets whose name contains this text (case-insensitive)" },
                "limit": { "type": "integer", "minimum": 1, "maximum": 5000, "description": "Default 300" }
            } }
        },
        {
            "name": "highlight_net",
            "description": "Highlight one net on every copper layer (tracks, pads, vias, zones), by name; an empty name stops highlighting. Returns facts about the net.",
            "inputSchema": { "type": "object", "properties": { "net": { "type": "string" } }, "required": ["net"] }
        },
        {
            "name": "set_layer_stack",
            "description": "Show the board as its layer stack (copper, insulating layers, solder mask, silkscreen, to scale), pull the layers apart, and change each layer's visibility, opacity and colour, or show one layer alone. Returns the stack, top to bottom.",
            "inputSchema": { "type": "object", "properties": {
                "show": { "type": "boolean", "description": "true: layer stack; false: the ordinary board" },
                "explode": { "type": "number", "minimum": 0, "maximum": 1, "description": "How far apart the layers are (0 = together)" },
                "layer": { "type": "string", "description": "Layer to change (e.g. F.Cu, In1.Cu, dielectric 2, F.Mask)" },
                "visible": { "type": "boolean" },
                "opacity": { "type": "number", "minimum": 0, "maximum": 1 },
                "color": { "type": "string", "description": "#rrggbb" },
                "solo": { "type": "boolean", "description": "Show only `layer` (false: show the others again)" },
                "show_all": { "type": "boolean", "description": "Make every layer visible again" }
            } }
        },
        {
            "name": "measure",
            "description": "Distance between two points or components, with ΔX, ΔY, ΔZ. Kept as a measurement drawn on the view unless keep is false.",
            "inputSchema": { "type": "object", "properties": { "from": point, "to": point, "keep": { "type": "boolean" } }, "required": ["from", "to"] }
        },
        {
            "name": "clear_measurements",
            "description": "Remove all measurements from the view.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "render_view",
            "description": "A picture of the current view (with measurements and the selection highlight). With path tracing on, it is refined to the given number of samples. Returns the image, and can also save it.",
            "inputSchema": { "type": "object", "properties": {
                "width": { "type": "integer", "minimum": 64, "maximum": 4096, "description": "Default 1280" },
                "height": { "type": "integer", "minimum": 64, "maximum": 4096, "description": "Default 800" },
                "samples": { "type": "integer", "minimum": 1, "maximum": 4096, "description": "Path-traced samples (default 256; only with path tracing on)" },
                "format": { "type": "string", "enum": ["jpeg", "png"], "description": "Of the returned image (default jpeg)" },
                "save_to": { "type": "string", "description": "Also save to this .png or .jpg file" },
                "return_image": { "type": "boolean", "description": "Default true" }
            } }
        },
        {
            "name": "export_sheet",
            "description": "Save an A4 drawing sheet with a title block: four dimensioned views to scale, or the current view.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string", "description": ".pdf, .png or .jpg file" },
                "layout": { "type": "string", "enum": ["four", "current"] },
                "style": { "type": "string", "enum": ["solid", "edges", "hidden", "wire"] }
            }, "required": ["path"] }
        }
    ])
}

fn arg_str<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a.get(k).and_then(|v| v.as_str())
}
fn arg_bool(a: &Value, k: &str) -> Option<bool> {
    a.get(k).and_then(|v| v.as_bool())
}
fn arg_f32(a: &Value, k: &str) -> Option<f32> {
    a.get(k).and_then(|v| v.as_f64()).map(|v| v as f32)
}
fn arg_usize(a: &Value, k: &str) -> Option<usize> {
    a.get(k).and_then(|v| v.as_u64()).map(|v| v as usize)
}

fn style_of(s: &str) -> Option<RenderStyle> {
    match s {
        "solid" => Some(RenderStyle::Solid),
        "edges" => Some(RenderStyle::SolidEdges),
        "hidden" => Some(RenderStyle::HiddenLine),
        "wire" | "wireframe" => Some(RenderStyle::Wireframe),
        _ => None,
    }
}

fn style_name(s: RenderStyle) -> &'static str {
    match s {
        RenderStyle::Solid => "solid",
        RenderStyle::SolidEdges => "solid with edges",
        RenderStyle::HiddenLine => "hidden lines",
        RenderStyle::Wireframe => "wireframe",
    }
}

fn light_name(l: render::LightSource) -> &'static str {
    match l {
        render::LightSource::Studio => "studio",
        render::LightSource::Sun => "sun",
        render::LightSource::Softbox => "softbox",
        render::LightSource::Overcast => "overcast",
    }
}

fn board(v: &Viewer) -> Result<&Board, String> {
    v.board.as_deref().ok_or_else(|| "No board is open: use open_board".to_string())
}

/// The footprint with this reference (case-insensitive).
fn find(v: &Viewer, r: &str) -> Result<usize, String> {
    let b = board(v)?;
    b.footprints.iter().position(|f| f.reference.eq_ignore_ascii_case(r.trim())).ok_or_else(|| format!("No component {r} on this board"))
}

/// A point from a reference or [x, y, z] (board mm, KiCad y down), in scene coordinates.
fn point(v: &Viewer, p: &Value) -> Result<V3, String> {
    if let Some(r) = p.as_str() {
        let b = board(v)?;
        let fp = &b.footprints[find(v, r)?];
        let z = if fp.back { 0.0 } else { b.thickness as f32 };
        return Ok(v3(fp.pos.0 as f32, -fp.pos.1 as f32, z));
    }
    let n: Vec<f32> = p.as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect()).unwrap_or_default();
    match n.as_slice() {
        [x, y, z] => Ok(v3(*x, -*y, *z)),
        [x, y] => Ok(v3(*x, -*y, board(v).map(|b| b.thickness as f32).unwrap_or(1.6))),
        _ => Err("A point is a component reference or [x, y, z] in millimetres".into()),
    }
}

fn model_text(v: &Viewer, i: usize) -> String {
    match v.info.as_ref().and_then(|inf| inf.status.get(i)) {
        Some(ModelStatus::Loaded(p)) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        Some(ModelStatus::Missing) => "missing (block shown)".into(),
        Some(ModelStatus::Box) => "none (block shown)".into(),
        _ => "none".into(),
    }
}

fn summary(v: &Viewer, live: bool) -> Result<String, String> {
    let b = board(v)?;
    let comps: Vec<&pcb::Footprint> = v.comp_order.iter().map(|&i| &b.footprints[i]).collect();
    let tht = comps.iter().filter(|f| f.through_hole).count();
    let dnp = comps.iter().filter(|f| f.dnp).count();
    let back = comps.iter().filter(|f| f.back).count();
    let missing = v.info.as_ref().map(|i| i.status.iter().filter(|s| matches!(s, ModelStatus::Missing)).count()).unwrap_or(0);
    let loaded = v.info.as_ref().map(|i| i.models_loaded).unwrap_or(0);
    let tris = v.info.as_ref().map(|i| i.triangles).unwrap_or(0);
    let c = &v.cam;
    let t = c.target;
    let mut out = String::new();
    out += &format!("Board: {}\n", b.name);
    if let Some(p) = &b.path {
        out += &format!("File: {}\n", p.display());
    }
    for (k, val) in [("Title", &b.title), ("Revision", &b.rev), ("Date", &b.date), ("Company", &b.company)] {
        if !val.trim().is_empty() {
            out += &format!("{k}: {}\n", val.trim());
        }
    }
    out += &format!(
        "Size: {:.2} × {:.2} mm, thickness {:.2} mm, {} copper layers{}\n",
        b.bbox.w(),
        b.bbox.h(),
        b.thickness,
        b.copper_layers,
        if b.outline_estimated { " (outline estimated)" } else { "" }
    );
    out += &format!("Outline from ({:.2}, {:.2}) to ({:.2}, {:.2}) mm (KiCad coordinates)\n", b.bbox.min.0, b.bbox.min.1, b.bbox.max.0, b.bbox.max.1);
    out += &format!(
        "Components: {} ({} SMD, {} through-hole; {} on the bottom; {} not fitted/DNP), {} vias, {} tracks\n",
        comps.len(),
        comps.len() - tht,
        tht,
        back,
        dnp,
        b.vias.len(),
        b.track_count
    );
    out += &format!("3D: {tris} triangles, {loaded} models loaded, {missing} models missing\n");
    out += &format!(
        "View: yaw {:.0}°, pitch {:.0}°, distance {:.0} mm, target ({:.2}, {:.2}, {:.2}) mm, {}, {}\n",
        c.yaw,
        c.pitch,
        c.dist,
        t.x,
        -t.y,
        t.z,
        if c.perspective { "perspective" } else { "parallel" },
        style_name(v.style)
    );
    let l = v.light;
    out += &format!(
        "Look: realistic {}, path tracing {}, solder joints {}, DNP parts {}; light {} {:.0}% from {:.0}° at {:.0}°\n",
        on(v.realistic),
        on(v.realistic && v.pathtrace),
        on(v.sopts.solder),
        on(v.sopts.dnp),
        light_name(l.source),
        l.intensity * 100.0,
        l.azimuth,
        l.elevation
    );
    if !v.measures.is_empty() {
        out += &format!("Measurements on the view: {}\n", v.measures.len());
    }
    if let Some(i) = v.selected {
        out += &format!("Selected: {}\n", b.footprints[i].reference);
    }
    out += if live { "Connected to the open KiCad 3Dxplorer window.\n" } else { "Working without a window (no KiCad 3Dxplorer window lets agents control it).\n" };
    Ok(out)
}

fn on(x: bool) -> &'static str {
    if x {
        "on"
    } else {
        "off"
    }
}

/// Run one tool on a viewer. `dark`: the 3D background is dark; `live`: the
/// viewer is the open window.
pub fn call(v: &mut Viewer, name: &str, a: &Value, dark: bool, live: bool) -> Result<Outcome, String> {
    let a = if a.is_object() { a.clone() } else { json!({}) };
    match name {
        "open_board" => {
            v.error = None;
            match arg_str(&a, "path").filter(|p| !p.trim().is_empty()) {
                Some(p) => v.load_path(PathBuf::from(p)),
                None => v.load_sample(),
            }
            if let Some(e) = v.error.clone() {
                return Err(e);
            }
            Ok(Outcome::Text(summary(v, live)?))
        }
        "board_info" => Ok(Outcome::Text(summary(v, live)?)),
        "list_components" => {
            let b = board(v)?;
            let q = arg_str(&a, "filter").unwrap_or("").to_lowercase();
            let side = arg_str(&a, "side");
            let missing = arg_bool(&a, "missing_models").unwrap_or(false);
            let (offset, limit) = (arg_usize(&a, "offset").unwrap_or(0), arg_usize(&a, "limit").unwrap_or(200).clamp(1, 2000));
            let rows: Vec<usize> = v
                .comp_order
                .iter()
                .copied()
                .filter(|&i| {
                    let f = &b.footprints[i];
                    (q.is_empty() || f.reference.to_lowercase().contains(&q) || f.value.to_lowercase().contains(&q) || f.lib.to_lowercase().contains(&q))
                        && side.map(|s| (s == "bottom") == f.back).unwrap_or(true)
                        && (!missing || matches!(v.info.as_ref().and_then(|inf| inf.status.get(i)), Some(ModelStatus::Missing)))
                })
                .collect();
            let mut out = format!("{} components match", rows.len());
            if offset > 0 || rows.len() > offset + limit {
                out += &format!(", showing {}–{}", offset + 1, (offset + limit).min(rows.len()));
            }
            out += ".\nreference | value | footprint | side | x, y (mm) | rotation | mounting | 3D model\n";
            for &i in rows.iter().skip(offset).take(limit) {
                let f = &b.footprints[i];
                out += &format!(
                    "{} | {} | {} | {} | {:.3}, {:.3} | {:.1}° | {}{} | {}\n",
                    f.reference,
                    f.value,
                    f.lib,
                    if f.back { "bottom" } else { "top" },
                    f.pos.0,
                    f.pos.1,
                    f.angle,
                    if f.through_hole { "THT" } else { "SMD" },
                    if f.dnp { ", DNP" } else { "" },
                    model_text(v, i)
                );
            }
            Ok(Outcome::Text(out))
        }
        "component_info" => {
            let i = find(v, arg_str(&a, "reference").ok_or("reference is required")?)?;
            let b = board(v)?;
            let f = &b.footprints[i];
            let mut out = format!("{}\nValue: {}\nFootprint: {}\n", f.reference, f.value, f.lib);
            out += &format!("Side: {}\nPosition: {:.3}, {:.3} mm\nRotation: {:.1}°\n", if f.back { "bottom" } else { "top" }, f.pos.0, f.pos.1, f.angle);
            out += &format!("Pads: {}\nMounting: {}\nNot fitted (DNP): {}\n", f.pads.len(), if f.through_hole { "through-hole" } else { "surface mount (SMD)" }, if f.dnp { "yes" } else { "no" });
            if let Some((p0, p1)) = f.body {
                out += &format!("Body outline: ({:.2}, {:.2}) to ({:.2}, {:.2}) mm (footprint coordinates)\n", p0.0, p0.1, p1.0, p1.1);
            }
            match v.info.as_ref().and_then(|inf| inf.status.get(i)) {
                Some(ModelStatus::Loaded(p)) => out += &format!("3D model: {}\n", p.display()),
                _ => out += &format!("3D model: {}\n", model_text(v, i)),
            }
            for m in &f.models {
                out += &format!("Model path in the board: {}\n", m.path);
            }
            let hidden = v.hidden.get(i).copied().unwrap_or(false);
            out += &format!("Shown: {}, opacity {:.0}%\n", if hidden { "no" } else { "yes" }, v.alpha.get(i).copied().unwrap_or(1.0) * 100.0);
            Ok(Outcome::Text(out))
        }
        "set_view" => {
            board(v)?;
            if let Some(p) = arg_str(&a, "preset") {
                let p = Preset::ALL.into_iter().find(|x| format!("{x:?}").eq_ignore_ascii_case(p)).ok_or_else(|| format!("Unknown preset {p}"))?;
                v.apply_preset(p);
            }
            if arg_bool(&a, "fit") == Some(true) {
                v.cam.target = v.scene.center;
                v.cam.dist = v.fit_distance();
            }
            if let Some(r) = arg_str(&a, "focus") {
                let p = point(v, &json!(r))?;
                v.cam.target = p;
                v.cam.dist = (v.fit_distance() * 0.35).max(8.0);
                v.preset = None;
            }
            if let Some(y) = arg_f32(&a, "yaw") {
                v.cam.yaw = y;
                v.preset = None;
            }
            if let Some(p) = arg_f32(&a, "pitch") {
                v.cam.pitch = p.clamp(-90.0, 90.0);
                v.preset = None;
            }
            if let Some(d) = arg_f32(&a, "distance").filter(|d| *d > 0.0) {
                v.cam.dist = d;
            }
            if let Some(t) = a.get("target") {
                v.cam.target = point(v, t)?;
                v.preset = None;
            }
            if let Some(z) = arg_f32(&a, "zoom").filter(|z| *z > 0.0) {
                v.cam.dist /= z;
            }
            if let Some(p) = arg_bool(&a, "perspective") {
                v.cam.perspective = p;
            }
            if let Some(st) = arg_str(&a, "style") {
                v.style = style_of(st).ok_or_else(|| format!("Unknown style {st}"))?;
            }
            let c = &v.cam;
            Ok(Outcome::Text(format!(
                "View: yaw {:.0}°, pitch {:.0}°, distance {:.1} mm, target ({:.2}, {:.2}, {:.2}) mm, {}, {}",
                c.yaw,
                c.pitch,
                c.dist,
                c.target.x,
                -c.target.y,
                c.target.z,
                if c.perspective { "perspective" } else { "parallel" },
                style_name(v.style)
            )))
        }
        "set_look" => {
            let (mut scene, mut textures) = (false, false);
            if let Some(x) = arg_bool(&a, "realistic") {
                v.realistic = x;
            }
            if let Some(x) = arg_bool(&a, "path_tracing") {
                v.pathtrace = x;
                if x {
                    v.realistic = true;
                }
            }
            for (k, slot) in [("components", &mut v.sopts.components), ("smd", &mut v.sopts.smd), ("through_hole", &mut v.sopts.tht), ("models", &mut v.sopts.models), ("dnp", &mut v.sopts.dnp), ("solder", &mut v.sopts.solder)] {
                if let Some(x) = arg_bool(&a, k) {
                    scene |= *slot != x;
                    *slot = x;
                }
            }
            for (k, slot) in [("silkscreen", &mut v.look.silk), ("solder_mask", &mut v.look.mask), ("copper", &mut v.look.copper)] {
                if let Some(x) = arg_bool(&a, k) {
                    textures |= *slot != x;
                    *slot = x;
                }
            }
            if let Some(c) = arg_str(&a, "mask_color") {
                let m = MaskColor::ALL.into_iter().find(|m| format!("{m:?}").eq_ignore_ascii_case(c)).ok_or_else(|| format!("Unknown mask colour {c}"))?;
                textures |= v.look.mask_color != m;
                v.look.mask_color = m;
            }
            if let Some(x) = arg_bool(&a, "axes") {
                v.axes = x;
            }
            if let Some(bg) = arg_str(&a, "background") {
                v.bg3d = match bg {
                    "light" => Bg3D::Light,
                    "dark" => Bg3D::Dark,
                    _ => Bg3D::Auto,
                };
            }
            if textures {
                v.rebuild_textures();
            } else if scene {
                v.rebuild_scene();
            }
            let note = if v.realistic && !(v.gpu || v.hw_rt) { " (the realistic look needs the graphics card, which is not in use)" } else { "" };
            Ok(Outcome::Text(format!(
                "Look: realistic {}, path tracing {}, components {}, 3D models {}, solder joints {}, DNP parts {}, silkscreen {}, solder mask {} ({:?}), copper {}, axes {}{note}",
                on(v.realistic),
                on(v.realistic && v.pathtrace),
                on(v.sopts.components),
                on(v.sopts.models),
                on(v.sopts.solder),
                on(v.sopts.dnp),
                on(v.look.silk),
                on(v.look.mask),
                v.look.mask_color,
                on(v.look.copper),
                on(v.axes)
            )))
        }
        "set_light" => {
            let mut l = if arg_bool(&a, "reset") == Some(true) { render::Lighting::default() } else { v.light };
            if let Some(k) = arg_str(&a, "kind") {
                l.source = render::LightSource::parse(k).ok_or_else(|| format!("Unknown light {k}"))?;
            }
            if let Some(x) = arg_f32(&a, "strength") {
                l.intensity = x.clamp(0.0, 2.0);
            }
            if let Some(x) = arg_f32(&a, "azimuth") {
                l.azimuth = x.rem_euclid(360.0);
            }
            if let Some(x) = arg_f32(&a, "elevation") {
                l.elevation = x.clamp(2.0, 90.0);
            }
            if l.intensity != v.light.intensity {
                // The panel's slider is made again with the new strength.
                v.light_slider = None;
            }
            v.light = l;
            if !v.realistic {
                v.realistic = true;
                if !cfg!(windows) {
                    v.pathtrace = true;
                }
            }
            Ok(Outcome::Text(format!("Light: {} at {:.0}%, from {:.0}° at {:.0}° above the board", light_name(l.source), l.intensity * 100.0, l.azimuth, l.elevation)))
        }
        "set_components" => {
            board(v)?;
            let mut done = Vec::new();
            if arg_bool(&a, "show_all") == Some(true) {
                v.alpha.iter_mut().for_each(|x| *x = 1.0);
                v.set_all_hidden(false);
                done.push("all shown".to_string());
            }
            if arg_bool(&a, "hide_all") == Some(true) {
                v.set_all_hidden(true);
                done.push("all hidden".to_string());
            }
            let list = |k: &str| -> Vec<String> { a.get(k).and_then(|x| x.as_array()).map(|x| x.iter().filter_map(|r| r.as_str().map(String::from)).collect()).unwrap_or_default() };
            for r in list("hide") {
                let i = find(v, &r)?;
                v.hidden[i] = true;
                done.push(format!("{r} hidden"));
            }
            for r in list("show") {
                let i = find(v, &r)?;
                v.hidden[i] = false;
                if v.alpha[i] <= 0.005 {
                    v.alpha[i] = 1.0;
                }
                done.push(format!("{r} shown"));
            }
            if let Some(o) = a.get("opacity").and_then(|o| o.as_object()) {
                for (r, x) in o {
                    let i = find(v, r)?;
                    let x = x.as_f64().unwrap_or(1.0).clamp(0.0, 1.0) as f32;
                    v.alpha[i] = x;
                    v.hidden[i] = false;
                    done.push(format!("{r} at {:.0}%", x * 100.0));
                }
            }
            v.slider_for = None;
            v.update_opacity();
            if let Some(r) = arg_str(&a, "isolate") {
                let i = find(v, r)?;
                v.isolate(i);
                done.push(format!("only {r} shown"));
            }
            if let Some(r) = arg_str(&a, "select") {
                if r.trim().is_empty() {
                    v.selected = None;
                    done.push("selection cleared".into());
                } else {
                    v.selected = Some(find(v, r)?);
                    done.push(format!("{r} selected"));
                }
            }
            let hidden = v.hidden.iter().filter(|&&h| h).count();
            let faded = v.alpha.iter().zip(&v.hidden).filter(|(&x, &h)| !h && x < 0.995).count();
            Ok(Outcome::Text(format!("{}. Now {hidden} hidden, {faded} see-through.", if done.is_empty() { "Nothing changed".to_string() } else { done.join(", ") })))
        }
        "list_nets" => {
            let b = board(v)?;
            let q = arg_str(&a, "filter").unwrap_or("").to_lowercase();
            let limit = arg_usize(&a, "limit").unwrap_or(300).clamp(1, 5000);
            let rows: Vec<(u32, usize)> = v.net_order.iter().copied().filter(|(n, _)| q.is_empty() || b.nets[*n as usize].to_lowercase().contains(&q)).collect();
            let mut out = format!("{} nets match.\nnet | pads | vias | track mm | layers\n", rows.len());
            for (n, _) in rows.iter().take(limit) {
                let i = stack::net_info(b, *n);
                out += &format!("{} | {} | {} | {:.1} | {}\n", b.nets[*n as usize], i.pads, i.vias, i.length, i.layers.join(", "));
            }
            Ok(Outcome::Text(out))
        }
        "highlight_net" => {
            let b = board(v)?.clone();
            let name = arg_str(&a, "net").unwrap_or("").trim().to_string();
            if name.is_empty() {
                v.set_net(None);
                return Ok(Outcome::Text("No net highlighted.".into()));
            }
            let n = b.nets.iter().position(|x| x.eq_ignore_ascii_case(&name)).filter(|&i| i > 0).ok_or_else(|| format!("No net {name} on this board (see list_nets)"))? as u32;
            v.set_net(Some(n));
            let i = stack::net_info(&b, n);
            Ok(Outcome::Text(format!("Highlighted {}: {} pads, {} vias, {:.1} mm of track, layers {}", b.nets[n as usize], i.pads, i.vias, i.length, i.layers.join(", "))))
        }
        "set_layer_stack" => {
            let b = board(v)?.clone();
            if let Some(x) = arg_bool(&a, "show") {
                v.set_stack(x);
            }
            if let Some(x) = arg_f32(&a, "explode") {
                v.explode = x.clamp(0.0, 1.0);
                v.explode_slider = None;
                v.rebuild_scene();
            }
            if arg_bool(&a, "show_all") == Some(true) {
                v.layer_solo = false;
                v.layer_looks.iter_mut().for_each(|l| l.visible = true);
                v.update_opacity();
            }
            if let Some(name) = arg_str(&a, "layer") {
                let i = b.stackup.iter().position(|l| l.name.eq_ignore_ascii_case(name) || l.label.eq_ignore_ascii_case(name)).ok_or_else(|| format!("No layer {name} in the stack"))?;
                v.select_layer(Some(i));
                if let Some(x) = arg_bool(&a, "solo") {
                    v.layer_solo = x;
                    v.update_opacity();
                }
                let color = match arg_str(&a, "color") {
                    Some(c) => {
                        let h = c.trim().trim_start_matches('#');
                        let x = u32::from_str_radix(h, 16).map_err(|_| format!("Colour {c} is not #rrggbb"))?;
                        Some([(x >> 16 & 255) as f32 / 255.0, (x >> 8 & 255) as f32 / 255.0, (x & 255) as f32 / 255.0])
                    }
                    None => None,
                };
                let (vis, op) = (arg_bool(&a, "visible"), arg_f32(&a, "opacity"));
                v.set_layer_look(i, |l| {
                    if let Some(x) = vis {
                        l.visible = x;
                    }
                    if let Some(x) = op {
                        l.opacity = x.clamp(0.0, 1.0);
                    }
                    if let Some(c) = color {
                        l.color = c;
                    }
                });
                v.layer_slider_for = None;
            }
            let mut out = format!("Layer stack {}, explode {:.0}%{}\n", if v.stack_on { "shown" } else { "off (ordinary board)" }, v.explode * 100.0, if v.layer_solo { ", one layer alone" } else { "" });
            for (i, (l, look)) in b.stackup.iter().zip(&v.layer_looks).enumerate() {
                let shown = look.visible && (!v.layer_solo || v.layer_sel == Some(i));
                let c = look.color.map(|x| (x.clamp(0.0, 1.0) * 255.0) as u32);
                out += &format!(
                    "{}{} | {:?} | {:.3} mm | {} | opacity {:.0}% | #{:02x}{:02x}{:02x}{}\n",
                    l.name,
                    if l.label.is_empty() { String::new() } else { format!(" ({})", l.label) },
                    l.kind,
                    l.thickness,
                    if shown { "shown" } else { "hidden" },
                    look.opacity * 100.0,
                    c[0],
                    c[1],
                    c[2],
                    if l.material.is_empty() { String::new() } else { format!(" | {}", l.material) }
                );
            }
            Ok(Outcome::Text(out))
        }
        "measure" => {
            let p = point(v, a.get("from").ok_or("from is required")?)?;
            let q = point(v, a.get("to").ok_or("to is required")?)?;
            let d = q - p;
            let dist = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
            if arg_bool(&a, "keep").unwrap_or(true) {
                v.measures.push(Measure { a: p, b: q });
                v.overlay_ver += 1;
            }
            Ok(Outcome::Text(format!("Distance {dist:.3} mm (ΔX {:.3}, ΔY {:.3}, ΔZ {:.3} mm, KiCad coordinates)", d.x, -d.y, d.z)))
        }
        "clear_measurements" => {
            let n = v.measures.len();
            v.clear_measures();
            Ok(Outcome::Text(format!("{n} measurements removed")))
        }
        "render_view" => {
            board(v)?;
            let (w, h) = (arg_usize(&a, "width").unwrap_or(1280).clamp(64, 4096), arg_usize(&a, "height").unwrap_or(800).clamp(64, 4096));
            let mut opts = screen_options(v.style, dark, 3, 1.0);
            opts.highlight = v.selected.map(|i| i as u32 + 1);
            opts.axes = v.axes;
            opts.opacity = Some(v.opacity.clone());
            opts.realistic = (v.gpu || v.hw_rt) && v.realistic;
            opts.path_trace = opts.realistic && v.pathtrace;
            opts.light = v.light;
            let jpeg = arg_str(&a, "format") != Some("png");
            Ok(Outcome::Job(Job::Render(RenderJob {
                scene: v.scene.clone(),
                cam: v.cam,
                w,
                h,
                opts,
                samples: arg_usize(&a, "samples").unwrap_or(PT_TARGET as usize).clamp(1, 4096) as u32,
                measures: v.measures.clone(),
                jpeg,
                save_to: arg_str(&a, "save_to").map(PathBuf::from),
                send_image: arg_bool(&a, "return_image").unwrap_or(true),
                gpu: v.gpu,
            })))
        }
        "export_sheet" => {
            board(v)?;
            let path = PathBuf::from(arg_str(&a, "path").ok_or("path is required")?);
            if dialogs::ImageKind::of(&path).is_none() {
                return Err("The sheet is saved as .pdf, .png or .jpg".into());
            }
            let layout = if arg_str(&a, "layout") == Some("current") { SheetLayout::CurrentView } else { SheetLayout::FourViews };
            let style = match arg_str(&a, "style") {
                Some(st) => style_of(st).ok_or_else(|| format!("Unknown style {st}"))?,
                None => v.style,
            };
            let job = sheet::SheetJob {
                scene: v.scene.clone(),
                details: Vec::new(),
                opacity: Some(v.opacity.clone()),
                cam: v.cam,
                layout,
                style,
                measures: v.measures.clone(),
                highlight: v.selected.map(|i| i as u32 + 1),
                info: sheet_info(v.board.as_deref()),
            };
            Ok(Outcome::Job(Job::Sheet { job, path }))
        }
        _ => Err(format!("Unknown tool {name}")),
    }
}

// ---------------------------------------------------------------- the open window

/// Where the open window says it listens (port, key, process).
fn window_file() -> Option<PathBuf> {
    i18n::settings_dir().map(|d| d.join("mcp-window.json"))
}

fn random_key() -> String {
    use std::hash::{BuildHasher, Hasher};
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    (0..2u64)
        .map(|i| {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(nanos ^ i ^ (std::process::id() as u64) << 32);
            format!("{:016x}", h.finish())
        })
        .collect()
}

/// A call from an agent, waiting for the window.
struct LiveCall {
    name: String,
    args: Value,
    reply: mpsc::Sender<Value>,
}

/// The open window's link for agents: stops, and removes its file, when dropped.
pub struct Live {
    stop: Arc<AtomicBool>,
    file: Option<PathBuf>,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(f) = &self.file {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// Let agents control this window: listen on 127.0.0.1 and run their calls
/// on the viewer.
pub fn start_live(cx: &mut Context<Viewer>) -> Result<Live, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let key = random_key();
    let file = window_file().ok_or("no settings folder")?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&file, json!({ "port": port, "key": key, "pid": std::process::id() }).to_string()).map_err(|e| e.to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel::<LiveCall>();
    {
        let stop = stop.clone();
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let (tx, key) = (tx.clone(), key.clone());
                        std::thread::spawn(move || serve_connection(stream, &key, tx));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(40)),
                    Err(_) => std::thread::sleep(Duration::from_millis(200)),
                }
            }
        });
    }
    let stop2 = stop.clone();
    cx.spawn(async move |this, cx| loop {
        cx.background_executor().timer(Duration::from_millis(30)).await;
        if stop2.load(Ordering::SeqCst) {
            return;
        }
        while let Ok(c) = rx.try_recv() {
            let out = this.update(cx, |v, cx| {
                let dark = v.bg_dark(cx);
                let out = call(v, &c.name, &c.args, dark, true);
                v.notify_user(t!("notice-mcp", tool = c.name.clone()), cx);
                cx.notify();
                out
            });
            match out {
                Err(_) => return,
                Ok(Ok(Outcome::Text(t))) => {
                    let _ = c.reply.send(text_result(t));
                }
                Ok(Ok(Outcome::Job(j))) => {
                    std::thread::spawn(move || {
                        let _ = c.reply.send(j.run());
                    });
                }
                Ok(Err(e)) => {
                    let _ = c.reply.send(error_result(e));
                }
            }
        }
    })
    .detach();
    Ok(Live { stop, file: Some(file) })
}

/// One agent call over the window's socket: a line of JSON in, one out.
fn serve_connection(stream: TcpStream, key: &str, tx: mpsc::Sender<LiveCall>) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let req: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
    let given = req.get("key").and_then(|k| k.as_str()).unwrap_or("");
    // Compare every character, so the time taken says nothing about the key.
    let ok = given.len() == key.len() && given.bytes().zip(key.bytes()).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0;
    let reply = if !ok {
        error_result("Wrong key")
    } else {
        let (rtx, rrx) = mpsc::channel();
        let name = req.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
        let args = req.get("arguments").cloned().unwrap_or(json!({}));
        if tx.send(LiveCall { name, args, reply: rtx }).is_err() {
            error_result("The window is closing")
        } else {
            rrx.recv_timeout(Duration::from_secs(600)).unwrap_or_else(|_| error_result("The window did not answer"))
        }
    };
    let mut stream = stream;
    let _ = writeln!(stream, "{reply}");
}

/// Send a call to the open window, if one lets agents control it.
fn call_window(name: &str, args: &Value) -> Option<Value> {
    let file = window_file()?;
    let info: Value = serde_json::from_str(&std::fs::read_to_string(&file).ok()?).ok()?;
    let port = info.get("port")?.as_u64()? as u16;
    let key = info.get("key")?.as_str()?;
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = match TcpStream::connect_timeout(&addr, Duration::from_millis(400)) {
        Ok(s) => s,
        Err(_) => {
            // Nobody listens: the window closed without tidying up.
            let _ = std::fs::remove_file(&file);
            return None;
        }
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(600)));
    writeln!(stream, "{}", json!({ "key": key, "name": name, "arguments": args })).ok()?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}

// ---------------------------------------------------------------- the stdio server

const PROTOCOLS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "KiCad 3Dxplorer shows KiCad printed circuit boards in 3D. Start with board_info (or open_board), \
list_components to find parts, set_view/set_look/set_light/set_components to arrange the view, measure for distances, \
render_view to see the result and export_sheet for an A4 drawing. Coordinates are KiCad board millimetres (y down). \
If a KiCad 3Dxplorer window has 'Let AI agents control this window' on, the tools act on that window.";

/// `--mcp [board]`: serve MCP on standard input and output until it closes.
pub fn serve(argv: &[String]) -> bool {
    let Some(i) = argv.iter().position(|a| a == "--mcp") else { return false };
    let first = argv.get(i + 1).filter(|b| !b.starts_with("--")).map(PathBuf::from);
    let mut viewer: Option<Viewer> = None;
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(&line) {
            Ok(m) => m,
            Err(e) => {
                let _ = writeln!(stdout, "{}", json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": format!("Parse error: {e}") } }));
                let _ = stdout.flush();
                continue;
            }
        };
        let Some(id) = msg.get("id").cloned() else { continue }; // a notification
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let answer: Result<Value, (i64, String)> = match method {
            "initialize" => {
                let asked = params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or("");
                let version = if PROTOCOLS.contains(&asked) { asked } else { PROTOCOLS[0] };
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "kicad-3dxplorer", "title": APP_NAME, "version": env!("CARGO_PKG_VERSION") },
                    "instructions": INSTRUCTIONS
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => {
                let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                Ok(match call_window(&name, &args) {
                    Some(r) => r,
                    None => {
                        let v = viewer.get_or_insert_with(|| Viewer::new(first.clone(), None));
                        match call(v, &name, &args, false, false) {
                            Ok(Outcome::Text(t)) => text_result(t),
                            Ok(Outcome::Job(j)) => j.run(),
                            Err(e) => error_result(e),
                        }
                    }
                })
            }
            "resources/list" => Ok(json!({ "resources": [] })),
            "prompts/list" => Ok(json!({ "prompts": [] })),
            _ => Err((-32601, format!("Method not found: {method}"))),
        };
        let reply = match answer {
            Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
            Err((code, message)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
        };
        let _ = writeln!(stdout, "{reply}");
        let _ = stdout.flush();
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(super::base64(b""), "");
        assert_eq!(super::base64(b"f"), "Zg==");
        assert_eq!(super::base64(b"fo"), "Zm8=");
        assert_eq!(super::base64(b"foo"), "Zm9v");
        assert_eq!(super::base64(b"foobar"), "Zm9vYmFy");
    }
}
