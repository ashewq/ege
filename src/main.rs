#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod exact;
mod expr;
mod geom;
mod latex;
mod mathtex;
mod paint;
mod scene;

use egui::{Color32, RichText};
use geom::{ScanCache, View};
use scene::{Mode, Scene};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

const SCENES: [(&str, &str); 4] = [
    ("№14 · Тетраэдр", include_str!("../scenes/task14.json")),
    ("№16 · Кредит", include_str!("../scenes/task16.json")),
    ("№17 · Касательные", include_str!("../scenes/task17.json")),
    ("№18 · Параметр", include_str!("../scenes/task18.json")),
];

const DIGITS: [egui::Key; 9] = [
    egui::Key::Num1,
    egui::Key::Num2,
    egui::Key::Num3,
    egui::Key::Num4,
    egui::Key::Num5,
    egui::Key::Num6,
    egui::Key::Num7,
    egui::Key::Num8,
    egui::Key::Num9,
];

fn hash_str(s: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn install_fonts(ctx: &egui::Context) {
    const REGULAR: &[&str] = &[
        "/System/Library/Fonts/Supplemental/Times New Roman.ttf",
        "/System/Library/Fonts/Supplemental/STIXTwoText.ttf",
        "/System/Library/Fonts/Supplemental/STIXGeneral.otf",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/System/Library/Fonts/Geneva.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
        "C:\\Windows\\Fonts\\times.ttf",
    ];
    const BOLD: &[&str] = &[
        "/System/Library/Fonts/Supplemental/Times New Roman Bold.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf",
        "C:\\Windows\\Fonts\\timesbd.ttf",
    ];
    let mut fonts = egui::FontDefinitions::default();
    let mut reg = Vec::new();
    for (i, p) in REGULAR.iter().enumerate() {
        if let Ok(b) = std::fs::read(p) {
            let n = format!("sysreg{i}");
            fonts
                .font_data
                .insert(n.clone(), egui::FontData::from_owned(b).into());
            reg.push(n);
        }
    }
    let mut bold = Vec::new();
    for (i, p) in BOLD.iter().enumerate() {
        if let Ok(b) = std::fs::read(p) {
            let n = format!("sysbold{i}");
            fonts
                .font_data
                .insert(n.clone(), egui::FontData::from_owned(b).into());
            bold.push(n);
        }
    }
    if bold.is_empty() {
        bold = reg.clone();
    }
    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        if let Some(list) = fonts.families.get_mut(&fam) {
            for n in &reg {
                list.push(n.clone());
            }
        }
    }
    let mut bf = bold;
    bf.extend(reg.iter().cloned());
    fonts
        .families
        .insert(egui::FontFamily::Name(std::sync::Arc::from("bpbold")), bf);
    ctx.set_fonts(fonts);
}

#[derive(Serialize, Deserialize, Clone)]
struct Persist {
    src: String,
    idx: usize,
    params: HashMap<String, f64>,
    layers: HashMap<String, bool>,
    rot: [[f64; 3]; 3],
    zoom: f32,
    pan: [f32; 2],
    auto: bool,
    #[serde(default)]
    show_proof: bool,
}

impl Default for Persist {
    fn default() -> Self {
        let src = SCENES[0].1.to_string();
        let sc: Scene = serde_json::from_str(&src).expect("builtin scene 14");
        Persist {
            params: sc
                .params
                .iter()
                .map(|p| (p.id.clone(), p.default))
                .collect(),
            layers: sc.layers.iter().map(|l| (l.id.clone(), l.on)).collect(),
            src,
            idx: 0,
            rot: geom::mat_yaw_pitch(-34.0, 22.0),
            zoom: 1.0,
            pan: [0.0, 0.0],
            auto: false,
            show_proof: false,
        }
    }
}

/// Состояние захвата вершины.
struct Grab {
    point: String,
    /// (id параметра, градиент экранной позиции по этому параметру)
    grads: Vec<(String, [f32; 2])>,
    fit: (f32, [f64; 3]),
}

