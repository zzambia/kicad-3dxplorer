//! A built-in example board in KiCad 8 format, shown at startup so the
//! viewer has something to display before a file is opened.

use std::fmt::Write;

struct Fp {
    lib: &'static str,
    reference: String,
    value: &'static str,
    x: f64,
    y: f64,
    rot: f64,
    back: bool,
    fab: (f64, f64, f64, f64),
    ref_at: (f64, f64),
    pads: Vec<String>,
    silk: Vec<(f64, f64, f64, f64)>,
    model: Option<&'static str>,
    tht: bool,
}

impl Fp {
    fn new(lib: &'static str, reference: &str, value: &'static str, x: f64, y: f64, rot: f64) -> Self {
        Fp {
            lib,
            reference: reference.to_string(),
            value,
            x,
            y,
            rot,
            back: false,
            fab: (-1.0, -0.6, 1.0, 0.6),
            ref_at: (0.0, -1.6),
            pads: Vec::new(),
            silk: Vec::new(),
            model: None,
            tht: false,
        }
    }
    fn side(&self) -> &'static str {
        if self.back {
            "B"
        } else {
            "F"
        }
    }
    fn smd(&mut self, num: &str, x: f64, y: f64, w: f64, h: f64, shape: &str) {
        let s = self.side();
        let extra = if shape == "roundrect" { " (roundrect_rratio 0.25)" } else { "" };
        self.pads.push(format!(
            "(pad \"{num}\" smd {shape} (at {x:.4} {y:.4} {r}) (size {w:.4} {h:.4}) (layers \"{s}.Cu\" \"{s}.Paste\" \"{s}.Mask\"){extra})",
            r = self.rot
        ));
    }
    fn tht(&mut self, num: &str, x: f64, y: f64, w: f64, h: f64, shape: &str, drill: f64) {
        self.tht = true;
        self.pads.push(format!(
            "(pad \"{num}\" thru_hole {shape} (at {x:.4} {y:.4} {r}) (size {w:.4} {h:.4}) (drill {drill:.3}) (layers \"*.Cu\" \"*.Mask\"))",
            r = self.rot
        ));
    }
    fn emit(&self, out: &mut String) {
        let s = self.side();
        let (x0, y0, x1, y1) = self.fab;
        let mirror = if self.back { " (justify mirror)" } else { "" };
        let _ = writeln!(out, "  (footprint \"{}\" (layer \"{s}.Cu\") (at {} {} {})", self.lib, self.x, self.y, self.rot);
        let _ = writeln!(
            out,
            "    (property \"Reference\" \"{}\" (at {} {} {}) (layer \"{s}.SilkS\") (effects (font (size 0.8 0.8) (thickness 0.12)){mirror}))",
            self.reference, self.ref_at.0, self.ref_at.1, self.rot
        );
        let _ = writeln!(
            out,
            "    (property \"Value\" \"{}\" (at 0 0 {}) (layer \"{s}.Fab\") (effects (font (size 0.6 0.6) (thickness 0.1))))",
            self.value, self.rot
        );
        let _ = writeln!(out, "    (attr {})", if self.tht { "through_hole" } else { "smd" });
        let _ = writeln!(
            out,
            "    (fp_rect (start {x0} {y0}) (end {x1} {y1}) (stroke (width 0.1) (type solid)) (fill none) (layer \"{s}.Fab\"))"
        );
        for (a, b, c, d) in &self.silk {
            let _ = writeln!(out, "    (fp_line (start {a} {b}) (end {c} {d}) (stroke (width 0.12) (type solid)) (layer \"{s}.SilkS\"))");
        }
        for p in &self.pads {
            let _ = writeln!(out, "    {p}");
        }
        if let Some(m) = self.model {
            let _ = writeln!(out, "    (model \"${{KICAD8_3DMODEL_DIR}}/{m}\" (offset (xyz 0 0 0)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0)))");
        }
        let _ = writeln!(out, "  )");
    }
}

