use crate::{answer, formula, geom, scene::Scene, theme::*};
use egui::*;
pub enum Action {
    Go(usize),
    Help,
    About,
    Open,
    Hide,
    Save,
}
fn icon(ui: &mut Ui, typ: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(24., 24.), Sense::click());
    let p = ui.painter();
    let o = r.center();
    let col = if resp.hovered() { INK } else { SOFT };
    let s = Stroke::new(1.4_f32, col);
    let path = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|(x, y)| o + vec2(*x, *y)).collect(),
            s,
        ));
    };
    match typ {
        "panel" => {
            p.rect_stroke(
                Rect::from_center_size(o, vec2(17., 14.)),
                3,
                s,
                StrokeKind::Inside,
            );
            path(&[(-2., -6.), (-2., 6.)]);
        }
        "folder" => path(&[
            (-8., 6.),
            (-8., -6.),
            (-2., -6.),
            (0., -4.),
            (8., -4.),
            (8., 6.),
            (-8., 6.),
        ]),
        "save" => {
            path(&[(-7., 2.), (-7., 7.), (7., 7.), (7., 2.)]);
            path(&[(0., -8.), (0., 3.)]);
            path(&[(-4., -1.), (0., 3.), (4., -1.)]);
        }
        "find" => {
            p.circle_stroke(o - vec2(2., 2.), 5.5, s);
            path(&[(2., 2.), (7., 7.)]);
        }
        "back" => path(&[(2., -5.), (-3., 0.), (2., 5.)]),
        "next" => path(&[(-2., -5.), (3., 0.), (-2., 5.)]),
        "logo" => {
            for (x, y) in [(-7., -7.), (-7., 3.), (3., -7.), (3., 3.), (-2., -2.)] {
                p.rect_filled(Rect::from_min_size(o + vec2(x, y), vec2(5., 5.)), 0, INK);
            }
        }
        _ => {
            p.circle_stroke(o, 8., s);
            p.text(
                o,
                Align2::CENTER_CENTER,
                typ,
                FontId::proportional(13.),
                col,
            );
        }
    }
    resp
}
fn action(ui: &mut Ui, id: &str, label: &str) -> bool {
    let r = ui.horizontal(|ui| {
        ui.set_min_width(ui.available_width());
        let clicked = icon(ui, id).clicked();
        ui.label(label);
        clicked
    });
    let clicked = r.inner;
    let r = r.response;
    let r = r
        .interact(Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if r.hovered() {
        ui.painter()
            .rect_filled(r.rect.expand(3.), 6, Color32::from_white_alpha(12));
    }
    clicked || r.clicked()
}
pub fn sidebar(
    ctx: &Context,
    titles: &[String],
    builtin: usize,
    cur: usize,
    query: &mut String,
) -> Option<Action> {
    let mut a = None;
    SidePanel::left("navigator")
        .resizable(true)
        .default_width(243.)
        .width_range(198.0..=340.)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(SIDE)
                .inner_margin(Margin::symmetric(14, 18)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let _ = icon(ui, "logo");
                heading(ui, "EMG", 17.);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon(ui, "panel")
                        .on_hover_text("Скрыть список задач")
                        .clicked()
                    {
                        a = Some(Action::Hide)
                    }
                });
            });
            ui.add_space(10.);
            Frame::new()
                .fill(PANEL)
                .corner_radius(9)
                .inner_margin(Margin::symmetric(7, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let _ = icon(ui, "find");
                        let find = ui.add(
                            TextEdit::singleline(query)
                                .frame(false)
                                .desired_width(ui.available_width())
                                .hint_text("Поиск по задачам"),
                        );
                        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
                            find.request_focus();
                        }
                        if find.lost_focus() && ctx.input(|i| i.key_pressed(Key::Escape)) {
                            query.clear();
                        }
                    });
                });
            ui.add_space(6.);
            if action(ui, "folder", "Открыть JSON") {
                a = Some(Action::Open)
            }
            if action(ui, "save", "Сохранить вариант") {
                a = Some(Action::Save)
            }
            ui.add_space(9.);
            let h = (ui.available_height() - 84.).max(40.);
            ui.allocate_ui(vec2(ui.available_width(), h), |ui| {
                ui.set_min_height(h);
                ScrollArea::vertical().id_salt("tasks").show(ui, |ui| {
                    let mut any = false;
                    let q = query.trim().to_lowercase();
                    for (label, range) in [
                        ("Мой вариант", builtin..titles.len()),
                        ("Примеры", 0..builtin),
                    ] {
                        let mut first = true;
                        for i in range {
                            let title = &titles[i];
                            if !title.to_lowercase().contains(&q) {
                                continue;
                            }
                            if first {
                                ui.add_space(8.);
                                ui.label(RichText::new(label).size(12.).color(SOFT));
                                ui.add_space(1.);
                                first = false;
                            }
                            any = true;
                            let (no, name) = title
                                .split_once('·')
                                .filter(|(s, _)| s.chars().count() < 8)
                                .unwrap_or(("", title));
                            let (r, resp) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 33.),
                                Sense::click(),
                            );
                            let resp = resp
                                .on_hover_text(title)
                                .on_hover_cursor(CursorIcon::PointingHand);
                            if resp.clicked() {
                                a = Some(Action::Go(i));
                            }
                            if i == cur || resp.hovered() {
                                ui.painter().rect_filled(
                                    r,
                                    8,
                                    if i == cur {
                                        Color32::from_gray(32)
                                    } else {
                                        PANEL
                                    },
                                );
                            }
                            let x = r.left() + 9.;
                            let color = if i == cur {
                                INK
                            } else {
                                Color32::from_gray(191)
                            };
                            ui.painter().text(
                                pos2(x, r.center().y),
                                Align2::LEFT_CENTER,
                                no.trim(),
                                FontId::proportional(12.),
                                SOFT,
                            );
                            let x = x + if no.is_empty() { 0. } else { 38. };
                            let gal = ui.painter().layout_job(egui::text::LayoutJob {
                                wrap: egui::text::TextWrapping {
                                    max_width: (r.right() - x - 8.).max(10.),
                                    max_rows: 1,
                                    ..Default::default()
                                },
                                ..egui::text::LayoutJob::simple_singleline(
                                    name.trim().into(),
                                    FontId::proportional(13.5),
                                    color,
                                )
                            });
                            ui.painter().galley(
                                pos2(x, r.center().y - gal.size().y / 2.),
                                gal,
                                color,
                            );
                        }
                    }
                    if !any {
                        ui.colored_label(SOFT, "Задач не найдено");
                    }
                });
            });
            ui.separator();
            if action(ui, "?", "Горячие клавиши") {
                a = Some(Action::Help)
            }
            if action(ui, "i", "О программе") {
                a = Some(Action::About)
            }
        });
    a
}
pub fn bar(ctx: &Context, title: &str, visible: &mut bool, proof: &mut bool) -> Option<bool> {
    let mut prev = None;
    TopBottomPanel::top("title")
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(BG)
                .inner_margin(Margin::symmetric(20, 17)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if !*visible && icon(ui, "panel").on_hover_text("Задачи").clicked() {
                    *visible = true;
                }
                if icon(ui, "back").on_hover_text("Предыдущая").clicked() {
                    prev = Some(true);
                }
                if icon(ui, "next").on_hover_text("Следующая").clicked() {
                    prev = Some(false);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    Frame::new()
                        .fill(PANEL)
                        .corner_radius(9)
                        .inner_margin(3)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.selectable_value(proof, true, "Решение");
                                ui.selectable_value(proof, false, "Чертёж");
                            });
                        });
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(
                            Label::new(RichText::new(title).font(semibold(18.)).color(INK))
                                .truncate(),
                        )
                        .on_hover_text(title);
                    });
                });
            });
        });
    prev
}
pub fn answer_card(ui: &mut Ui, sc: &Scene, rows: &[geom::Row]) {
    if let Some((fixed, a)) = answer::summary(sc, rows) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(if fixed {
                    "Ответ к условию"
                } else {
                    "Ответ"
                })
                .font(semibold(14.))
                .color(GREEN),
            );
            formula::article(ui, answer::original(sc).unwrap_or(&a), 16.);
        });
    }
}
pub fn reading(ctx: &Context, sc: &Scene, rows: &[geom::Row]) {
    CentralPanel::default()
        .frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(18, 2)))
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .id_salt(("reading", &sc.title))
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    let w = ui.available_width().min(850.);
                    ui.vertical_centered(|ui| {
                        ui.allocate_ui_with_layout(
                            vec2(w, 0.),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(w);
                                ui.spacing_mut().item_spacing.y = 14.;
                                if let Some(problem) = &sc.problem {
                                    card().inner_margin(24).show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        heading(ui, "Условие", 18.);
                                        formula::article(ui, problem, 16.);
                                    });
                                }
                                card().inner_margin(24).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    heading(ui, "Решение", 20.);
                                    if let Some(proof) =
                                        sc.proof.as_deref().filter(|s| !s.trim().is_empty())
                                    {
                                        formula::article(ui, proof, 16.);
                                    } else {
                                        ui.colored_label(SOFT, "В JSON нет пошагового решения.");
                                        for r in rows {
                                            ui.label(format!(
                                                "{}    {}    {}",
                                                r.name, r.exact, r.approx
                                            ));
                                        }
                                    }
                                });
                                answer_card(ui, sc, rows);
                                ui.add_space(24.);
                            },
                        );
                    });
                });
        });
}