struct App {
    p: Persist,
    scene: Option<Scene>,
    scene_hash: u64,
    msg: Option<String>,
    hl: Vec<String>,
    prims: Vec<paint::Prim>,
    canvas: (f32, f32),
    cache: ScanCache,
    show_proof: bool,
    grab: Option<Grab>,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        install_fonts(&cc.egui_ctx);
        let mut p: Persist = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        if serde_json::from_str::<Scene>(&p.src).is_err() {
            p = Persist::default();
        }
        let scene: Option<Scene> = serde_json::from_str(&p.src).ok();
        let scene_hash = hash_str(&p.src);
        App {
            p,
            scene,
            scene_hash,
            msg: None,
            hl: vec![],
            prims: vec![],
            canvas: (900.0, 720.0),
            cache: ScanCache::default(),
            show_proof: false,
            grab: None,
        }
    }

    fn load(&mut self, src: String, idx: usize) {
        match serde_json::from_str::<Scene>(&src) {
            Ok(sc) => {
                self.p.params = sc
                    .params
                    .iter()
                    .map(|q| (q.id.clone(), q.default))
                    .collect();
                self.p.layers = sc.layers.iter().map(|l| (l.id.clone(), l.on)).collect();
                self.scene_hash = hash_str(&src);
                self.p.src = src;
                self.p.idx = idx;
                self.scene = Some(sc);
                self.cache = ScanCache::default();
                self.msg = Some("Сцена загружена ✓".into());
            }
            Err(e) => self.msg = Some(format!("Ошибка JSON: {e}")),
        }
    }

    fn reset_view(&mut self) {
        self.p.rot = geom::mat_yaw_pitch(-34.0, 22.0);
        self.p.zoom = 1.0;
        self.p.pan = [0.0, 0.0];
    }

    fn export_svg(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("drawing.svg")
            .add_filter("SVG", &["svg"])
            .save_file()
        {
            let s = paint::svg(&self.prims, self.canvas.0, self.canvas.1);
            self.msg = Some(match std::fs::write(&path, s) {
                Ok(_) => format!("SVG: {}", path.display()),
                Err(e) => format!("Ошибка записи: {e}"),
            });
        }
    }

    fn export_png(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("drawing.png")
            .add_filter("PNG", &["png"])
            .save_file()
        {
            let s = paint::svg(&self.prims, self.canvas.0, self.canvas.1);
            self.msg = Some(match paint::png(&s, &path, 2) {
                Ok(_) => format!("PNG: {}", path.display()),
                Err(e) => format!("Ошибка PNG: {e}"),
            });
        }
    }

    fn build_tex(&self, sc: &Scene, png_name: &str, rows: &[geom::Row]) -> String {
        let mut tex = String::new();
        tex.push_str("\\documentclass[12pt,a4paper]{article}\n");
        tex.push_str("\\usepackage{fontspec}\n");
        tex.push_str("\\setmainfont{Times New Roman}\n");
        tex.push_str("\\usepackage[russian]{babel}\n");
        tex.push_str("\\usepackage{amsmath,amssymb,amsfonts}\n");
        tex.push_str("\\usepackage{geometry}\n");
        tex.push_str("\\geometry{a4paper, margin=2cm}\n");
        tex.push_str("\\usepackage{graphicx}\n");
        tex.push_str("\\usepackage{xcolor}\n");
        tex.push_str("\\usepackage{longtable}\n");
        tex.push_str("\\begin{document}\n\n");

        tex.push_str("\\begin{center}\\Large\\textbf{");
        tex.push_str(&latex::to_tex(&sc.title));
        tex.push_str("}\\end{center}\n\n");

        if let Some(problem) = &sc.problem {
            tex.push_str("\\section*{Условие}\n");
            tex.push_str(&latex::to_tex(problem));
            tex.push_str("\n\n");
        }

        if !png_name.is_empty() {
            tex.push_str("\\begin{center}\n");
            tex.push_str(&format!(
                "\\includegraphics[width=0.8\\textwidth]{{{}}}\n",
                png_name
            ));
            tex.push_str("\\end{center}\n\n");
        }

        if let Some(proof) = &sc.proof {
            tex.push_str("\\section*{Решение}\n");
            tex.push_str(&convert_proof_to_latex(proof));
            tex.push_str("\n\n");
        }

        if !rows.is_empty() {
            tex.push_str("\\section*{Вычисления}\n\\begin{itemize}\n");
            for r in rows {
                let nm = if r.answer {
                    format!("\\textbf{{{}}}", r.name)
                } else {
                    r.name.clone()
                };
                tex.push_str(&format!("  \\item {}: {}  ({})\n", nm, r.exact, r.approx));
            }
            tex.push_str("\\end{itemize}\n\n");
        }

        tex.push_str("\\end{document}\n");
        tex
    }

    fn export_tex(&mut self, rows: &[geom::Row]) {
        let sc = match &self.scene {
            Some(s) => s.clone(),
            None => {
                self.msg = Some("Нет сцены".into());
                return;
            }
        };
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("solution.tex")
            .add_filter("LaTeX", &["tex"])
            .save_file()
        {
            let png_path = path.with_extension("png");
            let s = paint::svg(&self.prims, self.canvas.0, self.canvas.1);
            let _ = paint::png(&s, &png_path, 2);
            let tex = self.build_tex(&sc, &png_path.file_name().unwrap().to_string_lossy(), rows);
            self.msg = Some(match std::fs::write(&path, &tex) {
                Ok(_) => format!("TeX: {}", path.display()),
                Err(e) => format!("Ошибка: {e}"),
            });
        }
    }

    fn export_pdf(&mut self, rows: &[geom::Row]) {
        let sc = match &self.scene {
            Some(s) => s.clone(),
            None => {
                self.msg = Some("Нет сцены".into());
                return;
            }
        };
        let Some(pdf_path) = rfd::FileDialog::new()
            .set_file_name("solution.pdf")
            .add_filter("PDF", &["pdf"])
            .save_file()
        else {
            return;
        };

        let tex_path = pdf_path.with_extension("tex");
        let png_path = pdf_path.with_extension("png");
        let s = paint::svg(&self.prims, self.canvas.0, self.canvas.1);
        let _ = paint::png(&s, &png_path, 2);
        let tex = self.build_tex(&sc, &png_path.file_name().unwrap().to_string_lossy(), rows);
        if let Err(e) = std::fs::write(&tex_path, &tex) {
            self.msg = Some(format!("Ошибка записи .tex: {e}"));
            return;
        }

        let dir = tex_path.parent().unwrap_or(std::path::Path::new("."));
        let stem = tex_path.file_stem().unwrap().to_string_lossy().to_string();
        let out = dir.join(format!("{stem}.pdf"));

        let mut last_err = String::new();
        for exe in ["xelatex", "lualatex", "tectonic"] {
            let mut cmd = std::process::Command::new(exe);
            cmd.current_dir(dir);
            if exe != "tectonic" {
                cmd.args(["-interaction=nonstopmode", "-halt-on-error", "-no-pdf"]);
                cmd.arg("-output-directory").arg(dir);
            }
            cmd.arg(&tex_path);
            match cmd.output() {
                Ok(o) if o.status.success() && out.exists() => {
                    if out != pdf_path {
                        let _ = std::fs::rename(&out, &pdf_path);
                    }
                    self.msg = Some(format!("PDF: {}", pdf_path.display()));
                    return;
                }
                Ok(o) => {
                    last_err = String::from_utf8_lossy(&o.stderr)
                        .lines()
                        .last()
                        .unwrap_or("")
                        .to_string()
                }
                Err(_) => last_err = format!("{exe} не найден в PATH"),
            }
        }
        self.msg = Some(format!(
            "PDF не собран ({}.tex сохранён): {}",
            stem, last_err
        ));
    }

    fn reading_view(&self, ctx: &egui::Context, sc: &Scene, rows: &[geom::Row]) {
        let ink = Color32::from_rgb(217, 237, 255);
        let ink_soft = Color32::from_rgb(188, 217, 242);
        let muted = Color32::from_rgb(95, 135, 168);
        let cyan = Color32::from_rgb(127, 216, 255);
        let math = Color32::from_rgb(158, 224, 255);
        let head = Color32::from_rgb(255, 200, 87);
        let red_l = Color32::from_rgb(255, 141, 153);
        let bold_fam = egui::FontFamily::Name(std::sync::Arc::from("bpbold"));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(10, 24, 48)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("reading")
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        let avail = ui.available_width();
                        let col = avail.min(780.0);
                        let margin = ((avail - col) / 2.0).max(16.0);
                        ui.add_space(20.0);
                        ui.horizontal(|ui| {
                            ui.add_space(margin);
                            ui.vertical(|ui| {
                                ui.set_width(col);
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 7.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(latex::to_unicode(&sc.title))
                                            .size(19.0)
                                            .family(bold_fam.clone())
                                            .color(Color32::from_rgb(232, 244, 255)),
                                    );
                                    ui.label(
                                        RichText::new("решение · EMG").size(11.0).color(muted),
                                    );
                                });
                                ui.add_space(10.0);
                                if let Some(problem) = &sc.problem {
                                    egui::Frame::new()
                                        .fill(Color32::from_rgb(13, 30, 54))
                                        .stroke(egui::Stroke::new(
                                            1.0_f32,
                                            Color32::from_rgb(43, 93, 143),
                                        ))
                                        .inner_margin(egui::Margin {
                                            left: 14,
                                            right: 14,
                                            top: 12,
                                            bottom: 12,
                                        })
                                        .show(ui, |ui| {
                                            ui.set_width(col - 28.0);
                                            ui.label(
                                                RichText::new("УСЛОВИЕ")
                                                    .size(11.0)
                                                    .color(cyan)
                                                    .family(bold_fam.clone()),
                                            );
                                            for line in problem.split('\n') {
                                                if line.trim().is_empty() {
                                                    continue;
                                                }
                                                ui.label(latex::rich_job(
                                                    line, 14.0, ink_soft, math, &bold_fam,
                                                ));
                                            }
                                        });
                                    ui.add_space(6.0);
                                }
                                if let Some(proof) = &sc.proof {
                                    for b in latex::blocks(proof) {
                                        match b {
                                            latex::Block::Gap => {
                                                ui.add_space(4.0);
                                            }
                                            latex::Block::Heading(h) => {
                                                ui.add_space(8.0);
                                                ui.label(latex::rich_job(
                                                    &h, 15.0, head, math, &bold_fam,
                                                ));
                                            }
                                            latex::Block::Math(m) => {
                                                ui.add_space(3.0);
                                                let b = mathtex::layout_math(ctx, &m, 17.0);
                                                ui.vertical_centered(|ui| {
                                                    let (r, _) = ui.allocate_exact_size(
                                                        egui::vec2(
                                                            b.w.min(col - 8.0),
                                                            b.a + b.d + 8.0,
                                                        ),
                                                        egui::Sense::hover(),
                                                    );
                                                    let base = egui::Pos2::new(
                                                        r.left(),
                                                        r.top() + 4.0 + b.a,
                                                    );
                                                    mathtex::paint_box(
                                                        ui.painter(),
                                                        ctx,
                                                        base,
                                                        &b,
                                                        math,
                                                    );
                                                });
                                                ui.add_space(3.0);
                                            }
                                            latex::Block::Para(p) => {
                                                ui.label(latex::rich_job(
                                                    &p, 14.0, ink, math, &bold_fam,
                                                ));
                                            }
                                            latex::Block::Table(trows) => {
                                                ui.add_space(4.0);
                                                egui::Grid::new("proof_table")
                                                    .striped(true)
                                                    .spacing([18.0, 6.0])
                                                    .show(ui, |ui| {
                                                        for (ri, row) in trows.iter().enumerate() {
                                                            for cell in row {
                                                                let c = if ri == 0 {
                                                                    cyan
                                                                } else {
                                                                    ink_soft
                                                                };
                                                                ui.label(latex::rich_job(
                                                                    cell, 12.5, c, math, &bold_fam,
                                                                ));
                                                            }
                                                            ui.end_row();
                                                        }
                                                    });
                                                ui.add_space(4.0);
                                            }
                                        }
                                    }
                                } else {
                                    ui.label(
                                        RichText::new("Решение не приложено.")
                                            .size(14.0)
                                            .color(muted),
                                    );
                                }
                                if let Some(ans) = rows.iter().find(|r| r.answer) {
                                    ui.add_space(8.0);
                                    egui::Frame::new()
                                        .fill(Color32::from_rgb(40, 17, 25))
                                        .stroke(egui::Stroke::new(
                                            1.5_f32,
                                            Color32::from_rgb(255, 84, 104),
                                        ))
                                        .inner_margin(egui::Margin {
                                            left: 14,
                                            right: 14,
                                            top: 10,
                                            bottom: 10,
                                        })
                                        .show(ui, |ui| {
                                            ui.set_width(col - 31.0);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    RichText::new("ОТВЕТ:")
                                                        .size(15.0)
                                                        .color(red_l)
                                                        .family(bold_fam.clone()),
                                                );
                                                ui.label(
                                                    RichText::new(ans.exact.clone())
                                                        .size(17.0)
                                                        .color(red_l)
                                                        .family(bold_fam.clone()),
                                                );
                                                ui.label(
                                                    RichText::new(ans.approx.clone())
                                                        .size(12.0)
                                                        .color(muted),
                                                );
                                            });
                                        });
                                }
                                ui.add_space(12.0);
                                ui.label(
                                    RichText::new("Вычисления")
                                        .size(15.0)
                                        .color(Color32::from_rgb(191, 226, 255))
                                        .family(bold_fam.clone()),
                                );
                                for row in rows {
                                    ui.horizontal(|ui| {
                                        let nm = if row.answer {
                                            format!("★ {}", row.name)
                                        } else {
                                            row.name.clone()
                                        };
                                        ui.label(latex::rich_job(
                                            &nm, 13.0, ink_soft, math, &bold_fam,
                                        ));
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.monospace(
                                                    RichText::new(row.approx.clone())
                                                        .size(11.0)
                                                        .color(muted),
                                                );
                                                let c = if row.answer { red_l } else { cyan };
                                                ui.label(
                                                    RichText::new(row.exact.clone())
                                                        .size(14.0)
                                                        .color(c),
                                                );
                                            },
                                        );
                                    });
                                }
                                ui.add_space(10.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new("Esc — вернуться к чертежу")
                                            .size(11.0)
                                            .color(muted),
                                    );
                                });
                                ui.add_space(26.0);
                            });
                            ui.add_space(margin);
                        });
                    });
            });
    }
}

