//! Draw-list: один список примитивов — три бэкенда (экран / SVG / PNG).

use egui::{Color32, Pos2, Stroke};

#[derive(Clone, Copy)]
pub struct Col(pub u8, pub u8, pub u8, pub u8);

pub const CYAN: Col = Col(185, 206, 221, 255);
pub const RED: Col = Col(241, 134, 128, 255);
pub const AMBER: Col = Col(230, 197, 138, 255);
pub const VIOLET: Col = Col(193, 172, 212, 255);
pub const TEAL: Col = Col(98, 204, 167, 255);
pub const INK: Col = Col(238, 238, 238, 255);
pub const DIMC: Col = Col(75, 75, 75, 255);

impl Col {
    pub fn parse(s: &str) -> Col {
        let (name, a) = match s.split_once(':') {
            Some((n, a)) => (n, a.parse::<f32>().unwrap_or(1.0)),
            None => (s, 1.0),
        };
        let b = match name {
            "cyan" => CYAN,
            "red" => RED,
            "amber" => AMBER,
            "violet" => VIOLET,
            "teal" => TEAL,
            "dim" => DIMC,
            _ => INK,
        };
        Col(b.0, b.1, b.2, (a.clamp(0.0, 1.0) * 255.0) as u8)
    }
    pub fn alpha(self, f: f32) -> Col {
        Col(
            self.0,
            self.1,
            self.2,
            (self.3 as f32 * f.clamp(0.0, 1.0)) as u8,
        )
    }
    pub fn egui(self) -> Color32 {
        Color32::from_rgba_unmultiplied(self.0, self.1, self.2, self.3)
    }
    pub fn css(self) -> String {
        format!(
            "rgba({},{},{},{:.3})",
            self.0,
            self.1,
            self.2,
            self.3 as f32 / 255.0
        )
    }
}

pub const DASH: &[f32] = &[6.0, 5.0];
pub const DASHDOT: &[f32] = &[14.0, 4.0, 3.0, 4.0];
pub const AUXD: &[f32] = &[3.0, 4.0];

pub fn dash_pattern(style: Option<&str>) -> Option<&'static [f32]> {
    match style {
        Some("dash") => Some(DASH),
        Some("dashdot") => Some(DASHDOT),
        Some("aux") => Some(AUXD),
        _ => None,
    }
}

pub enum Prim {
    Line {
        a: [f32; 2],
        b: [f32; 2],
        c: Col,
        w: f32,
        dash: Option<&'static [f32]>,
    },
    Poly {
        pts: Vec<[f32; 2]>,
        closed: bool,
        fill: Option<Col>,
        stroke: Option<(Col, f32)>,
    },
    Circle {
        c: [f32; 2],
        r: f32,
        fill: Option<Col>,
        stroke: Option<(Col, f32)>,
    },
    Text {
        p: [f32; 2],
        s: String,
        size: f32,
        c: Col,
    },
}

fn v2(o: Pos2, p: &[f32; 2]) -> Pos2 {
    o + egui::vec2(p[0], p[1])
}

fn dashed(p: &egui::Painter, a: Pos2, b: Pos2, w: f32, c: Color32, pat: &[f32]) {
    let d = b - a;
    let len = d.length();
    if len < 1e-3 || !len.is_finite() {
        return;
    }
    let u = d / len;
    let (mut t, mut i, mut on) = (0.0f32, 0usize, true);
    while t < len && i < 4000 {
        let seg = pat[i % pat.len()].min(len - t);
        if on {
            p.line_segment([a + u * t, a + u * (t + seg)], Stroke::new(w, c));
        }
        t += seg;
        on = !on;
        i += 1;
    }
}

pub fn draw(p: &egui::Painter, o: Pos2, prim: &Prim) {
    match prim {
        Prim::Line { a, b, c, w, dash } => {
            let (a, b) = (v2(o, a), v2(o, b));
            match dash {
                None => {
                    p.line_segment([a, b], Stroke::new(*w, c.egui()));
                }
                Some(pat) => dashed(p, a, b, *w, c.egui(), pat),
            }
        }
        Prim::Poly {
            pts,
            closed,
            fill,
            stroke,
        } => {
            if pts.len() < 2 {
                return;
            }
            p.add(egui::Shape::Path(egui::epaint::PathShape {
                points: pts.iter().map(|q| v2(o, q)).collect(),
                closed: *closed,
                fill: fill.map(|c| c.egui()).unwrap_or(Color32::TRANSPARENT),
                stroke: stroke
                    .map(|(c, w)| Stroke::new(w, c.egui()))
                    .unwrap_or(Stroke::NONE)
                    .into(),
            }));
        }
        Prim::Circle { c, r, fill, stroke } => {
            p.add(egui::Shape::Circle(egui::epaint::CircleShape {
                center: v2(o, c),
                radius: *r,
                fill: fill.map(|c| c.egui()).unwrap_or(Color32::TRANSPARENT),
                stroke: stroke
                    .map(|(c, w)| Stroke::new(w, c.egui()))
                    .unwrap_or(Stroke::NONE)
                    .into(),
            }));
        }
        Prim::Text { p: pos, s, size, c } => {
            p.text(
                v2(o, pos),
                egui::Align2::CENTER_CENTER,
                s.clone(),
                egui::FontId::proportional(*size),
                c.egui(),
            );
        }
    }
}

