//! A tiny stroke font used to draw silkscreen text (references, labels).
//! Glyphs live on a 4 x 6 grid, y pointing down, baseline at y = 6.

fn glyph(c: char) -> Option<&'static str> {
    Some(match c {
        'A' => "0,6 0,2 2,0 4,2 4,6; 0,3.5 4,3.5",
        'B' => "0,0 0,6 3,6 4,5 4,4 3,3 0,3; 0,0 3,0 4,1 4,2 3,3",
        'C' => "4,1 3,0 1,0 0,1 0,5 1,6 3,6 4,5",
        'D' => "0,0 0,6 2.5,6 4,4.5 4,1.5 2.5,0 0,0",
        'E' => "4,0 0,0 0,6 4,6; 0,3 3,3",
        'F' => "4,0 0,0 0,6; 0,3 3,3",
        'G' => "4,1 3,0 1,0 0,1 0,5 1,6 3,6 4,5 4,3.5 2.5,3.5",
        'H' => "0,0 0,6; 4,0 4,6; 0,3 4,3",
        'I' => "1,0 3,0; 2,0 2,6; 1,6 3,6",
        'J' => "4,0 4,5 3,6 1,6 0,5",
        'K' => "0,0 0,6; 4,0 0,3.6; 1.4,2.6 4,6",
        'L' => "0,0 0,6 4,6",
        'M' => "0,6 0,0 2,3 4,0 4,6",
        'N' => "0,6 0,0 4,6 4,0",
        'O' => "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0",
        'P' => "0,6 0,0 3,0 4,1 4,2 3,3 0,3",
        'Q' => "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0; 2.5,4.5 4,6.3",
        'R' => "0,6 0,0 3,0 4,1 4,2 3,3 0,3; 2,3 4,6",
        'S' => "4,1 3,0 1,0 0,1 0,2 1,3 3,3 4,4 4,5 3,6 1,6 0,5",
        'T' => "0,0 4,0; 2,0 2,6",
        'U' => "0,0 0,5 1,6 3,6 4,5 4,0",
        'V' => "0,0 2,6 4,0",
        'W' => "0,0 1,6 2,3 3,6 4,0",
        'X' => "0,0 4,6; 4,0 0,6",
        'Y' => "0,0 2,3 4,0; 2,3 2,6",
        'Z' => "0,0 4,0 0,6 4,6",
        '0' => "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0; 0.6,5.2 3.4,0.8",
        '1' => "1,1 2,0 2,6; 1,6 3,6",
        '2' => "0,1 1,0 3,0 4,1 4,2 0,6 4,6",
        '3' => "0,1 1,0 3,0 4,1 4,2 3,3 1.5,3; 3,3 4,4 4,5 3,6 1,6 0,5",
        '4' => "3,6 3,0 0,4 4,4",
        '5' => "4,0 0,0 0,3 3,3 4,4 4,5 3,6 1,6 0,5",
        '6' => "3.5,0 1,0 0,1 0,5 1,6 3,6 4,5 4,4 3,3 0,3",
        '7' => "0,0 4,0 1.5,6",
        '8' => "1,0 3,0 4,1 4,2 3,3 1,3 0,2 0,1 1,0; 1,3 0,4 0,5 1,6 3,6 4,5 4,4 3,3",
        '9' => "4,3 1,3 0,2 0,1 1,0 3,0 4,1 4,5 3,6 0.5,6",
        '-' => "1,3 3,3",
        '+' => "0.5,3 3.5,3; 2,1.5 2,4.5",
        '.' => "1.8,5.6 2.2,5.6 2.2,6 1.8,6 1.8,5.6",
        ',' => "2,5.5 1.5,7",
        '/' => "0,6 4,0",
        '\\' => "0,0 4,6",
        ':' => "2,1.8 2,2.2; 2,4.8 2,5.2",
        '_' => "0,6.6 4,6.6",
        '(' => "3,0 2,1 1.5,3 2,5 3,6",
        ')' => "1,0 2,1 2.5,3 2,5 1,6",
        '[' => "3,0 1.5,0 1.5,6 3,6",
        ']' => "1,0 2.5,0 2.5,6 1,6",
        '=' => "0.5,2 3.5,2; 0.5,4 3.5,4",
        '*' => "2,1 2,5; 0.5,2 3.5,4; 3.5,2 0.5,4",
        '#' => "1,0 1,6; 3,0 3,6; 0,2 4,2; 0,4 4,4",
        '!' => "2,0 2,4.2; 2,5.6 2,6",
        '?' => "0,1 1,0 3,0 4,1 4,2 2,3.5 2,4.5; 2,5.6 2,6",
        '%' => "0,6 4,0; 0.5,0.5 1,0.5 1,1 0.5,1 0.5,0.5; 3,5 3.5,5 3.5,5.5 3,5.5 3,5",
        '<' => "4,0.5 0,3 4,5.5",
        '>' => "0,0.5 4,3 0,5.5",
        '\'' => "2,0 2,1.5",
        '"' => "1.3,0 1.3,1.5; 2.7,0 2.7,1.5",
        '~' => "0,3.5 1,2.5 3,3.5 4,2.5",
        '&' => "4,6 1,2 1,1 2,0 3,1 3,2 0,4 0,5 1,6 2,6 4,4",
        '@' => "3,4 3,2 1.5,2 1,3 1.5,4 4,4 4,1 3,0 1,0 0,1 0,5 1,6 4,6",
        '^' => "1,2 2,0 3,2",
        '|' => "2,0 2,6",
        'm' => "0,6 0,2.6; 0,3.3 0.7,2.6 1.3,2.6 2,3.3 2,6; 2,3.3 2.7,2.6 3.3,2.6 4,3.3 4,6",
        'Δ' => "2,0 4,6 0,6 2,0",
        'Ø' => "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0; 0,6.4 4,-0.4",
        _ => return None,
    })
}