fn convert_proof_to_latex(proof: &str) -> String {
    let mut result = String::new();
    for block in latex::blocks(proof) {
        match block {
            latex::Block::Gap => {
                result.push_str("\n\n");
            }
            latex::Block::Heading(h) => {
                result.push_str(&format!("\\subsection*{{{}}}\n\n", latex::to_tex(&h)));
            }
            latex::Block::Para(p) => {
                let text = latex::to_tex(&p);
                let mut out = String::new();
                let mut in_bold = false;
                let mut chars = text.chars().peekable();
                while let Some(c) = chars.next() {
                    if c == '*' {
                        if chars.peek() == Some(&'*') {
                            chars.next();
                            if in_bold {
                                out.push('}');
                                in_bold = false;
                            } else {
                                out.push_str("\\textbf{");
                                in_bold = true;
                            }
                        } else {
                            out.push(c);
                        }
                    } else {
                        out.push(c);
                    }
                }
                if in_bold {
                    out.push('}');
                }
                result.push_str(&out);
                result.push_str("\n\n");
            }
            latex::Block::Math(m) => {
                result.push_str(&format!("$$\n{}\n$$\n\n", m));
            }
            latex::Block::Table(rows) => {
                let cols = rows.first().map(|r| r.len()).unwrap_or(1);
                result.push_str("\\begin{tabular}{|");
                for _ in 0..cols {
                    result.push_str("l|");
                }
                result.push_str("}\n\\hline\n");
                for row in &rows {
                    let cells: Vec<String> = row.iter().map(|c| latex::to_tex(c)).collect();
                    result.push_str(&cells.join(" & "));
                    result.push_str(" \\\\\n\\hline\n");
                }
                result.push_str("\\end{tabular}\n\n");
            }
        }
    }
    result
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.p);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let events = ctx.input(|i| i.events.clone());
        let mut zoom_key = 0.0f32;
        for ev in events {
            match ev {
                egui::Event::Paste(t) => {
                    let t = t.trim().to_string();
                    if t.starts_with('{') {
                        self.load(t, usize::MAX);
                    }
                }
                egui::Event::Text(t) => match t.as_str() {
                    "+" | "=" => zoom_key = 1.25,
                    "-" => zoom_key = 0.8,
                    _ => {}
                },
                _ => {}
            }
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            let text = f
                .bytes
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .or_else(|| f.path.and_then(|p| std::fs::read_to_string(p).ok()));
            if let Some(t) = text {
                self.load(t, usize::MAX);
            }
        }

        let sc = match &self.scene {
            Some(s) => s.clone(),
            None => return,
        };
        let mode3d = sc.mode == Mode::D3;

        if !ctx.wants_keyboard_input() {
            let (kr, ksp, ke, kp, kt, ks, kesc) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::R),
                    i.key_pressed(egui::Key::Space),
                    i.key_pressed(egui::Key::E),
                    i.key_pressed(egui::Key::P),
                    i.key_pressed(egui::Key::T),
                    i.key_pressed(egui::Key::S),
                    i.key_pressed(egui::Key::Escape),
                )
            });
            let ar = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowLeft),
                    i.key_pressed(egui::Key::ArrowRight),
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                )
            });
            let digits: Vec<usize> = (0..9)
                .filter(|n| ctx.input(|i| i.key_pressed(DIGITS[*n])))
                .collect();
            if kr {
                self.reset_view();
            }
            if ksp && mode3d {
                self.p.auto = !self.p.auto;
            }
            if ke {
                self.export_svg();
            }
            if kp {
                self.export_png();
            }
            if kt {
                let next = if self.p.idx + 1 < SCENES.len() {
                    self.p.idx + 1
                } else {
                    0
                };
                self.load(SCENES[next].1.to_string(), next);
            }
            if ks {
                self.show_proof = !self.show_proof;
            }
            if kesc && self.show_proof {
                self.show_proof = false;
            }
            if zoom_key != 0.0 {
                self.p.zoom = (self.p.zoom * zoom_key).clamp(0.25, 10.0);
            }
            let dx = (ar.1 as i32 - ar.0 as i32) as f32;
            let dy = (ar.3 as i32 - ar.2 as i32) as f32;
            if dx != 0.0 || dy != 0.0 {
                if mode3d {
                    let t = geom::mat_mul(
                        &geom::mat_rot_x(((dy * 6.0) as f64).to_radians()),
                        &geom::mat_rot_y(((dx * 6.0) as f64).to_radians()),
                    );
                    self.p.rot = geom::mat_mul(&t, &self.p.rot);
                } else {
                    self.p.pan[0] += dx * 30.0;
                    self.p.pan[1] += dy * 30.0;
                }
            }
            for n in digits {
                if let Some(l) = sc.layers.get(n) {
                    let e = self.p.layers.entry(l.id.clone()).or_insert(l.on);
                    *e = !*e;
                }
            }
        }

        if self.p.auto && mode3d {
            let dt = ctx.input(|i| i.stable_dt);
            let ry = geom::mat_rot_y(((dt * 24.0) as f64).to_radians());
            self.p.rot = geom::mat_mul(&ry, &self.p.rot);
            ctx.request_repaint();
        }

        let view = View {
            rot: self.p.rot,
            zoom: self.p.zoom,
            pan: self.p.pan,
            fit_lock: self.grab.as_ref().map(|g| g.fit),
        };
        let built = geom::build(
            &sc,
            self.scene_hash,
            &self.p.params,
            &self.p.layers,
            &view,
            self.canvas,
            &self.hl,
            &mut self.cache,
        );
        self.prims = built.prims;
        let rows = built.rows;
        let snaps = built.snaps;
        let geom_err = built.err;
        let handles = built.handles;
        let cur_fit = built.fit;
        self.show_proof = self.p.show_proof;

        egui::TopBottomPanel::top("bar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("EMG");
                ui.separator();
                let cur = if self.p.idx < SCENES.len() {
                    SCENES[self.p.idx].0
                } else {
                    "своя сцена"
                };
                egui::ComboBox::from_id_salt("scene")
                    .selected_text(cur)
                    .show_ui(ui, |ui| {
                        for (i, (name, src)) in SCENES.iter().enumerate() {
                            if ui.selectable_label(self.p.idx == i, *name).clicked() {
                                self.load(src.to_string(), i);
                            }
                        }
                    });
                if ui.button("Открыть…").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("JSON", &["json"])
                        .pick_file()
                    {
                        if let Ok(t) = std::fs::read_to_string(&path) {
                            self.load(t, usize::MAX);
                        }
                    }
                }
                ui.label(
                    RichText::new("⌘V / drag&drop .json")
                        .size(11.0)
                        .color(Color32::from_rgb(120, 160, 200)),
                );
                ui.separator();
                if ui.button("SVG").clicked() {
                    self.export_svg();
                }
                if ui.button("PNG").clicked() {
                    self.export_png();
                }
                if ui.button("TeX").clicked() {
                    self.export_tex(&rows);
                }
                if ui.button("PDF").clicked() {
                    self.export_pdf(&rows);
                }
                if ui.button("⟲ вид").clicked() {
                    self.reset_view();
                }
                if mode3d {
                    ui.toggle_value(&mut self.p.auto, "▶ авто");
                    for vdef in sc.views.iter() {
                        if ui.button(&vdef.name).clicked() {
                            self.p.rot = geom::mat_yaw_pitch(vdef.yaw, vdef.pitch);
                        }
                    }
                }
                ui.separator();
                if ui.selectable_label(self.show_proof, "Решение").clicked() {
                    self.show_proof = !self.show_proof;
                }
                if let Some(m) = &self.msg {
                    ui.separator();
                    ui.label(
                        RichText::new(m)
                            .size(11.0)
                            .color(Color32::from_rgb(140, 200, 255)),
                    );
                }
            });
        });

        egui::SidePanel::right("side")
            .default_width(390.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Параметры");
                    for prm in &sc.params {
                        let v = self.p.params.entry(prm.id.clone()).or_insert(prm.default);
                        ui.add(
                            egui::Slider::new(v, prm.min..=prm.max)
                                .step_by(prm.step)
                                .text(prm.name.as_deref().unwrap_or(&prm.id)),
                        );
                    }
                    if !snaps.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new("скан:")
                                    .size(12.0)
                                    .color(Color32::from_rgb(120, 160, 200)),
                            );
                            for (pid, val) in &snaps {
                                let label = crate::exact::Ex::from_f64(*val)
                                    .map(|e| e.pretty())
                                    .unwrap_or_else(|| format!("{val:.3}"));
                                if ui.button(format!("{pid} = {label}")).clicked() {
                                    self.p.params.insert(pid.clone(), *val);
                                }
                            }
                        });
                    }
                    ui.separator();
                    ui.heading("Слои");
                    for (i, l) in sc.layers.iter().enumerate() {
                        let on = self.p.layers.entry(l.id.clone()).or_insert(l.on);
                        ui.checkbox(on, format!("{}  [{}]", l.name, i + 1));
                    }
                    ui.separator();
                    ui.heading("Вычисления");
                    let mut new_hl: Option<Vec<String>> = None;
                    for row in &rows {
                        let color = if row.answer {
                            Color32::from_rgb(255, 141, 153)
                        } else {
                            Color32::from_rgb(127, 216, 255)
                        };
                        let resp = ui
                            .horizontal(|ui| {
                                let name = if row.answer {
                                    format!("★ {}", row.name)
                                } else {
                                    row.name.clone()
                                };
                                ui.label(RichText::new(name).size(13.0));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.monospace(
                                            RichText::new(&row.approx)
                                                .size(11.0)
                                                .color(Color32::from_rgb(95, 135, 168)),
                                        );
                                        ui.label(RichText::new(&row.exact).size(15.0).color(color));
                                    },
                                );
                            })
                            .response;
                        if resp.hovered() {
                            new_hl = Some(row.hl.clone());
                        }
                    }
                    self.hl = new_hl.unwrap_or_default();
                });
            });

        let mut canvas = self.canvas;
        let mut rot = self.p.rot;
        let mut pan = self.p.pan;
        let mut zoom = self.p.zoom;
        if self.show_proof {
            self.reading_view(ctx, &sc, &rows);
        } else {
            let prims = &self.prims;
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::from_rgb(10, 24, 48)))
                .show(ctx, |ui| {
                    let (resp, painter) =
                        ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
                    let rect = resp.rect;
                    // --- захват вершины ---
                    if resp.clicked_by(egui::PointerButton::Primary) {
                        if let Some(m) = ctx.input(|i| i.pointer.interact_pos()) {
                            let local = [m.x - rect.left(), m.y - rect.top()];
                            let hit = handles.iter()
                                .map(|(id, p)| (id.clone(), ((p[0]-local[0]).powi(2) + (p[1]-local[1]).powi(2)).sqrt()))
                                .filter(|(_, d)| *d < 14.0)
                                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
                            if let Some((id, _)) = hit {
                                let v0 = View {
                                    rot: self.p.rot,
                                    zoom: self.p.zoom,
                                    pan: self.p.pan,
                                    fit_lock: Some(cur_fit),
                                };
                                let mut grads = Vec::new();
                                for prm in &sc.params {
                                    let base =
                                        self.p.params.get(&prm.id).copied().unwrap_or(prm.default);
                                    let eps = (prm.step.max(1e-4)) * 0.5;
                                    let mut pp = self.p.params.clone();
                                    pp.insert(prm.id.clone(), (base + eps).clamp(prm.min, prm.max));
                                    if let Some((scr2, _, _)) =
                                        geom::probe(&sc, &pp, &v0, self.canvas)
                                    {
                                        if let (Some(p0), Some(p1)) = (
                                            handles.iter().find(|(k, _)| *k == id).map(|(_, p)| *p),
                                            scr2.get(&id).copied(),
                                        ) {
                                            let g = [
                                                (p1[0] - p0[0]) / eps as f32,
                                                (p1[1] - p0[1]) / eps as f32,
                                            ];
                                            if g[0] * g[0] + g[1] * g[1] > 1e-6 {
                                                grads.push((prm.id.clone(), g));
                                            }
                                        }
                                    }
                                }
                                if !grads.is_empty() {
                                    self.grab = Some(Grab {
                                        point: id,
                                        grads,
                                        fit: cur_fit,
                                    });
                                }
                            }
                        }
                    }
                    if resp.drag_stopped_by(egui::PointerButton::Primary)
                        || !resp.is_pointer_button_down_on()
                    {
                        self.grab = None;
                    }

                    if resp.dragged() {
                        let d = resp.drag_delta();
                        if let Some(g) = &self.grab {
                            // выбираем параметр, чей градиент лучше совпадает с движением мыши
                            let mut best: Option<(String, f64, f32)> = None;
                            for (pid, gr) in &g.grads {
                                let len2 = gr[0] * gr[0] + gr[1] * gr[1];
                                if len2 < 1e-6 {
                                    continue;
                                }
                                let dot = d.x * gr[0] + d.y * gr[1];
                                let score = dot.abs() / len2.sqrt();
                                if best.as_ref().map(|(_, _, s)| score > *s).unwrap_or(true) {
                                    best = Some((pid.clone(), (dot / len2) as f64, score));
                                }
                            }
                            if let Some((pid, delta, _)) = best {
                                if let Some(prm) = sc.params.iter().find(|p| p.id == pid) {
                                    let cur =
                                        self.p.params.get(&pid).copied().unwrap_or(prm.default);
                                    let nv = (cur + delta).clamp(prm.min, prm.max);
                                    self.p.params.insert(pid, nv);
                                }
                            }
                        } else if resp.dragged_by(egui::PointerButton::Secondary) {
                            pan[0] += d.x;
                            pan[1] += d.y;
                        } else if mode3d {
                            let t = geom::mat_mul(
                                &geom::mat_rot_x(((d.y * 0.4) as f64).to_radians()),
                                &geom::mat_rot_y(((d.x * 0.4) as f64).to_radians()),
                            );
                            rot = geom::mat_mul(&t, &rot);
                        } else {
                            pan[0] += d.x;
                            pan[1] += d.y;
                        }
                    }
                    if resp.hovered() {
                        let (scroll, zd) = ctx.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
                        if scroll != 0.0 || zd != 1.0 {
                            let f = zd * (-scroll * 0.002).exp();
                            let nz = (zoom * f).clamp(0.25, 10.0);
                            let ff = nz / zoom;
                            if !mode3d {
                                if let Some(m) = ctx.input(|i| i.pointer.hover_pos()) {
                                    let mx = m.x - rect.left() - rect.width() / 2.0;
                                    let my = m.y - rect.top() - rect.height() / 2.0;
                                    pan[0] = mx * (1.0 - ff) + pan[0] * ff;
                                    pan[1] = my * (1.0 - ff) + pan[1] * ff;
                                }
                            }
                            zoom = nz;
                        }
                    }
                    paint::grid(&painter, rect);
                    for pr in prims {
                        paint::draw(&painter, rect.min, pr);
                    }

                    // кружки-ручки на вершинах
                    for (id, p) in &handles {
                        let pos = rect.min + egui::vec2(p[0], p[1]);
                        let active = self.grab.as_ref().map(|g| g.point == *id).unwrap_or(false);
                        let hovered = ctx
                            .input(|i| i.pointer.hover_pos())
                            .map(|m| (m - pos).length() < 14.0)
                            .unwrap_or(false);
                        if active || hovered {
                            painter.circle_stroke(
                                pos,
                                11.0,
                                egui::Stroke::new(2.0, Color32::from_rgb(255, 200, 87)),
                            );
                        }
                    }

                    if let Some(e) = &geom_err {
                        painter.text(
                            rect.left_bottom() + egui::vec2(14.0, -16.0),
                            egui::Align2::LEFT_CENTER,
                            e,
                            egui::FontId::proportional(13.0),
                            Color32::from_rgb(255, 84, 104),
                        );
                    }
                    painter.text(
                        rect.left_top() + egui::vec2(14.0, 14.0),
                        egui::Align2::LEFT_CENTER,
                        if mode3d { "вершина — тянуть · ЛКМ — вращение · ПКМ — панорама · колесо — масштаб · S — решение" }
                        else { "вершина — тянуть · ЛКМ — панорама · колесо — масштаб · S — решение" },
                        egui::FontId::proportional(11.0),
                        Color32::from_rgb(95, 135, 168),
                    );
                    canvas = (rect.width(), rect.height());
                });
        }
        self.canvas = canvas;
        self.p.rot = rot;
        self.p.pan = pan;
        self.p.zoom = zoom;
        self.p.show_proof = self.show_proof;
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1320.0, 860.0])
            .with_title("EGE Math Guide"),
        ..Default::default()
    };
    eframe::run_native(
        "blueprint-studio",
        opts,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
