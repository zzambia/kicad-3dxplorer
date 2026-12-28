//! A4 drawing sheet: views of the board, overall dimensions, the user's
//! measurements, a border and a title block. Saved as PDF, PNG or JPEG.

use crate::overlay::{draw_dimension, draw_measure, text_width, Canvas, Ink, Measure};
use crate::render::{self, Camera, RenderOptions, RenderStyle, Scene, V3};
use crate::texture::Detail;
use std::sync::Arc;

/// Pixels per millimetre of paper (300 dpi).
pub const PX_MM: f32 = 300.0 / 25.4;
const PAGE_W: f32 = 297.0;
const PAGE_H: f32 = 210.0;
const MARGIN: f32 = 10.0;
const BLOCK_W: f32 = 130.0;
const BLOCK_H: f32 = 36.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetLayout {
    /// The view on screen, as large as the sheet allows.
    CurrentView,
    /// Top, front and side views to scale, plus a 3D view.
    FourViews,
}

#[derive(Clone, Debug, Default)]
pub struct SheetInfo {
    pub title: String,
    pub file: String,
    pub rev: String,
    pub date: String,
    pub company: String,
    pub comment: String,
    /// Board outline size (width, height) in mm, for the overall dimensions.
    pub board_size: (f32, f32),
    /// Board outline corners in scene coordinates (min, max), top face height.
    pub board_min: (f32, f32),
    pub board_max: (f32, f32),
    pub thickness: f32,
}

pub struct SheetJob {
    pub scene: Arc<Scene>,
    pub details: Vec<Option<Arc<Detail>>>,
    /// Opacity of each component (0 = hidden), as on screen.
    pub opacity: Option<Arc<Vec<f32>>>,
    pub cam: Camera,
    pub layout: SheetLayout,
    pub style: RenderStyle,
    pub measures: Vec<Measure>,
    pub highlight: Option<u32>,
    pub info: SheetInfo,
}

/// A finished sheet: BGRA pixels.
pub struct Sheet {
    pub w: usize,
    pub h: usize,
    pub bgra: Vec<u8>,
}

fn mm(v: f32) -> f32 {
    v * PX_MM
}

/// Today's date as dd/mm/yyyy.
pub fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0) as i64;
    // Civil date from days since 1970-01-01 (Howard Hinnant's method).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{d:02}/{m:02}/{y}")
}

/// Largest standard drawing scale not above `s` (paper mm per real mm).
fn standard_scale(s: f32) -> f32 {
    const SCALES: [f32; 16] = [10.0, 5.0, 4.0, 3.0, 2.5, 2.0, 1.5, 1.0, 0.75, 0.5, 0.4, 0.25, 0.2, 0.1, 0.05, 0.02];
    SCALES.iter().copied().find(|&k| k <= s * 1.0001).unwrap_or(0.01)
}

