//! Use the same two-dimensional layout for the statement and the proof.
use egui::{Color32, Ui};
fn fallback(ui: &mut Ui, tex: &str, color: Color32) {
    let available = (ui.available_width() - 4.).max(1.);
    let mut b = crate::mathtex::layout_math(ui.ctx(), tex, 17.);
    if b.w > available {
        let size = (16.7 * available / b.w).clamp(11., 17.);
        b = crate::mathtex::layout_math(ui.ctx(), tex, size);
    }
    let draw = |ui: &mut Ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(b.w, b.a + b.d + 8.), egui::Sense::hover());
        let base = egui::pos2(r.left(), r.top() + 4. + b.a);
        crate::mathtex::paint_box(ui.painter(), ui.ctx(), base, &b, color);
    };
    if b.w > available {
        egui::ScrollArea::horizontal()
            .id_salt(ui.next_auto_id())
            .show(ui, draw);
    } else {
        ui.vertical_centered(draw);
    }
}

use crate::theme::*;
use egui::{pos2, vec2, ColorImage, Context, FontId, Rect, Sense, TextureHandle};
use ratex_layout::{layout, to_display_list, LayoutOptions};
use ratex_render::{render_to_png, RenderOptions};
#[derive(Clone)]
struct Glyph {
    handle: TextureHandle,
    size: egui::Vec2,
    base: f32,
}
fn raster(tex: &str, size: f32) -> Option<(ColorImage, f32)> {
    if tex.is_empty() || tex.len() > 4096 || tex.contains("\\def") || tex.contains("\\newcommand") {
        return None;
    }
    let mut depth = 0;
    for b in tex.bytes() {
        if b == b'{' {
            depth += 1;
            if depth > 40 {
                return None;
            }
        } else if b == b'}' {
            depth -= 1
        }
    }
    let ast = ratex_parser::parser::parse(tex).ok()?;
    let list = to_display_list(&layout(&ast, &LayoutOptions::default()));
    if list.width > 180. || list.height + list.depth > 28. {
        return None;
    }
    let png = render_to_png(
        &list,
        &RenderOptions {
            font_size: size as _,
            padding: 1.,
            device_pixel_ratio: 2.,
            background_color: ratex_types::color::Color {
                r: 0.,
                g: 0.,
                b: 0.,
                a: 0.,
            },
            ..Default::default()
        },
    )
    .ok()?;
    let pix = resvg::tiny_skia::Pixmap::decode_png(&png).ok()?;
    let mut img = ColorImage::new(
        [pix.width() as usize, pix.height() as usize],
        Color32::TRANSPARENT,
    );
    for (p, a) in img.pixels.iter_mut().zip(pix.pixels()) {
        *p = Color32::from_white_alpha(a.alpha());
    }
    if img.pixels.iter().all(|p| p.a() == 0) {
        return None;
    }
    Some((img, list.height as f32 * size + 1.))
}
fn glyph(ctx: &Context, tex: &str, size: f32) -> Option<Glyph> {
    let key = egui::Id::new(("tex-v2", tex, size.to_bits()));
    if let Some(hit) = ctx.data(|d| d.get_temp::<Option<Glyph>>(key)) {
        return hit;
    }
    let g = std::panic::catch_unwind(|| raster(tex, size))
        .ok()
        .flatten()
        .map(|(img, base)| {
            let handle = ctx.load_texture("math", img, egui::TextureOptions::LINEAR);
            Glyph {
                size: handle.size_vec2() / 2.,
                handle,
                base,
            }
        });
    ctx.data_mut(|d| {
        let queue = d.get_temp_mut_or_default::<std::collections::VecDeque<egui::Id>>(
            egui::Id::new("tex-cache"),
        );
        queue.push_back(key);
        if queue.len() > 384 {
            let old = queue.pop_front().unwrap();
            d.remove::<Option<Glyph>>(old);
        }
        d.insert_temp(key, g.clone());
    });
    g
}
fn draw(ui: &Ui, g: &Glyph, rect: Rect, color: Color32) {
    ui.painter().image(
        g.handle.id(),
        rect,
        Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
        color,
    );
}
pub fn display(ui: &mut Ui, tex: &str, color: Color32) {
    let Some(g) = glyph(ui.ctx(), tex.trim(), 21.) else {
        fallback(ui, tex, color);
        return;
    };
    let w = ui.available_width().max(1.);
    let sz = g.size * (w / g.size.x).clamp(0.74, 1.);
    let paint = |ui: &mut Ui| {
        let (r, _) = ui.allocate_exact_size(vec2(w.max(sz.x), sz.y + 14.), Sense::hover());
        draw(ui, &g, Rect::from_center_size(r.center(), sz), color);
    };
    if sz.x > w {
        egui::ScrollArea::horizontal()
            .id_salt(ui.next_auto_id())
            .show(ui, paint);
    } else {
        paint(ui);
    }
}
enum Piece {
    Word(std::sync::Arc<egui::Galley>),
    Math(Glyph),
}
pub fn paragraph(ui: &mut Ui, text: &str, size: f32, color: Color32, bold: bool) {
    let width = ui.available_width().max(10.);
    let mut line = Vec::new();
    let mut x = 0.;
    let mut gap = 0.;
    let mut up = size;
    let mut down = size * 0.4;
    let flush = |ui: &mut Ui, line: &mut Vec<(f32, f32, Piece)>, up: f32, down: f32| {
        let (r, _) = ui.allocate_exact_size(vec2(width, up + down), Sense::hover());
        for (x, a, item) in line.drain(..) {
            let p = r.min + vec2(x, up - a);
            match item {
                Piece::Word(g) => {
                    ui.painter().galley(p, g, color);
                }
                Piece::Math(g) => draw(ui, &g, Rect::from_min_size(p, g.size), color),
            }
        }
    };
    let p = ui.painter().clone();
    let mut add = |part: Piece, space: f32| {
        let (sz, a) = match &part {
            Piece::Word(g) => (g.size(), g.size().y * 0.5 + size * 0.36),
            Piece::Math(g) => (g.size, g.base),
        };
        if x > 0. && x + gap + sz.x > width {
            flush(ui, &mut line, up, down);
            x = 0.;
            gap = 0.;
            up = size;
            down = size * 0.4;
        }
        up = up.max(a + 1.);
        down = down.max(sz.y - a + 1.);
        x += gap;
        line.push((x, a, part));
        x += sz.x;
        gap = space;
    };
    let mut strong = bold;
    for (i, s) in text.split('$').enumerate() {
        if i % 2 == 1 {
            if let Some(mut g) = glyph(p.ctx(), s.trim(), size * 1.14) {
                let scale = (width / g.size.x).min(1.);
                g.size *= scale;
                g.base *= scale;
                add(Piece::Math(g), 0.);
                continue;
            }
        }
        for (j, chunk) in s.split("**").enumerate() {
            if j > 0 {
                strong = !strong;
            }
            let paired = chunk.matches('*').count() >= 2;
            let pieces = if paired {
                chunk.split('*').collect::<Vec<_>>()
            } else {
                vec![chunk]
            };
            for (k, chunk) in pieces.into_iter().enumerate() {
                let font = if k % 2 == 1 {
                    FontId::new(size, egui::FontFamily::Name("italic".into()))
                } else if strong {
                    semibold(size)
                } else {
                    FontId::proportional(size)
                };
                let plain = if i % 2 == 1 {
                    crate::latex::to_unicode(chunk)
                } else {
                    chunk.to_string()
                };
                for w in plain.split_inclusive(char::is_whitespace) {
                    let word = w.trim_end();
                    let gap = if word.len() < w.len() {
                        size * 0.28
                    } else {
                        0.
                    };
                    let gal = p.layout_no_wrap(word.into(), font.clone(), color);
                    if gal.size().x > width {
                        for ch in word.chars() {
                            add(
                                Piece::Word(p.layout_no_wrap(ch.to_string(), font.clone(), color)),
                                0.,
                            );
                        }
                    } else {
                        add(Piece::Word(gal), gap);
                    }
                }
            }
        }
    }
    if !line.is_empty() {
        flush(ui, &mut line, up, down);
    }
}
pub fn article(ui: &mut Ui, src: &str, size: f32) {
    use crate::latex::{blocks, Block};
    let src = src
        .replace("\\(", "$")
        .replace("\\)", "$")
        .replace("\\[", "$$")
        .replace("\\]", "$$");
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 4.;
        for (n, s) in src.split("$$").enumerate() {
            if n % 2 == 1 {
                display(ui, s, INK);
                continue;
            }
            for b in blocks(s) {
                match b {
                    Block::Gap => ui.add_space(5.),
                    Block::Heading(t) => {
                        ui.add_space(5.);
                        paragraph(ui, &t, size + 1., INK, true);
                    }
                    Block::Para(t) if t.starts_with('#') => {
                        paragraph(ui, t.trim_start_matches('#').trim(), size + 1., INK, true)
                    }
                    Block::Para(t) => paragraph(ui, &t, size, Color32::from_gray(218), false),
                    Block::Math(t) => display(ui, &t, INK),
                    Block::Table(rows) => {
                        let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                        let w = ((ui.available_width() + 8.) / cols as f32 - 8.).max(80.);
                        egui::ScrollArea::horizontal()
                            .id_salt(ui.next_auto_id())
                            .show(ui, |ui| {
                                for (i, row) in rows.iter().enumerate() {
                                    ui.horizontal_top(|ui| {
                                        for c in row {
                                            ui.vertical(|ui| {
                                                ui.set_width(w);
                                                paragraph(ui, c, size - 1., INK, i == 0);
                                            });
                                        }
                                    });
                                    ui.separator();
                                }
                            });
                    }
                }
            }
        }
    });
}
#[test]
fn renders_math() {
    for s in [
        r"\frac{25\pi}{4}",
        r"\sqrt{a^2+b^2}",
        r"\begin{cases}x=1\\y=2\end{cases}",
        r"\int_0^1 x^2\,dx",
        r"\left|x\right|\leq 1",
    ] {
        let (img, _) = raster(s, 20.).expect(s);
        assert!(img.size[1] > 18);
    }
}
