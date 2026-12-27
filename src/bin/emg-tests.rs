#![allow(dead_code)]
#[path = "../exact.rs"]
mod exact;
#[path = "../expr.rs"]
mod expr;
#[path = "../geom.rs"]
mod geom;
#[path = "../latex.rs"]
mod latex;
#[path = "../loader.rs"]
mod loader;
#[path = "../paint.rs"]
mod paint;
#[path = "../roots.rs"]
mod roots;
#[path = "../runner.rs"]
mod runner;
#[path = "../scene.rs"]
mod scene;
#[path = "../theme.rs"]
mod theme;
use egui::{Color32, RichText};
use std::{path::PathBuf, process::ExitCode};
use theme::*;
struct Tester {
    path: Option<PathBuf>,
    report: Result<runner::Report, String>,
    status: String,
}
impl eframe::App for Tester {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(22))
            .show(ctx, |ui| {
                heading(ui, "Автотесты", 22.);
                ui.label(
                    RichText::new(
                        self.path
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or("Встроенный набор · Ларин 509".into()),
                    )
                    .color(SOFT),
                );
                ui.add_space(6.);
                ui.horizontal_wrapped(|ui| {
                    let mut rerun = ui.button("Повторить").clicked();
                    if ui.button("Открыть набор JSON").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("JSON", &["json"])
                            .pick_file()
                        {
                            self.path = Some(p);
                            rerun = true;
                        }
                    }
                    if self.path.is_some() && ui.button("Встроенный набор").clicked()
                    {
                        self.path = None;
                        rerun = true;
                    }
                    if rerun {
                        self.report = runner::run(self.path.as_deref());
                        self.status.clear();
                    }
                    if let Ok(r) = &self.report {
                        if ui.button("Сохранить отчёт").clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .set_file_name("report.json")
                                .save_file()
                            {
                                self.status = match std::fs::write(
                                    p,
                                    serde_json::to_vec_pretty(r).unwrap(),
                                ) {
                                    Ok(_) => "Отчёт сохранён".into(),
                                    Err(e) => e.to_string(),
                                };
                            }
                        }
                    }
                });
                if !self.status.is_empty() {
                    ui.label(&self.status);
                }
                ui.add_space(8.);
                let red = Color32::from_rgb(255, 131, 125);
                match &self.report {
                    Err(e) => {
                        ui.colored_label(red, e);
                    }
                    Ok(r) => {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Пройдено {} из {}", r.passed, r.total))
                                    .font(semibold(18.))
                                    .color(if r.passed == r.total { GREEN } else { red }),
                            );
                            ui.colored_label(SOFT, format!("  Допуск ±{}", r.tolerance));
                        });
                        ui.add_space(6.);
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            for (i, c) in r.results.iter().enumerate() {
                                card().inner_margin(12).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    egui::CollapsingHeader::new(
                                        RichText::new(format!(
                                            "{}    {}",
                                            if c.ok {
                                                "Пройден"
                                            } else {
                                                "Ошибка"
                                            },
                                            c.name
                                        ))
                                        .color(if c.ok {
                                            GREEN
                                        } else {
                                            red
                                        }),
                                    )
                                    .id_salt((&self.path, i))
                                    .default_open(!c.ok)
                                    .show(ui, |ui| {
                                        if let Some(e) = &c.error {
                                            ui.colored_label(red, e);
                                        }
                                        for (k, v) in &c.params {
                                            ui.label(format!("{k} = {v}"));
                                        }
                                        for a in &c.checks {
                                            ui.separator();
                                            ui.colored_label(
                                                if a.ok { INK } else { red },
                                                &a.field,
                                            );
                                            ui.label(format!("Ожидалось   {:?}", a.expected));
                                            ui.label(format!("Получено    {:?}", a.actual));
                                        }
                                    });
                                });
                            }
                        });
                    }
                }
            });
    }
}
fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some(std::ffi::OsStr::new("--cli")) {
        return runner::cli(args.map(Into::into));
    }
    let path = first.map(PathBuf::from);
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([770., 740.])
            .with_title("EMG Tests"),
        ..Default::default()
    };
    match eframe::run_native(
        "emg-tests",
        opts,
        Box::new(move |cc| {
            setup(&cc.egui_ctx);
            Ok(Box::new(Tester {
                report: runner::run(path.as_deref()),
                path,
                status: String::new(),
            }))
        }),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