fn chip(lib: &'static str, model: &'static str, r: &str, v: &'static str, x: f64, y: f64, rot: f64, size: (f64, f64, f64, f64)) -> Fp {
    // size: pad offset, pad w, pad h, body half-length
    let (off, pw, ph, half) = size;
    let mut f = Fp::new(lib, r, v, x, y, rot);
    f.fab = (-half, -half / 2.0, half, half / 2.0);
    f.smd("1", -off, 0.0, pw, ph, "roundrect");
    f.smd("2", off, 0.0, pw, ph, "roundrect");
    let sy = ph / 2.0 + 0.25;
    f.silk = vec![(-0.2, -sy, 0.2, -sy), (-0.2, sy, 0.2, sy)];
    f.ref_at = (0.0, -(ph / 2.0 + 0.9));
    f.model = Some(model);
    f
}

const C0805: (f64, f64, f64, f64) = (0.95, 1.0, 1.45, 1.0);
const C0603: (f64, f64, f64, f64) = (0.775, 0.9, 0.95, 0.8);

pub fn board_text() -> String {
    let mut fps: Vec<Fp> = Vec::new();

    // Mounting holes.
    for (i, (x, y)) in [(104.0, 104.0), (166.0, 104.0), (104.0, 141.0), (166.0, 141.0)].iter().enumerate() {
        let mut f = Fp::new("MountingHole:MountingHole_3.2mm_M3_Pad", &format!("H{}", i + 1), "MountingHole", *x, *y, 0.0);
        f.tht("1", 0.0, 0.0, 6.0, 6.0, "circle", 3.2);
        f.fab = (-3.2, -3.2, 3.2, 3.2);
        f.ref_at = (0.0, -4.2);
        fps.push(f);
    }

    // 2x5 pin header.
    let mut j1 = Fp::new("Connector_PinHeader_2.54mm:PinHeader_2x05_P2.54mm_Vertical", "J1", "Conn_02x05", 110.0, 113.0, 0.0);
    for row in 0..5 {
        for col in 0..2 {
            let n = row * 2 + col + 1;
            let shape = if n == 1 { "rect" } else { "circle" };
            j1.tht(&n.to_string(), col as f64 * 2.54, row as f64 * 2.54, 1.7, 1.7, shape, 1.0);
        }
    }
    j1.fab = (-1.27, -1.27, 3.81, 11.43);
    j1.silk = vec![(-1.33, -1.33, 3.87, -1.33), (3.87, -1.33, 3.87, 11.49), (3.87, 11.49, -1.33, 11.49), (-1.33, 11.49, -1.33, -1.33)];
    j1.ref_at = (1.27, -2.4);
    j1.model = Some("Connector_PinHeader_2.54mm.3dshapes/PinHeader_2x05_P2.54mm_Vertical.wrl");
    fps.push(j1);

    // LQFP-32 microcontroller.
    let mut u1 = Fp::new("Package_QFP:LQFP-32_7x7mm_P0.8mm", "U1", "MCU", 135.0, 122.0, 0.0);
    let mut n = 1;
    for i in 0..8 {
        let o = -2.8 + i as f64 * 0.8;
        u1.smd(&n.to_string(), -4.25, o, 1.5, 0.55, "roundrect");
        n += 1;
    }
    for i in 0..8 {
        let o = -2.8 + i as f64 * 0.8;
        u1.smd(&n.to_string(), o, 4.25, 0.55, 1.5, "roundrect");
        n += 1;
    }
    for i in 0..8 {
        let o = 2.8 - i as f64 * 0.8;
        u1.smd(&n.to_string(), 4.25, o, 1.5, 0.55, "roundrect");
        n += 1;
    }
    for i in 0..8 {
        let o = 2.8 - i as f64 * 0.8;
        u1.smd(&n.to_string(), o, -4.25, 0.55, 1.5, "roundrect");
        n += 1;
    }
    u1.fab = (-3.5, -3.5, 3.5, 3.5);
    u1.silk = vec![(-3.61, -3.61, -3.2, -3.61), (3.2, -3.61, 3.61, -3.61), (3.61, -3.61, 3.61, -3.2), (3.61, 3.2, 3.61, 3.61), (3.61, 3.61, 3.2, 3.61), (-3.2, 3.61, -3.61, 3.61), (-3.61, 3.61, -3.61, 3.2), (-3.61, -3.2, -3.61, -3.61), (-3.61, -3.2, -5.0, -3.2)];
    u1.ref_at = (0.0, -6.0);
    u1.model = Some("Package_QFP.3dshapes/LQFP-32_7x7mm_P0.8mm.wrl");
    fps.push(u1);

    // SOIC-8.
    let mut u2 = Fp::new("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm", "U2", "EEPROM", 155.0, 112.0, 90.0);
    for i in 0..4 {
        u2.smd(&(i + 1).to_string(), -2.475, -1.905 + i as f64 * 1.27, 1.95, 0.6, "roundrect");
        u2.smd(&(8 - i).to_string(), 2.475, -1.905 + i as f64 * 1.27, 1.95, 0.6, "roundrect");
    }
    u2.fab = (-1.95, -2.45, 1.95, 2.45);
    u2.silk = vec![(0.0, -2.56, 1.95, -2.56), (0.0, 2.56, 1.95, 2.56), (0.0, 2.56, -1.95, 2.56), (0.0, -2.56, -3.45, -2.56)];
    u2.ref_at = (0.0, -3.4);
    u2.model = Some("Package_SO.3dshapes/SOIC-8_3.9x4.9mm_P1.27mm.wrl");
    fps.push(u2);

    // SOT-23 transistor.
    let mut q1 = Fp::new("Package_TO_SOT_SMD:SOT-23", "Q1", "MMBT3904", 122.0, 112.0, 0.0);
    q1.smd("1", -0.95, 1.1, 0.6, 1.0, "roundrect");
    q1.smd("2", 0.95, 1.1, 0.6, 1.0, "roundrect");
    q1.smd("3", 0.0, -1.1, 0.6, 1.0, "roundrect");
    q1.fab = (-1.45, -0.65, 1.45, 0.65);
    q1.ref_at = (0.0, -2.4);
    q1.model = Some("Package_TO_SOT_SMD.3dshapes/SOT-23.wrl");
    fps.push(q1);

    // Crystal with load capacitors.
    let mut y1 = Fp::new("Crystal:Crystal_SMD_3225-4Pin_3.2x2.5mm", "Y1", "8MHz", 135.0, 134.0, 0.0);
    for (i, (x, y)) in [(-1.1, 0.8), (1.1, 0.8), (1.1, -0.8), (-1.1, -0.8)].iter().enumerate() {
        y1.smd(&(i + 1).to_string(), *x, *y, 1.4, 1.2, "rect");
    }
    y1.fab = (-1.6, -1.25, 1.6, 1.25);
    y1.ref_at = (0.0, -2.3);
    y1.model = Some("Crystal.3dshapes/Crystal_SMD_3225-4Pin_3.2x2.5mm.wrl");
    fps.push(y1);
    fps.push(chip("Capacitor_SMD:C_0603_1608Metric", "Capacitor_SMD.3dshapes/C_0603_1608Metric.wrl", "C1", "22pF", 130.0, 134.0, 90.0, C0603));
    fps.push(chip("Capacitor_SMD:C_0603_1608Metric", "Capacitor_SMD.3dshapes/C_0603_1608Metric.wrl", "C2", "22pF", 140.0, 134.0, 90.0, C0603));

    // Decoupling capacitors around the MCU.
    for (i, (x, y, r)) in [(128.0, 114.5, 0.0), (142.0, 114.5, 0.0), (127.5, 129.5, 0.0), (142.5, 129.5, 0.0)].iter().enumerate() {
        fps.push(chip("Capacitor_SMD:C_0805_2012Metric", "Capacitor_SMD.3dshapes/C_0805_2012Metric.wrl", &format!("C{}", i + 3), "100nF", *x, *y, *r, C0805));
    }
    // Resistors.
    for i in 0..4 {
        fps.push(chip("Resistor_SMD:R_0805_2012Metric", "Resistor_SMD.3dshapes/R_0805_2012Metric.wrl", &format!("R{}", i + 1), "10k", 149.0 + i as f64 * 3.0, 123.0, 90.0, C0805));
    }
    // LEDs.
    fps.push(chip("LED_SMD:LED_0805_2012Metric", "LED_SMD.3dshapes/LED_0805_2012Metric.wrl", "D1", "LED Green", 150.0, 131.0, 0.0, C0805));
    fps.push(chip("LED_SMD:LED_0805_2012Metric", "LED_SMD.3dshapes/LED_0805_2012Metric.wrl", "D2", "LED Red", 150.0, 135.0, 0.0, C0805));

    // Tactile switch.
    let mut sw = Fp::new("Button_Switch_THT:SW_PUSH_6mm", "SW1", "RESET", 159.0, 130.0, 0.0);
    for (i, (x, y)) in [(0.0, 0.0), (6.5, 0.0), (0.0, 4.5), (6.5, 4.5)].iter().enumerate() {
        sw.tht(&((i / 2) + 1).to_string(), *x, *y, 2.0, 2.0, "circle", 1.1);
    }
    sw.fab = (0.25, -0.75, 6.25, 5.25);
    sw.silk = vec![(0.0, -1.1, 6.5, -1.1), (0.0, 5.6, 6.5, 5.6), (-0.9, 1.2, -0.9, 3.3), (7.4, 1.2, 7.4, 3.3)];
    sw.ref_at = (3.25, -2.0);
    sw.model = Some("Button_Switch_THT.3dshapes/SW_PUSH_6mm.wrl");
    fps.push(sw);

    // JST power connector.
    let mut j2 = Fp::new("Connector_JST:JST_XH_B4B-XH-A_1x04_P2.50mm_Vertical", "J2", "PWR", 112.0, 138.0, 0.0);
    for i in 0..4 {
        let shape = if i == 0 { "roundrect" } else { "oval" };
        j2.tht(&(i + 1).to_string(), i as f64 * 2.5, 0.0, 1.7, 2.0, shape, 0.95);
    }
    j2.fab = (-2.45, -2.35, 9.95, 3.4);
    j2.silk = vec![(-2.56, -2.46, 10.06, -2.46), (10.06, -2.46, 10.06, 3.51), (10.06, 3.51, -2.56, 3.51), (-2.56, 3.51, -2.56, -2.46)];
    j2.ref_at = (3.75, -3.4);
    j2.model = Some("Connector_JST.3dshapes/JST_XH_B4B-XH-A_1x04_P2.50mm_Vertical.wrl");
    fps.push(j2);

    // Bottom side parts.
    let mut c10 = chip("Capacitor_SMD:C_0805_2012Metric", "Capacitor_SMD.3dshapes/C_0805_2012Metric.wrl", "C10", "10uF", 120.0, 126.0, 90.0, C0805);
    c10.back = true;
    c10.pads.clear();
    c10.smd("1", -0.95, 0.0, 1.0, 1.45, "roundrect");
    c10.smd("2", 0.95, 0.0, 1.0, 1.45, "roundrect");
    fps.push(c10);
    let mut u3 = Fp::new("Package_TO_SOT_SMD:SOT-223-3_TabPin2", "U3", "LDO 3V3", 122.0, 133.0, 0.0);
    u3.back = true;
    u3.smd("1", -2.3, 3.15, 0.95, 2.0, "rect");
    u3.smd("2", 0.0, 3.15, 0.95, 2.0, "rect");
    u3.smd("3", 2.3, 3.15, 0.95, 2.0, "rect");
    u3.smd("2", 0.0, -3.15, 3.25, 2.0, "rect");
    u3.fab = (-3.25, -1.75, 3.25, 1.75);
    u3.ref_at = (0.0, -4.6);
    fps.push(u3);

    let mut s = String::new();
    s.push_str("(kicad_pcb (version 20240108) (generator \"craft_sample\") (generator_version \"8.0\")\n");
    s.push_str("  (general (thickness 1.6) (legacy_teardrops no))\n  (paper \"A4\")\n");
    let title = crate::t!("sample-board-name").replace('"', "'");
    s.push_str(&format!("  (title_block (title \"{title}\") (rev \"A\"))\n"));
    s.push_str("  (layers (0 \"F.Cu\" signal) (31 \"B.Cu\" signal) (36 \"B.SilkS\" user \"B.Silkscreen\") (37 \"F.SilkS\" user \"F.Silkscreen\") (38 \"B.Mask\" user) (39 \"F.Mask\" user) (44 \"Edge.Cuts\" user) (49 \"F.Fab\" user) (48 \"B.Fab\" user))\n");

    // Board outline: 70 x 45 mm with rounded corners.
    let (x0, y0, x1, y1, r) = (100.0, 100.0, 170.0, 145.0, 3.0);
    let k = r * (1.0 - std::f64::consts::FRAC_1_SQRT_2);
    let lines = [
        ((x0 + r, y0), (x1 - r, y0)),
        ((x1, y0 + r), (x1, y1 - r)),
        ((x1 - r, y1), (x0 + r, y1)),
        ((x0, y1 - r), (x0, y0 + r)),
    ];
    for (a, b) in lines {
        let _ = writeln!(s, "  (gr_line (start {} {}) (end {} {}) (stroke (width 0.1) (type default)) (layer \"Edge.Cuts\"))", a.0, a.1, b.0, b.1);
    }
    let arcs = [
        ((x1 - r, y0), (x1 - k, y0 + k), (x1, y0 + r)),
        ((x1, y1 - r), (x1 - k, y1 - k), (x1 - r, y1)),
        ((x0 + r, y1), (x0 + k, y1 - k), (x0, y1 - r)),
        ((x0, y0 + r), (x0 + k, y0 + k), (x0 + r, y0)),
    ];
    for (a, m, b) in arcs {
        let _ = writeln!(
            s,
            "  (gr_arc (start {} {}) (mid {:.4} {:.4}) (end {} {}) (stroke (width 0.1) (type default)) (layer \"Edge.Cuts\"))",
            a.0, a.1, m.0, m.1, b.0, b.1
        );
    }

    // Silkscreen texts.
    s.push_str("  (gr_text \"KICAD 3DXPLORER\" (at 147 141.2 0) (layer \"F.SilkS\") (effects (font (size 1.6 1.6) (thickness 0.25))))\n");
    s.push_str("  (gr_text \"REV A  2026\" (at 147 103.6 0) (layer \"F.SilkS\") (effects (font (size 1 1) (thickness 0.15))))\n");
    s.push_str("  (gr_text \"LATO INFERIORE\" (at 147 140 0) (layer \"B.SilkS\") (effects (font (size 1.6 1.6) (thickness 0.25)) (justify mirror)))\n");
    s.push_str("  (gr_text \"GND\" (at 110.3 109.2 0) (layer \"F.SilkS\") (effects (font (size 0.8 0.8) (thickness 0.12))))\n");
    s.push_str("  (gr_rect (start 145.5 107.5) (end 164.5 117) (stroke (width 0.12) (type default)) (fill none) (layer \"F.SilkS\"))\n");

    for f in &fps {
        f.emit(&mut s);
    }

    // Tracks on the top copper.
    let top: &[((f64, f64), (f64, f64), f64)] = &[
        ((112.54, 113.0), (116.0, 113.0), 0.25),
        ((116.0, 113.0), (122.0, 119.0), 0.25),
        ((122.0, 119.0), (130.75, 119.2), 0.25),
        ((112.54, 115.54), (115.5, 115.54), 0.25),
        ((115.5, 115.54), (120.76, 120.8), 0.25),
        ((120.76, 120.8), (130.75, 120.8), 0.25),
        ((112.54, 118.08), (115.0, 118.08), 0.25),
        ((115.0, 118.08), (118.32, 121.4), 0.25),
        ((118.32, 121.4), (130.75, 121.6), 0.25),
        ((112.54, 120.62), (130.75, 122.4), 0.25),
        ((139.25, 119.2), (145.0, 119.2), 0.25),
        ((145.0, 119.2), (152.5, 111.7), 0.25),
        ((152.5, 111.7), (153.095, 109.525), 0.25),
        ((139.25, 120.0), (146.0, 120.0), 0.25),
        ((146.0, 120.0), (149.0, 122.05), 0.25),
        ((139.25, 120.8), (147.5, 120.8), 0.25),
        ((147.5, 120.8), (152.0, 122.05), 0.25),
        ((135.4, 126.25), (135.4, 129.0), 0.25),
        ((135.4, 129.0), (133.9, 132.4), 0.25),
        ((134.6, 126.25), (134.6, 128.0), 0.25),
        ((136.1, 133.2), (140.0, 133.225), 0.25),
        ((133.9, 134.8), (130.0, 134.775), 0.25),
        ((149.0, 123.95), (149.0, 128.0), 0.25),
        ((149.0, 128.0), (149.05, 131.0), 0.25),
        ((152.0, 123.95), (152.0, 133.0), 0.25),
        ((152.0, 133.0), (149.05, 135.0), 0.25),
        ((159.0, 130.0), (155.0, 126.0), 0.3),
        ((155.0, 126.0), (155.0, 123.95), 0.3),
        ((112.0, 138.0), (112.0, 133.0), 0.6),
        ((112.0, 133.0), (119.0, 126.0), 0.6),
        ((119.0, 126.0), (127.5, 126.0), 0.6),
        ((127.5, 126.0), (127.5, 128.55), 0.6),
        ((114.5, 138.0), (116.0, 136.5), 0.6),
        ((116.0, 136.5), (126.0, 136.5), 0.6),
        ((126.0, 136.5), (126.6, 129.5), 0.6),
    ];
    for (a, b, w) in top {
        let _ = writeln!(s, "  (segment (start {} {}) (end {} {}) (width {w}) (layer \"F.Cu\") (net 1))", a.0, a.1, b.0, b.1);
    }
    // A few tracks on the bottom and vias between layers.
    let bottom: &[((f64, f64), (f64, f64), f64)] = &[
        ((144.0, 126.0), (160.0, 126.0), 0.3),
        ((160.0, 126.0), (165.5, 120.5), 0.3),
        ((126.0, 110.0), (140.0, 110.0), 0.3),
        ((140.0, 110.0), (144.0, 106.0), 0.3),
    ];
    for (a, b, w) in bottom {
        let _ = writeln!(s, "  (segment (start {} {}) (end {} {}) (width {w}) (layer \"B.Cu\") (net 2))", a.0, a.1, b.0, b.1);
    }
    for (x, y) in [(144.0, 126.0), (165.5, 120.5), (126.0, 110.0), (144.0, 106.0), (131.0, 127.0), (139.0, 127.0), (131.0, 117.0), (139.0, 117.0), (118.0, 131.0), (160.0, 138.5)] {
        let _ = writeln!(s, "  (via (at {x} {y}) (size 0.8) (drill 0.4) (layers \"F.Cu\" \"B.Cu\") (net 1))");
    }

    // Ground pour on the bottom copper.
    s.push_str("  (zone (net 3) (net_name \"GND\") (layer \"B.Cu\") (hatch edge 0.5) (connect_pads (clearance 0.5)) (min_thickness 0.25)\n");
    s.push_str("    (polygon (pts (xy 100.5 100.5) (xy 169.5 100.5) (xy 169.5 144.5) (xy 100.5 144.5)))\n");
    s.push_str("    (filled_polygon (layer \"B.Cu\") (pts (xy 101 101.5) (xy 101.5 101) (xy 168.5 101) (xy 169 101.5) (xy 169 143.5) (xy 168.5 144) (xy 101.5 144) (xy 101 143.5)))\n");
    s.push_str("  )\n");
    s.push_str(")\n");
    s
}
