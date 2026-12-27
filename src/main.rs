#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod answer;
mod desk;
mod exact;
mod expr;
mod formula;
mod geom;
mod latex;
mod mathtex;
mod menu;
mod paint;
mod roots;
mod scene;
mod theme;

use egui::{Color32, RichText};
use geom::{ScanCache, View};
use scene::{Bundle, Mode, Scene};
use serde::{Deserialize, Serialize};
mod loader;
use loader::parse_any;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

const TITLE: &str = "EMG · EGE Math Guide";

const SCENES: [(&str, &str); 4] = [
    ("№14 · Тетраэдр", include_str!("../scenes/task14.json")),
    ("№17 · Ортоцентр", include_str!("../scenes/task17.json")),
    ("№18 · Параметр", include_str!("../scenes/task18.json")),
    ("№16 · Кредит", include_str!("../scenes/task16.json")),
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

const C_MUTED: Color32 = theme::SOFT;
const C_ACCENT: Color32 = theme::INK;
const C_AMBER: Color32 = theme::GREEN;

fn hash_str(s: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

#[derive(Serialize, Deserialize, Clone)]
struct Persist {
    #[serde(default)]
    lib: String,
    #[serde(default)]
    cur: usize,
    params: HashMap<String, f64>,
    layers: HashMap<String, bool>,
    rot: [[f64; 3]; 3],
    zoom: f32,
    pan: [f32; 2],
    auto: bool,
    #[serde(default)]
    show_proof: bool,
    #[serde(default)]
    show_tasks: bool,
}

impl Default for Persist {
    fn default() -> Self {
        let sc: Scene = serde_json::from_str(SCENES[0].1).expect("builtin scene 14");
        Persist {
            lib: String::new(),
            cur: 0,
            params: sc
                .params
                .iter()
                .map(|p| (p.id.clone(), p.default))
                .collect(),
            layers: sc.layers.iter().map(|l| (l.id.clone(), l.on)).collect(),
            rot: geom::mat_yaw_pitch(-34.0, 22.0),
            zoom: 1.0,
            pan: [0.0, 0.0],
            auto: false,
            show_proof: false,
            show_tasks: true,
        }
    }
}

struct Grab {
    point: String,
    grads: Vec<(String, [f32; 2])>,
    fit: (f32, [f64; 3]),
}

struct App {
    p: Persist,
    scenes: Vec<Scene>,
    hashes: Vec<u64>,
    n_builtin: usize,
    msg: Option<String>,
    hl: Vec<String>,
    prims: Vec<paint::Prim>,
    canvas: (f32, f32),
    cache: ScanCache,
    show_proof: bool,
    grab: Option<Grab>,
    show_help: bool,
    show_about: bool,
    native: Option<menu::NativeMenu>,
    menu_sig: String,
    search: String,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        theme::setup(&cc.egui_ctx);
        let p: Persist = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        let mut app = App {
            p,
            scenes: vec![],
            hashes: vec![],
            n_builtin: 0,
            msg: None,
            hl: vec![],
            prims: vec![],
            canvas: (900.0, 720.0),
            cache: ScanCache::default(),
            show_proof: false,
            grab: None,
            show_help: false,
            show_about: false,
            native: None,
            menu_sig: String::new(),
            search: String::new(),
        };
        app.rebuild();
        app.show_proof = app.p.show_proof;
        if let Some(path) = std::env::args_os()
            .nth(1)
            .map(std::path::PathBuf::from)
            .filter(|p| {
                p.extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case("json"))
            })
        {
            match std::fs::read_to_string(path)
                .map_err(|e| e.to_string())
                .and_then(|t| parse_any(&t))
            {
                Ok(list) => app.install(list),
                Err(e) => app.msg = Some(format!("Ошибка открытия JSON: {e}")),
            }
        }

        // macOS: меню можно подключить сразу
        #[cfg(target_os = "macos")]
        {
            let m = menu::NativeMenu::build();
            m.attach_macos();
            app.native = Some(m);
        }
        app
    }

    fn rebuild(&mut self) {
        let mut v: Vec<Scene> = Vec::new();
        for (_, src) in SCENES.iter() {
            if let Ok(s) = serde_json::from_str::<Scene>(src) {
                v.push(s);
            }
        }
        self.n_builtin = v.len();
        if !self.p.lib.trim().is_empty() {
            match parse_any(&self.p.lib) {
                Ok(mut u) => v.append(&mut u),
                Err(e) => self.msg = Some(format!("Сохранённый вариант повреждён: {e}")),
            }
        }
        self.hashes = v
            .iter()
            .map(|s| hash_str(&serde_json::to_string(s).unwrap_or_default()))
            .collect();
        self.scenes = v;
        if self.p.cur >= self.scenes.len() {
            self.p.cur = 0;
        }
        self.menu_sig.clear();
    }

    fn group_bounds(&self) -> (usize, usize) {
        if self.p.cur < self.n_builtin {
            (0, self.n_builtin)
        } else {
            (self.n_builtin, self.scenes.len())
        }
    }

    fn apply_scene(&mut self) {
        if let Some(sc) = self.scenes.get(self.p.cur) {
            self.p.params = sc
                .params
                .iter()
                .map(|q| (q.id.clone(), q.default))
                .collect();
            self.p.layers = sc.layers.iter().map(|l| (l.id.clone(), l.on)).collect();
        }
        self.cache = ScanCache::default();
        self.grab = None;
        self.hl.clear();
    }

    fn goto(&mut self, i: usize) {
        if self.scenes.is_empty() {
            return;
        }
        self.p.cur = i.min(self.scenes.len() - 1);
        self.apply_scene();
        self.reset_view();
    }

    fn next(&mut self, back: bool) {
        let (lo, hi) = self.group_bounds();
        if hi <= lo {
            return;
        }
        let n = hi - lo;
        let rel = self.p.cur.saturating_sub(lo);
        let i = lo
            + if back {
                (rel + n - 1) % n
            } else {
                (rel + 1) % n
            };
        self.goto(i);
    }

    fn install(&mut self, scenes: Vec<Scene>) {
        let n = scenes.len();
        self.p.lib = serde_json::to_string(&scenes).unwrap_or_default();
        self.rebuild();
        self.p.cur = self.n_builtin.min(self.scenes.len().saturating_sub(1));
        self.apply_scene();
        self.reset_view();
        if n >= 3 {
            self.p.show_tasks = true;
        }
        self.msg = Some(if n == 1 {
            "Сцена загружена ✓".into()
        } else {
            format!("Вариант загружен: {n} задач ✓")
        });
    }

    fn clear_lib(&mut self) {
        self.p.lib.clear();
        self.rebuild();
        self.p.cur = 0;
        self.apply_scene();
        self.reset_view();
        self.msg = Some("Мой вариант очищен".into());
    }

    fn open_files(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_files()
        {
            let mut all: Vec<Scene> = Vec::new();
            let mut err = String::new();
            for p in paths {
                match std::fs::read_to_string(&p)
                    .map_err(|e| e.to_string())
                    .and_then(|t| parse_any(&t))
                {
                    Ok(mut v) => all.append(&mut v),
                    Err(e) => {
                        err = format!("{}: {e}", p.display());
                        break;
                    }
                }
            }
            if !all.is_empty() && err.is_empty() {
                self.install(all);
            } else {
                self.msg = Some(format!("Ошибка: {err}"));
            }
        }
    }

    fn paste_clipboard(&mut self) {
        match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
            Ok(t) => match parse_any(&t) {
                Ok(list) => self.install(list),
                Err(e) => self.msg = Some(format!("В буфере не сцена: {e}")),
            },
            Err(e) => self.msg = Some(format!("Буфер недоступен: {e}")),
        }
    }

    fn copy_scene(&mut self) {
        if let Some(sc) = self.scenes.get(self.p.cur) {
            match serde_json::to_string_pretty(sc) {
                Ok(s) => match arboard::Clipboard::new().and_then(|mut c| c.set_text(s)) {
                    Ok(_) => self.msg = Some("JSON задачи скопирован ✓".into()),
                    Err(e) => self.msg = Some(format!("Буфер недоступен: {e}")),
                },
                Err(e) => self.msg = Some(format!("Ошибка: {e}")),
            }
        }
    }

    fn reset_view(&mut self) {
        self.p.rot = geom::mat_yaw_pitch(-34.0, 22.0);
        self.p.zoom = 1.0;
        self.p.pan = [0.0, 0.0];
    }

    fn reset_params(&mut self) {
        if let Some(sc) = self.scenes.get(self.p.cur) {
            self.p.params = sc
                .params
                .iter()
                .map(|q| (q.id.clone(), q.default))
                .collect();
        }
        self.cache = ScanCache::default();
        self.msg = Some("Параметры сброшены".into());
    }

    fn set_all_layers(&mut self, on: bool) {
        if let Some(sc) = self.scenes.get(self.p.cur) {
            for l in &sc.layers {
                self.p.layers.insert(l.id.clone(), on);
            }
        }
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

    fn export_variant(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("variant.json")
            .add_filter("JSON", &["json"])
            .save_file()
        {
            let bundle = Bundle {
                name: Some("EMG · вариант".into()),
                scenes: if self.scenes.len() > self.n_builtin {
                    self.scenes[self.n_builtin..].to_vec()
                } else {
                    self.scenes.clone()
                },
            };
            self.msg = Some(match serde_json::to_string_pretty(&bundle) {
                Ok(s) => match std::fs::write(&path, s) {
                    Ok(_) => format!(
                        "Вариант ({} задач): {}",
                        bundle.scenes.len(),
                        path.display()
                    ),
                    Err(e) => format!("Ошибка записи: {e}"),
                },
                Err(e) => format!("Ошибка сериализации: {e}"),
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
        if let Some(t) = sc.answer_text.as_deref() {
            tex.push_str("\\section*{Ответ к условию}\n");
            tex.push_str(&latex::to_tex(t));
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
        let sc = match self.scenes.get(self.p.cur) {
            Some(s) => s.clone(),
            None => return,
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
        let sc = match self.scenes.get(self.p.cur) {
            Some(s) => s.clone(),
            None => return,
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

    /// Обработка пунктов нативного меню.
    fn on_menu(&mut self, id: &str, ctx: &egui::Context, rows: &[geom::Row]) {
        match id {
            menu::ID_OPEN => self.open_files(),
            menu::ID_SAVE => self.export_variant(),
            menu::ID_COPY => self.copy_scene(),
            menu::ID_PASTE => self.paste_clipboard(),
            menu::ID_SVG => self.export_svg(),
            menu::ID_PNG => self.export_png(),
            menu::ID_TEX => self.export_tex(rows),
            menu::ID_PDF => self.export_pdf(rows),
            menu::ID_CLEAR => self.clear_lib(),
            menu::ID_RESET_PARAMS => self.reset_params(),
            menu::ID_LAYERS_ON => self.set_all_layers(true),
            menu::ID_LAYERS_OFF => self.set_all_layers(false),
            menu::ID_RESET_VIEW => self.reset_view(),
            menu::ID_TASKS => self.p.show_tasks = !self.p.show_tasks,
            menu::ID_PROOF => self.show_proof = !self.show_proof,
            menu::ID_ZIN => self.p.zoom = (self.p.zoom * 1.25).clamp(0.25, 10.0),
            menu::ID_ZOUT => self.p.zoom = (self.p.zoom * 0.8).clamp(0.25, 10.0),
            menu::ID_Z100 => self.p.zoom = 1.0,
            menu::ID_AUTO => self.p.auto = !self.p.auto,
            menu::ID_PREV => self.next(true),
            menu::ID_NEXT => self.next(false),
            menu::ID_HELP => self.show_help = true,
            menu::ID_ABOUT => self.show_about = true,
            s if s.starts_with("goto:") => {
                if let Ok(i) = s[5..].parse::<usize>() {
                    self.goto(i);
                }
            }
            s if s.starts_with("view:") => {
                if let Ok(i) = s[5..].parse::<usize>() {
                    if let Some(sc) = self.scenes.get(self.p.cur) {
                        if let Some(v) = sc.views.get(i) {
                            self.p.rot = geom::mat_yaw_pitch(v.yaw, v.pitch);
                        }
                    }
                }
            }
            _ => {
                let _ = ctx;
            }
        }
    }
}

fn convert_proof_to_latex(proof: &str) -> String {
    let mut result = String::new();
    for block in latex::blocks(proof) {
        match block {
            latex::Block::Gap => result.push_str("\n\n"),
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
        // Windows: подключаем меню к окну, как только оно появилось
        #[cfg(target_os = "windows")]
        if self.native.is_none() {
            if let Some(h) = menu::find_hwnd(TITLE) {
                let m = menu::NativeMenu::build();
                unsafe {
                    m.attach_windows(h);
                }
                self.native = Some(m);
            }
        }

        /* --- собираем события нативного меню --- */
        let mut menu_ids: Vec<String> = Vec::new();
        while let Ok(ev) = muda::MenuEvent::receiver().try_recv() {
            menu_ids.push(ev.id().0.clone());
        }

        /* --- вставка JSON, drag&drop, клавиши +/− --- */
        let events = ctx.input(|i| i.events.clone());
        let mut zoom_key = 0.0f32;
        for ev in events {
            if ctx.wants_keyboard_input() {
                break;
            }
            match ev {
                egui::Event::Paste(t) => {
                    let t = t.trim().to_string();
                    if t.starts_with('{')
                        || t.starts_with('[')
                        || t.starts_with("```")
                        || t.starts_with('\u{feff}')
                    {
                        match parse_any(&t) {
                            Ok(list) => self.install(list),
                            Err(e) => self.msg = Some(format!("Ошибка: {e}")),
                        }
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
        if !dropped.is_empty() {
            let mut all: Vec<Scene> = Vec::new();
            let mut err = String::new();
            for f in dropped {
                let text = f
                    .bytes
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .or_else(|| f.path.and_then(|p| std::fs::read_to_string(p).ok()));
                if let Some(t) = text {
                    match parse_any(&t) {
                        Ok(mut v) => all.append(&mut v),
                        Err(e) => err = e,
                    }
                } else {
                    err = "Не удалось прочитать файл".into();
                }
            }
            if !all.is_empty() && err.is_empty() {
                self.install(all);
            } else if !err.is_empty() {
                self.msg = Some(format!("Ошибка: {err}"));
            }
        }

        if self.scenes.is_empty() {
            return;
        }
        let sc = self.scenes[self.p.cur].clone();
        let scene_hash = self.hashes.get(self.p.cur).copied().unwrap_or(0);
        let mode3d = sc.mode == Mode::D3;

        /* --- клавиатура (то, что не в меню) --- */
        if !ctx.wants_keyboard_input() {
            let ctrl = ctx.input(|i| i.modifiers.command);
            let (ksp, kesc) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Space),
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
            if ksp && mode3d && !ctrl {
                self.p.auto = !self.p.auto;
            }
            if kesc {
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

        /* --- сборка кадра --- */
        let view = View {
            rot: self.p.rot,
            zoom: self.p.zoom,
            pan: self.p.pan,
            fit_lock: self.grab.as_ref().map(|g| g.fit),
        };
        let built = geom::build(
            &sc,
            scene_hash,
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

        /* --- выполняем команды меню --- */
        for id in menu_ids {
            self.on_menu(&id, ctx, &rows);
        }

        let titles: Vec<String> = self.scenes.iter().map(|s| s.title.clone()).collect();
        let view_names: Vec<String> = sc.views.iter().map(|v| v.name.clone()).collect();
        let n_all = titles.len();
        let n_built = self.n_builtin;
        let cur_i = self.p.cur;

        let has_lib = n_all > n_built;

        /* --- синхронизация нативного меню --- */
        let sig = format!("{n_all}|{cur_i}|{mode3d}|{}", view_names.len());
        if let Some(m) = &mut self.native {
            if sig != self.menu_sig {
                m.sync(
                    &titles,
                    n_built,
                    mode3d,
                    &view_names,
                    self.p.show_tasks,
                    self.show_proof,
                    self.p.auto,
                );
                self.menu_sig = sig;
            } else {
                m.tasks.set_checked(self.p.show_tasks);
                m.proof.set_checked(self.show_proof);
                m.auto.set_checked(self.p.auto);
            }
        }

        /* --- меню внутри окна: только если нативного нет (Linux) --- */
        if self.native.is_none() {
            egui::TopBottomPanel::top("menu").show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.menu_button("Файл", |ui| {
                        ui.set_min_width(240.0);
                        if ui.button("Открыть JSON…            ⌘O").clicked() {
                            self.open_files();
                            ui.close_menu();
                        }
                        if ui.button("Сохранить вариант…       ⌘S").clicked() {
                            self.export_variant();
                            ui.close_menu();
                        }
                        if ui.button("Копировать JSON задачи").clicked() {
                            self.copy_scene();
                            ui.close_menu();
                        }
                        if ui.button("Вставить из буфера       ⌘V").clicked() {
                            self.paste_clipboard();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Экспорт чертежа SVG…").clicked() {
                            self.export_svg();
                            ui.close_menu();
                        }
                        if ui.button("Экспорт чертежа PNG…").clicked() {
                            self.export_png();
                            ui.close_menu();
                        }
                        if ui.button("Экспорт решения TeX…").clicked() {
                            self.export_tex(&rows);
                            ui.close_menu();
                        }
                        if ui.button("Экспорт решения PDF…").clicked() {
                            self.export_pdf(&rows);
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.add_enabled_ui(has_lib, |ui| {
                            if ui.button("Очистить мой вариант").clicked() {
                                self.clear_lib();
                                ui.close_menu();
                            }
                        });
                        ui.separator();
                        if ui.button("Выход").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    ui.menu_button("Правка", |ui| {
                        ui.set_min_width(220.0);
                        if ui.button("Сбросить параметры задачи").clicked() {
                            self.reset_params();
                            ui.close_menu();
                        }
                        if ui.button("Показать все слои").clicked() {
                            self.set_all_layers(true);
                            ui.close_menu();
                        }
                        if ui.button("Скрыть все слои").clicked() {
                            self.set_all_layers(false);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Сбросить вид              R").clicked() {
                            self.reset_view();
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("Вид", |ui| {
                        ui.set_min_width(230.0);
                        if ui
                            .checkbox(&mut self.p.show_tasks, "Список задач          L")
                            .clicked()
                        {
                            ui.close_menu();
                        }
                        if ui
                            .checkbox(&mut self.show_proof, "Режим «Решение»       S")
                            .clicked()
                        {
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Увеличить                 +").clicked() {
                            self.p.zoom = (self.p.zoom * 1.25).clamp(0.25, 10.0);
                            ui.close_menu();
                        }
                        if ui.button("Уменьшить                 −").clicked() {
                            self.p.zoom = (self.p.zoom * 0.8).clamp(0.25, 10.0);
                            ui.close_menu();
                        }
                        if ui.button("Масштаб 100%").clicked() {
                            self.p.zoom = 1.0;
                            ui.close_menu();
                        }
                        ui.separator();
                        if mode3d {
                            ui.checkbox(&mut self.p.auto, "Автовращение       Space");
                            ui.separator();
                            for vdef in sc.views.iter() {
                                if ui.button(format!("Ракурс: {}", vdef.name)).clicked() {
                                    self.p.rot = geom::mat_yaw_pitch(vdef.yaw, vdef.pitch);
                                    ui.close_menu();
                                }
                            }
                        }
                    });
                    ui.menu_button("Задача", |ui| {
                        ui.set_min_width(260.0);
                        if ui.button("Предыдущая            ⇧T").clicked() {
                            self.next(true);
                            ui.close_menu();
                        }
                        if ui.button("Следующая              T").clicked() {
                            self.next(false);
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.menu_button(format!("Примеры ({n_built})"), |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(320.0)
                                .show(ui, |ui| {
                                    for i in 0..n_built {
                                        if ui.selectable_label(cur_i == i, &titles[i]).clicked() {
                                            self.goto(i);
                                            ui.close_menu();
                                        }
                                    }
                                });
                        });
                        ui.add_enabled_ui(has_lib, |ui| {
                            ui.menu_button(
                                format!("Мой вариант ({})", n_all - n_built),
                                |ui| {
                                    egui::ScrollArea::vertical()
                                        .max_height(400.0)
                                        .show(ui, |ui| {
                                            for i in n_built..n_all {
                                                if ui
                                                    .selectable_label(cur_i == i, &titles[i])
                                                    .clicked()
                                                {
                                                    self.goto(i);
                                                    ui.close_menu();
                                                }
                                            }
                                        });
                                },
                            );
                        });
                    });
                    ui.menu_button("Справка", |ui| {
                        ui.set_min_width(200.0);
                        if ui.button("Горячие клавиши").clicked() {
                            self.show_help = true;
                            ui.close_menu();
                        }
                        if ui.button("О программе").clicked() {
                            self.show_about = true;
                            ui.close_menu();
                        }
                    });
                });
            });
        }

        if self.p.show_tasks {
            use desk::Action::*;
            match desk::sidebar(ctx, &titles, n_built, cur_i, &mut self.search) {
                Some(Go(i)) => self.goto(i),
                Some(Open) => {
                    self.search.clear();
                    self.open_files()
                }
                Some(Save) => self.export_variant(),
                Some(Hide) => self.p.show_tasks = false,
                Some(Help) => self.show_help = true,
                Some(About) => self.show_about = true,
                None => {}
            }
        }
        if let Some(back) = desk::bar(ctx, &sc.title, &mut self.p.show_tasks, &mut self.show_proof)
        {
            self.next(back);
        }
        if let Some(msg) = self.msg.clone() {
            egui::TopBottomPanel::bottom("notice").show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("×").clicked() {
                        self.msg = None;
                    }
                    ui.colored_label(theme::SOFT, msg);
                });
            });
        }
        if !self.show_proof {
            egui::SidePanel::right("inspect")
                .default_width(340.)
                .width_range(268.0..=440.)
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(theme::BG)
                        .inner_margin(egui::Margin {
                            left: 8,
                            right: 16,
                            top: 2,
                            bottom: 16,
                        }),
                )
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("inspector", cur_i))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 10.;
                            if !sc.params.is_empty() {
                                theme::card().show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        theme::heading(ui, "Параметры", 16.);
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.small_button("Сбросить").clicked() {
                                                    self.reset_params()
                                                }
                                            },
                                        );
                                    });
                                    for prm in &sc.params {
                                        let v = self
                                            .p
                                            .params
                                            .entry(prm.id.clone())
                                            .or_insert(prm.default);
                                        ui.label(
                                            RichText::new(prm.name.as_deref().unwrap_or(&prm.id))
                                                .size(13.)
                                                .color(theme::SOFT),
                                        );
                                        ui.spacing_mut().slider_width =
                                            (ui.available_width() - 77.).max(60.);
                                        ui.add(
                                            egui::Slider::new(v, prm.min..=prm.max)
                                                .step_by(prm.step),
                                        );
                                    }
                                    if !snaps.is_empty() {
                                        ui.horizontal_wrapped(|ui| {
                                            for (pid, val) in &snaps {
                                                let label = exact::Ex::from_f64(*val)
                                                    .map(|e| e.pretty())
                                                    .unwrap_or_else(|| format!("{val:.3}"));
                                                if ui.button(format!("{pid} = {label}")).clicked() {
                                                    self.p.params.insert(pid.clone(), *val);
                                                }
                                            }
                                        });
                                    }
                                });
                            }
                            if !sc.layers.is_empty() {
                                theme::card().show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    theme::heading(ui, "Слои", 16.);
                                    ui.spacing_mut().item_spacing.y = 4.;
                                    for l in &sc.layers {
                                        ui.checkbox(
                                            self.p.layers.entry(l.id.clone()).or_insert(l.on),
                                            &l.name,
                                        );
                                    }
                                });
                            }
                            self.hl.clear();
                            if !rows.is_empty() {
                                theme::card().show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    theme::heading(ui, "Вычисления", 16.);
                                    for row in &rows {
                                        let resp = ui
                                            .horizontal_wrapped(|ui| {
                                                ui.label(RichText::new(&row.name).size(13.));
                                                if row.exact != "—" {
                                                    ui.colored_label(
                                                        if row.answer {
                                                            theme::GREEN
                                                        } else {
                                                            theme::INK
                                                        },
                                                        &row.exact,
                                                    );
                                                }
                                                ui.label(
                                                    RichText::new(&row.approx)
                                                        .color(theme::SOFT)
                                                        .size(12.),
                                                );
                                            })
                                            .response;
                                        if resp.contains_pointer() {
                                            self.hl = row.hl.clone();
                                        }
                                    }
                                });
                            }
                            desk::answer_card(ui, &sc, &rows);
                        });
                });
            egui::TopBottomPanel::top("views")
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(theme::BG)
                        .inner_margin(egui::Margin {
                            left: 18,
                            right: 6,
                            top: 2,
                            bottom: 10,
                        }),
                )
                .show(ctx, |ui| {
                    if let Some(s) = &sc.problem {
                        theme::card().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            egui::ScrollArea::vertical()
                                .max_height((ctx.screen_rect().height() * 0.22).max(85.))
                                .id_salt(("statement", cur_i))
                                .show(ui, |ui| {
                                    formula::article(ui, s, 14.);
                                });
                        });
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Сбросить вид").clicked() {
                            self.reset_view();
                        }
                        if mode3d {
                            ui.toggle_value(&mut self.p.auto, "Вращение");
                            for v in &sc.views {
                                if ui.button(&v.name).clicked() {
                                    self.p.rot = geom::mat_yaw_pitch(v.yaw, v.pitch);
                                }
                            }
                        }
                        ui.label(
                            RichText::new(format!("{:.0} %", self.p.zoom * 100.))
                                .color(theme::SOFT)
                                .size(12.),
                        );
                    });
                });
        }
        /* ================= ЦЕНТР ================= */
        let mut canvas = self.canvas;
        let mut rot = self.p.rot;
        let mut pan = self.p.pan;
        let mut zoom = self.p.zoom;
        if self.show_proof {
            desk::reading(ctx, &sc, &rows);
        } else {
            let prims = &self.prims;
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(theme::BG))
                .show(ctx, |ui| {
                    let area = ui
                        .max_rect()
                        .shrink2(egui::vec2(12., 9.))
                        .translate(egui::vec2(6., -7.));
                    let resp = ui.allocate_rect(area, egui::Sense::click_and_drag());
                    let painter = ui.painter_at(area);
                    painter.rect_filled(area, 13, theme::PANEL);

                    let rect = resp.rect;

                    if resp.clicked_by(egui::PointerButton::Primary) {
                        if let Some(m) = ctx.input(|i| i.pointer.interact_pos()) {
                            let local = [m.x - rect.left(), m.y - rect.top()];
                            let hit = handles
                                .iter()
                                .map(|(id, p)| {
                                    (
                                        id.clone(),
                                        ((p[0] - local[0]).powi(2) + (p[1] - local[1]).powi(2))
                                            .sqrt(),
                                    )
                                })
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
                                    let eps = prm.step.max(1e-4) * 0.5;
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
                    for (id, p) in &handles {
                        let pos = rect.min + egui::vec2(p[0], p[1]);
                        let active = self.grab.as_ref().map(|g| g.point == *id).unwrap_or(false);
                        let hovered = ctx
                            .input(|i| i.pointer.hover_pos())
                            .map(|m| (m - pos).length() < 14.0)
                            .unwrap_or(false);
                        if active || hovered {
                            painter.circle_stroke(pos, 11.0, egui::Stroke::new(2.0_f32, C_AMBER));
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
                    canvas = (rect.width(), rect.height());
                });
        }
        self.canvas = canvas;
        self.p.rot = rot;
        self.p.pan = pan;
        self.p.zoom = zoom;
        self.p.show_proof = self.show_proof;

        /* ================= ОКНА СПРАВКИ ================= */
        if self.show_help {
            let mut open = self.show_help;
            egui::Window::new("Горячие клавиши")
                .open(&mut open)
                .resizable(false)
                .show(ctx, |ui| {
                    egui::Grid::new("help_grid")
                        .num_columns(2)
                        .spacing([24.0, 6.0])
                        .show(ui, |ui| {
                            for (k, v) in [
                                ("ЛКМ по вершине", "тянуть вершину (меняет параметр)"),
                                ("ЛКМ по фону", "вращение (3D) / панорама (2D)"),
                                ("ПКМ", "панорама"),
                                ("колесо, + / −", "масштаб"),
                                ("1 … 9", "переключить слой"),
                                ("T / ⇧T", "следующая / предыдущая задача"),
                                ("L", "панель «Задачи»"),
                                ("S / Esc", "режим «Решение» / выход"),
                                ("R", "сброс вида"),
                                ("Space", "автовращение (3D)"),
                                ("E / P", "экспорт SVG / PNG"),
                                ("⌘O / Ctrl+O", "открыть JSON"),
                                ("⌘S / Ctrl+S", "сохранить вариант"),
                                ("⌘V / Ctrl+V", "вставить сцену или вариант"),
                                ("⌘⇧C / Ctrl+⇧C", "копировать JSON задачи"),
                                ("⌘Q / Ctrl+Q", "выход"),
                            ] {
                                ui.label(RichText::new(k).color(C_AMBER));
                                ui.label(v);
                                ui.end_row();
                            }
                        });
                });
            self.show_help = open;
        }
        if self.show_about {
            let mut open = self.show_about;
            egui::Window::new("О программе")
                .open(&mut open)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.set_min_width(320.0);
                    ui.heading("EMG");
                    ui.label(
                        RichText::new(concat!(
                            "EGE Math Guide · версия ",
                            env!("CARGO_PKG_VERSION")
                        ))
                        .size(12.0)
                        .color(C_MUTED),
                    );
                    ui.add_space(8.0);
                    ui.label("Интерактивные чертежи к задачам ЕГЭ по математике.");
                    ui.label("Rust + egui · нативное меню · полностью офлайн.");
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "Загружено сцен: {} (примеров {}, своих {})",
                            n_all,
                            n_built,
                            n_all - n_built
                        ))
                        .size(12.0)
                        .color(C_ACCENT),
                    );
                });
            self.show_about = open;
        }
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1320.0, 860.0])
            .with_min_inner_size([920., 600.])
            .with_title(TITLE),
        ..Default::default()
    };
    eframe::run_native("emg", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
