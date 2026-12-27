//! Exercise the real egui reading view and optionally rasterize a captured frame.
use super::*;
use egui::*;
use std::collections::HashMap;
#[test]
fn reading_view() {
    let scenes = loader::parse_any(include_str!("../scenes/EMG_Larin_509_fixed.json")).unwrap();
    let mut titles = scenes.iter().map(|s| s.title.clone()).collect::<Vec<_>>();
    for src in [
        include_str!("../scenes/task16.json"),
        include_str!("../scenes/task18.json"),
        include_str!("../scenes/task17.json"),
        include_str!("../scenes/task14.json"),
    ] {
        titles.insert(0, loader::parse_any(src).unwrap()[0].title.clone());
    }
    let ctx = Context::default();
    theme::setup(&ctx);
    let (w, h) = (1160, 850);
    let mut textures = HashMap::<TextureId, ColorImage>::new();
    for i in [0, 0, 5, 1, 2, 3, 4, 6] {
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32))),
                ..Default::default()
            },
            |ctx| {
                desk::sidebar(ctx, &titles, 4, i + 4, &mut String::new());
                desk::bar(ctx, &titles[i + 4], &mut true, &mut true);
                desk::reading(ctx, &scenes[i], &[]);
            },
        );
        assert!(out.shapes.len() > 50);
        let Ok(dir) = std::env::var("EMG_SCREEN") else {
            continue;
        };
        for (id, d) in out.textures_delta.set {
            let image = match d.image {
                ImageData::Color(img) => (*img).clone(),
                ImageData::Font(img) => ColorImage {
                    size: img.size,
                    pixels: img.srgba_pixels(None).collect(),
                },
            };
            if let Some([x, y]) = d.pos {
                let dst = textures.get_mut(&id).unwrap();
                for v in 0..image.height() {
                    for u in 0..image.width() {
                        dst[(x + u, y + v)] = image[(u, v)];
                    }
                }
            } else {
                textures.insert(id, image);
            }
        }
        if i != 0 && i != 5 {
            continue;
        }
        let mut pix = resvg::tiny_skia::Pixmap::new(w, h).unwrap();
        for cp in ctx.tessellate(out.shapes, 1.) {
            let clip = cp.clip_rect;
            let egui::epaint::Primitive::Mesh(m) = cp.primitive else {
                continue;
            };
            let img = &textures[&m.texture_id];
            for t in m.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|j| m.vertices[t[j] as usize]);
                let lo = a.pos.min(b.pos).min(c.pos).max(clip.min);
                let hi = a
                    .pos
                    .max(b.pos)
                    .max(c.pos)
                    .min(clip.max)
                    .min(pos2(w as f32, h as f32));
                let cross = |v: Vec2, u: Vec2| v.x * u.y - v.y * u.x;
                let d = cross(b.pos - a.pos, c.pos - a.pos);
                if d.abs() < 0.0001 {
                    continue;
                }
                for y in lo.y as usize..hi.y.ceil() as usize {
                    for x in lo.x as usize..hi.x.ceil() as usize {
                        let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
                        let u = cross(b.pos - p, c.pos - p) / d;
                        let v = cross(c.pos - p, a.pos - p) / d;
                        let z = 1. - u - v;
                        if u < -0.00001 || v < -0.00001 || z < -0.00001 {
                            continue;
                        }
                        let tex = a.uv.to_vec2() * u + b.uv.to_vec2() * v + c.uv.to_vec2() * z;
                        let sample = img.pixels[((tex.x * img.width() as f32) as usize)
                            .min(img.width() - 1)
                            + ((tex.y * img.height() as f32) as usize).min(img.height() - 1)
                                * img.width()];
                        let color = |k: usize| {
                            (a.color[k] as f32 * u + b.color[k] as f32 * v + c.color[k] as f32 * z)
                                * sample[k] as f32
                                / 255.
                        };
                        let alpha = color(3) / 255.;
                        let o = (y * w as usize + x) * 4;
                        let buf = pix.data_mut();
                        for k in 0..3 {
                            buf[o + k] = (color(k) + buf[o + k] as f32 * (1. - alpha)) as u8;
                        }
                        buf[o + 3] = 255;
                    }
                }
            }
        }
        pix.save_png(format!("{dir}/{}.png", i + 13)).unwrap();
    }
}