pub fn grid(p: &egui::Painter, r: egui::Rect) {
    let minor = Color32::from_rgb(31, 31, 31);
    let major = Color32::from_rgb(42, 42, 42);
    let n = ((r.width() / 24.0) as usize) + 1;
    let m = ((r.height() / 24.0) as usize) + 1;
    for i in 0..=n {
        let x = r.left() + i as f32 * 24.0;
        let c = if i % 5 == 0 { major } else { minor };
        p.line_segment(
            [egui::pos2(x, r.top()), egui::pos2(x, r.bottom())],
            Stroke::new(0.7_f32, c),
        );
    }
    for i in 0..=m {
        let y = r.top() + i as f32 * 24.0;
        let c = if i % 5 == 0 { major } else { minor };
        p.line_segment(
            [egui::pos2(r.left(), y), egui::pos2(r.right(), y)],
            Stroke::new(0.7_f32, c),
        );
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn svg(prims: &[Prim], w: f32, h: f32) -> String {
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n\
         <defs><pattern id=\"g\" width=\"120\" height=\"120\" patternUnits=\"userSpaceOnUse\">\
         <path d=\"M24 0V120M48 0V120M72 0V120M96 0V120M0 24H120M0 48H120M0 72H120M0 96H120\" stroke=\"#1f1f1f\" stroke-width=\"0.7\" fill=\"none\"/>\
         <path d=\"M0 0H120M0 0V120\" stroke=\"#2a2a2a\" stroke-width=\"1\" fill=\"none\"/></pattern></defs>\n\
         <rect width=\"{w}\" height=\"{h}\" fill=\"#181818\"/><rect width=\"{w}\" height=\"{h}\" fill=\"url(#g)\"/>\n");
    for pr in prims {
        match pr {
            Prim::Line { a, b, c, w, dash } => {
                s += &format!(
                    "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{w}\"",
                    a[0], a[1], b[0], b[1], c.css());
                if let Some(pat) = dash {
                    let ds: Vec<String> = pat.iter().map(|x| x.to_string()).collect();
                    s += &format!(" stroke-dasharray=\"{}\"", ds.join(" "));
                }
                s += "/>\n";
            }
            Prim::Poly {
                pts,
                closed,
                fill,
                stroke,
            } => {
                if pts.len() < 2 {
                    continue;
                }
                let ps: Vec<String> = pts
                    .iter()
                    .map(|q| format!("{:.2},{:.2}", q[0], q[1]))
                    .collect();
                let tag = if *closed { "polygon" } else { "polyline" };
                s += &format!(
                    "<{tag} points=\"{}\" fill=\"{}\"",
                    ps.join(" "),
                    fill.map(|c| c.css()).unwrap_or_else(|| "none".into())
                );
                if let Some((c, w)) = stroke {
                    s += &format!(" stroke=\"{}\" stroke-width=\"{w}\"", c.css());
                }
                s += "/>\n";
            }
            Prim::Circle { c, r, fill, stroke } => {
                s += &format!(
                    "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{r:.2}\" fill=\"{}\"",
                    c[0],
                    c[1],
                    fill.map(|c| c.css()).unwrap_or_else(|| "none".into())
                );
                if let Some((c, w)) = stroke {
                    s += &format!(" stroke=\"{}\" stroke-width=\"{w}\"", c.css());
                }
                s += "/>\n";
            }
            Prim::Text { p, s: t, size, c } => {
                s += &format!(
                    "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"Georgia,'Times New Roman','Liberation Serif','DejaVu Serif',serif\" \
                     font-style=\"italic\" font-size=\"{size}\" fill=\"{}\" text-anchor=\"middle\" \
                     dominant-baseline=\"central\">{}</text>\n",
                    p[0], p[1], c.css(), esc(t));
            }
        }
    }
    s += "</svg>";
    s
}

pub fn png(svg: &str, path: &std::path::Path, scale: u32) -> Result<(), String> {
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_str(svg, &opt).map_err(|e| e.to_string())?;
    let sz = tree.size();
    let mut pm = resvg::tiny_skia::Pixmap::new(
        (sz.width() * scale as f32) as u32,
        (sz.height() * scale as f32) as u32,
    )
    .ok_or("не удалось создать pixmap")?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale as f32, scale as f32),
        &mut pm.as_mut(),
    );
    pm.save_png(path).map_err(|e| e.to_string())
}