fn map_char(c: char) -> char {
    match c {
        'Ω' => 'O',
        'µ' | 'μ' => 'U',
        '°' => 'O',
        'm' | 'Δ' | 'Ø' => c,
        // Accented letters of the interface languages are drawn without accents.
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'ª' => 'A',
        'ç' | 'Ç' => 'C',
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'E',
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
        'ñ' | 'Ñ' => 'N',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'º' => 'O',
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'U',
        'ý' | 'ÿ' | 'Ý' => 'Y',
        'ß' => 'S',
        '’' | '‘' => '\'',
        c => c.to_ascii_uppercase(),
    }
}

/// Polylines (in glyph units, y down) for one character.
fn strokes(c: char) -> Vec<Vec<(f64, f64)>> {
    let Some(def) = glyph(map_char(c)) else {
        return Vec::new();
    };
    def.split(';')
        .map(|part| {
            part.split_whitespace()
                .filter_map(|p| {
                    let mut it = p.split(',');
                    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
                })
                .collect::<Vec<_>>()
        })
        .filter(|v| v.len() >= 2)
        .map(|v| smooth(v, 3))
        .collect()
}

/// Round off the gentle bends of a glyph stroke (the 45-degree chamfers that
/// stand for curves) while keeping real corners sharp.
fn smooth(mut pts: Vec<(f64, f64)>, rounds: usize) -> Vec<(f64, f64)> {
    for _ in 0..rounds {
        let n = pts.len();
        if n < 3 {
            return pts;
        }
        let closed = (pts[0].0 - pts[n - 1].0).abs() < 1e-9 && (pts[0].1 - pts[n - 1].1).abs() < 1e-9;
        let core: Vec<(f64, f64)> = if closed { pts[..n - 1].to_vec() } else { pts.clone() };
        let m = core.len();
        let gentle = |i: usize| -> bool {
            if !closed && (i == 0 || i == m - 1) {
                return false;
            }
            let (p, c, q) = (core[(i + m - 1) % m], core[i], core[(i + 1) % m]);
            let (ax, ay, bx, by) = (c.0 - p.0, c.1 - p.1, q.0 - c.0, q.1 - c.1);
            let (la, lb) = ((ax * ax + ay * ay).sqrt(), (bx * bx + by * by).sqrt());
            la > 1e-9 && lb > 1e-9 && (ax * bx + ay * by) / (la * lb) > 0.5
        };
        let mut out = Vec::with_capacity(m * 2);
        for i in 0..m {
            if gentle(i) {
                let (p, c, q) = (core[(i + m - 1) % m], core[i], core[(i + 1) % m]);
                out.push((c.0 + (p.0 - c.0) * 0.25, c.1 + (p.1 - c.1) * 0.25));
                out.push((c.0 + (q.0 - c.0) * 0.25, c.1 + (q.1 - c.1) * 0.25));
            } else {
                out.push(core[i]);
            }
        }
        if closed {
            let f = out[0];
            out.push(f);
        }
        pts = out;
    }
    pts
}

pub struct TextStyle {
    pub height: f64,
    pub width: f64,
    pub halign: i8, // -1 left, 0 center, 1 right
    pub valign: i8, // -1 top, 0 center, 1 bottom
    pub mirror: bool,
}

/// Lay out a (possibly multi-line) text into polylines in text space, centered
/// according to the justification. Coordinates use KiCad's y-down convention and
/// are relative to the text anchor (before rotation).
pub fn layout(text: &str, st: &TextStyle) -> Vec<Vec<(f64, f64)>> {
    let sy = st.height / 6.0;
    let sx = st.width / 6.0;
    let adv = 5.4 * sx;
    let line_h = st.height * 1.6;
    let lines: Vec<&str> = text.split('\n').collect();
    let total_h = st.height + line_h * (lines.len().saturating_sub(1)) as f64;
    let y_top = match st.valign {
        -1 => 0.0,
        1 => -total_h,
        _ => -total_h / 2.0,
    };
    let mut out = Vec::new();
    for (li, line) in lines.iter().enumerate() {
        let n = line.chars().count();
        if n == 0 {
            continue;
        }
        let width = n as f64 * adv - 1.4 * sx;
        let x0 = match st.halign {
            -1 => 0.0,
            1 => -width,
            _ => -width / 2.0,
        };
        let y0 = y_top + li as f64 * line_h;
        for (ci, ch) in line.chars().enumerate() {
            let ox = x0 + ci as f64 * adv;
            for pl in strokes(ch) {
                out.push(
                    pl.into_iter()
                        .map(|(gx, gy)| {
                            let x = ox + gx * sx;
                            let y = y0 + gy * sy;
                            (if st.mirror { -x } else { x }, y)
                        })
                        .collect(),
                );
            }
        }
    }
    out
}