fn scale_text(s: f32) -> String {
    let fmt = |v: f32| {
        let t = format!("{v:.2}");
        t.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    if s >= 1.0 {
        format!("{}:1", fmt(s))
    } else {
        format!("1:{}", fmt(1.0 / s))
    }
}

/// Bounding box of everything in the scene.
fn scene_bounds(scene: &Scene) -> (V3, V3) {
    let mut lo = render::v3(f32::MAX, f32::MAX, f32::MAX);
    let mut hi = render::v3(f32::MIN, f32::MIN, f32::MIN);
    for t in &scene.tris {
        for p in t.p {
            lo = render::v3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = render::v3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
    }
    if lo.x > hi.x {
        return (render::v3(-1.0, -1.0, -1.0), render::v3(1.0, 1.0, 1.0));
    }
    (lo, hi)
}

fn opts(style: RenderStyle, highlight: Option<u32>) -> RenderOptions {
    let mut o = RenderOptions::new([1.0; 3], [1.0; 3], 2);
    o.style = style;
    o.highlight = highlight;
    o.ink = [0.05, 0.05, 0.06];
    o.line_width = mm(0.22);
    o
}

/// Render one view into the sheet at (x, y) mm with size (w, h) mm.
fn place_view(sheet: &mut [u8], sw: usize, job: &SheetJob, cam: &Camera, rect: (f32, f32, f32, f32), measures: bool) -> (usize, usize, f32, f32) {
    let (x, y, w, h) = rect;
    let (pw, ph) = (mm(w).round().max(8.0) as usize, mm(h).round().max(8.0) as usize);
    let mut o = opts(job.style, job.highlight);
    o.opacity = job.opacity.clone();
    let mut frame = render::render(&job.scene, &job.details, cam, pw, ph, &o);
    if measures {
        let mut c = Canvas::new(&mut frame.bgra, pw, ph);
        for (i, m) in job.measures.iter().enumerate() {
            // Skip measurements seen end-on in this view: they shrink to a dot.
            if let (Some(a), Some(b)) = (render::project(cam, pw, ph, m.a), render::project(cam, pw, ph, m.b)) {
                if ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt() < mm(3.0) {
                    continue;
                }
            }
            let t = format!("{}  {:.2}", i + 1, m.length());
            draw_measure(&mut c, cam, (pw, ph), (0.0, 0.0), m, PX_MM * 0.22, &Ink::PAPER, Some(&t));
        }
    }
    let (ox, oy) = (mm(x).round() as usize, mm(y).round() as usize);
    for row in 0..ph {
        let dst = ((oy + row) * sw + ox) * 4;
        let src = row * pw * 4;
        if dst + pw * 4 <= sheet.len() {
            sheet[dst..dst + pw * 4].copy_from_slice(&frame.bgra[src..src + pw * 4]);
        }
    }
    (pw, ph, mm(x), mm(y))
}

/// An orthographic camera looking at `target` from (yaw, pitch) with
/// `scale` paper mm per real mm, for a view `h_mm` tall on paper.
fn ortho_cam(target: V3, yaw: f32, pitch: f32, scale: f32, h_mm: f32) -> Camera {
    let fov = 30.0f32;
    let half = (fov.to_radians() / 2.0).tan();
    // Picture height in real mm = h_mm / scale; ortho maps h/2 px to dist*half.
    let dist = (h_mm / scale) / 2.0 / half;
    Camera { target, dist, yaw, pitch, perspective: false, fov }
}

pub fn compose(job: &SheetJob) -> Sheet {
    let (w, h) = (mm(PAGE_W).round() as usize, mm(PAGE_H).round() as usize);
    let mut bgra = vec![255u8; w * h * 4];
    let black: [u8; 3] = [20, 20, 24];
    let mut scale_label = crate::t!("sheet-not-available");
    let (x0, y0, x1, y1) = (MARGIN, MARGIN, PAGE_W - MARGIN, PAGE_H - MARGIN);
    let mut captions: Vec<(String, f32, f32)> = Vec::new();
    let mut dims: Vec<((f32, f32), (f32, f32), f32, String)> = Vec::new();

    match job.layout {
        SheetLayout::CurrentView => {
            let rect = (x0 + 2.0, y0 + 2.0, x1 - x0 - 4.0, y1 - y0 - BLOCK_H - 6.0);
            place_view(&mut bgra, w, job, &job.cam, rect, true);
            if !job.cam.perspective {
                let half = (job.cam.fov.to_radians() / 2.0).tan();
                // Real mm shown over the picture height.
                let real_h = 2.0 * job.cam.dist * half;
                scale_label = format!("~{}", scale_text(rect.3 / real_h));
            }
            captions.push((crate::t!("sheet-current-caption", style = job.style.label()), x0 + 4.0, y1 - BLOCK_H - 2.5));
        }
        SheetLayout::FourViews => {
            let (lo, hi) = scene_bounds(&job.scene);
            let c = (lo + hi) * 0.5;
            let (dx, dy, dz) = ((hi.x - lo.x).max(0.1), (hi.y - lo.y).max(0.1), (hi.z - lo.z).max(0.1));
            // Cells (x, y, w, h) in mm.
            let left_w = 157.0;
            let top_cell = (x0, y0, left_w, 118.0);
            let front_cell = (x0, y0 + 118.0, left_w, y1 - y0 - 118.0);
            let iso_cell = (x0 + left_w, y0, x1 - x0 - left_w, 92.0);
            let side_cell = (x0 + left_w, y0 + 92.0, x1 - x0 - left_w, y1 - y0 - 92.0 - BLOCK_H);
            let room = |cell: (f32, f32, f32, f32), a: f32, b: f32| ((cell.2 - 30.0) / a).min((cell.3 - 26.0) / b);
            let s = standard_scale(room(top_cell, dx, dy).min(room(front_cell, dx, dz)).min(room(side_cell, dy, dz)));
            scale_label = scale_text(s);
            let views = [
                (top_cell, -90.0f32, 90.0f32, crate::t!("sheet-view-top")),
                (front_cell, -90.0, 0.0, crate::t!("sheet-view-front")),
                (side_cell, 0.0, 0.0, crate::t!("sheet-view-right")),
            ];
            for (i, (cell, yaw, pitch, name)) in views.into_iter().enumerate() {
                let cam = ortho_cam(c, yaw, pitch, s, cell.3);
                let (pw, ph, ox, oy) = place_view(&mut bgra, w, job, &cam, cell, true);
                captions.push((crate::t!("sheet-scale-caption", view = name, scale = scale_text(s)), cell.0 + 3.0, cell.1 + cell.3 - 3.0));
                let at = |p: V3| render::project(&cam, pw, ph, p).map(|q| (q.0 + ox, q.1 + oy));
                let t = job.info.thickness;
                let (bmin, bmax) = (job.info.board_min, job.info.board_max);
                // Negative: the dimension goes outside the board (below, right, left).
                let off = -mm(7.0);
                match i {
                    0 => {
                        // Overall width under the board, overall height to its right.
                        let (pa, pb, pc) = (at(render::v3(bmin.0, bmin.1, t)), at(render::v3(bmax.0, bmin.1, t)), at(render::v3(bmax.0, bmax.1, t)));
                        if let (Some(a), Some(b), Some(cc)) = (pa, pb, pc) {
                            dims.push((a, b, off, format!("{:.2}", job.info.board_size.0)));
                            dims.push((b, cc, off, format!("{:.2}", job.info.board_size.1)));
                        }
                    }
                    1 => {
                        // Total height of board and parts, at the left.
                        let (pa, pb) = (at(render::v3(lo.x, lo.y, lo.z)), at(render::v3(lo.x, lo.y, hi.z)));
                        if let (Some(a), Some(b)) = (pa, pb) {
                            dims.push((b, a, off, format!("{:.2}", dz)));
                        }
                    }
                    _ => {}
                }
            }
            // The 3D view: axonometric, fitted, not to scale.
            let r = ((dx * dx + dy * dy + dz * dz).sqrt() / 2.0).max(0.1);
            let fit = (iso_cell.2.min(iso_cell.3) - 16.0) / (2.0 * r);
            let cam = ortho_cam(c, -118.0, 32.0, fit, iso_cell.3);
            place_view(&mut bgra, w, job, &cam, iso_cell, false);
            captions.push((crate::t!("sheet-view-3d"), iso_cell.0 + 3.0, iso_cell.1 + iso_cell.3 - 3.0));
            // Thin lines between the views.
            let mut cv = Canvas::new(&mut bgra, w, h);
            let lw = mm(0.18);
            cv.line((mm(x0 + left_w), mm(y0)), (mm(x0 + left_w), mm(y1 - BLOCK_H)), lw, [150, 150, 155]);
            cv.line((mm(x0), mm(y0 + 118.0)), (mm(x0 + left_w), mm(y0 + 118.0)), lw, [150, 150, 155]);
            cv.line((mm(x0 + left_w), mm(y0 + 92.0)), (mm(x1), mm(y0 + 92.0)), lw, [150, 150, 155]);
        }
    }

    let mut cv = Canvas::new(&mut bgra, w, h);
    for (a, b, off, text) in &dims {
        draw_dimension(&mut cv, *a, *b, *off, text, mm(2.5), mm(0.2), black);
    }
    for (text, x, y) in &captions {
        cv.text(&text.to_uppercase(), (mm(*x), mm(*y)), mm(2.5), -1, 1, 0.0, black);
    }
    // Border.
    cv.stroke_rect(mm(x0), mm(y0), mm(x1), mm(y1), mm(0.5), black);
    cv.stroke_rect(mm(5.0), mm(5.0), mm(PAGE_W - 5.0), mm(PAGE_H - 5.0), mm(0.18), black);
    // Centring marks on the border, as on standard sheets.
    for (a, b) in [
        ((PAGE_W / 2.0, 5.0), (PAGE_W / 2.0, MARGIN)),
        ((PAGE_W / 2.0, PAGE_H - 5.0), (PAGE_W / 2.0, PAGE_H - MARGIN)),
        ((5.0, PAGE_H / 2.0), (MARGIN, PAGE_H / 2.0)),
        ((PAGE_W - 5.0, PAGE_H / 2.0), (PAGE_W - MARGIN, PAGE_H / 2.0)),
    ] {
        cv.line((mm(a.0), mm(a.1)), (mm(b.0), mm(b.1)), mm(0.5), black);
    }
    title_block(&mut cv, job, &scale_label, black);
    Sheet { w, h, bgra }
}

/// The title block in the lower right corner.
fn title_block(cv: &mut Canvas, job: &SheetJob, scale: &str, ink: [u8; 3]) {
    let info = &job.info;
    let (bx1, by1) = (PAGE_W - MARGIN, PAGE_H - MARGIN);
    let (bx0, by0) = (bx1 - BLOCK_W, by1 - BLOCK_H);
    cv.fill_rect(mm(bx0), mm(by0), mm(bx1), mm(by1), [255, 255, 255], 1.0);
    let thick = mm(0.5);
    let thin = mm(0.25);
    cv.stroke_rect(mm(bx0), mm(by0), mm(bx1), mm(by1), thick, ink);
    let row = BLOCK_H / 4.0;
    for k in 1..4 {
        let y = by0 + row * k as f32;
        cv.line((mm(bx0), mm(y)), (mm(bx1), mm(y)), thin, ink);
    }
    // Cells: (row, x from, x to, label, value, value height)
    let title = if info.title.is_empty() { info.file.clone() } else { info.title.clone() };
    let cells: Vec<(usize, f32, f32, String, String, f32)> = vec![
        (0, 0.0, 100.0, crate::t!("cart-title"), title, 3.6),
        (0, 100.0, 130.0, crate::t!("cart-revision"), if info.rev.is_empty() { "-".into() } else { info.rev.clone() }, 3.2),
        (1, 0.0, 100.0, crate::t!("cart-file"), info.file.clone(), 2.6),
        (1, 100.0, 130.0, crate::t!("cart-date"), info.date.clone(), 2.6),
        (2, 0.0, 100.0, crate::t!("cart-company"), if info.company.is_empty() { info.comment.clone() } else { info.company.clone() }, 2.6),
        (2, 100.0, 130.0, crate::t!("cart-style"), job.style.label(), 2.0),
        (3, 0.0, 32.5, crate::t!("cart-scale"), scale.to_string(), 2.8),
        (3, 32.5, 65.0, crate::t!("cart-units"), "mm".into(), 2.8),
        (3, 65.0, 97.5, crate::t!("cart-format"), "A4".into(), 2.8),
        (3, 97.5, 130.0, crate::t!("cart-sheet"), "1 / 1".into(), 2.8),
    ];
    for (r, xa, xb, label, value, vh) in cells {
        // The drawing font has capitals only (and "m" for millimetres).
        let units = r == 3 && xa > 30.0 && xa < 40.0;
        let value = if units { value } else { value.to_uppercase() };
        let label = label.to_uppercase();
        let y = by0 + row * r as f32;
        if xa > 0.0 {
            cv.line((mm(bx0 + xa), mm(y)), (mm(bx0 + xa), mm(y + row)), thin, ink);
        }
        cv.text(&label, (mm(bx0 + xa + 1.2), mm(y + 1.2)), mm(1.5), -1, -1, 0.0, [90, 90, 96]);
        // Shrink long values to fit their cell.
        let room = mm(xb - xa - 2.4);
        let mut hgt = mm(vh);
        let tw = text_width(&value, hgt);
        if tw > room {
            hgt *= room / tw;
        }
        cv.text(&value, (mm(bx0 + xa + 1.2), mm(y + row - 1.4)), hgt, -1, 1, 0.0, ink);
    }
    // Who drew it, just above the block.
    cv.text(&crate::t!("sheet-drawn-with").to_uppercase(), (mm(bx1 - 1.5), mm(by0 - 1.5)), mm(1.6), 1, 1, 0.0, [110, 110, 116]);
}

/// Save a sheet: PDF (A4 page with the picture), PNG or JPEG.
pub fn save(sheet: Sheet, path: &std::path::Path, kind: crate::dialogs::ImageKind) -> Result<(), String> {
    let mut rgba = sheet.bgra;
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let img = image::RgbaImage::from_raw(sheet.w as u32, sheet.h as u32, rgba).ok_or_else(|| crate::t!("error-bad-image"))?;
    match kind {
        crate::dialogs::ImageKind::Png => img.save_with_format(path, image::ImageFormat::Png).map_err(|e| e.to_string()),
        crate::dialogs::ImageKind::Jpeg | crate::dialogs::ImageKind::Pdf => {
            let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
            let mut jpeg = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95).encode_image(&rgb).map_err(|e| e.to_string())?;
            let bytes = if kind == crate::dialogs::ImageKind::Pdf { pdf_with_image(&jpeg, sheet.w, sheet.h) } else { jpeg };
            std::fs::write(path, bytes).map_err(|e| e.to_string())
        }
    }
}

/// A one-page A4 landscape PDF showing a JPEG over the whole page.
fn pdf_with_image(jpeg: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (pw, ph) = (PAGE_W / 25.4 * 72.0, PAGE_H / 25.4 * 72.0);
    let content = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /Im0 Do Q\n");
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    let mut obj = |out: &mut Vec<u8>, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    obj(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    obj(&mut out, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    obj(
        &mut out,
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>").as_bytes(),
    );
    let mut img = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", jpeg.len()).into_bytes();
    img.extend_from_slice(jpeg);
    img.extend_from_slice(b"\nendstream");
    obj(&mut out, &img);
    let mut cs = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    cs.extend_from_slice(content.as_bytes());
    cs.extend_from_slice(b"endstream");
    obj(&mut out, &cs);
    let info = format!("<< /Title (Tavola A4) /Producer (KiCad 3Dxplorer) /Creator (KiCad 3Dxplorer) >>");
    obj(&mut out, info.as_bytes());
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for o in &offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info {} 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1, offsets.len()).as_bytes());
    out
}
