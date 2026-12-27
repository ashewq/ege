#![allow(dead_code)]
#[path = "../src/answer.rs"]
mod answer;
#[path = "../src/exact.rs"]
mod exact;
#[path = "../src/expr.rs"]
mod expr;
#[path = "../src/geom.rs"]
mod geom;
#[path = "../src/latex.rs"]
mod latex;
#[path = "../src/paint.rs"]
mod paint;
#[path = "../src/roots.rs"]
mod roots;
#[path = "../src/scene.rs"]
mod scene;

#[path = "../src/loader.rs"]
mod loader;
#[cfg(test)]
mod tests {
    use super::*;
    use geom::{Built, ScanCache, View};
    use scene::{Bundle, Scene};
    use std::collections::HashMap;

    fn larin() -> Vec<Scene> {
        serde_json::from_str::<Bundle>(include_str!("../scenes/EMG_Larin_509_fixed.json"))
            .unwrap()
            .scenes
    }
    fn frame(sc: &Scene, params: &HashMap<String, f64>, cache: &mut ScanCache) -> Built {
        let layers = sc.layers.iter().map(|l| (l.id.clone(), l.on)).collect();
        let v = View {
            rot: geom::mat_yaw_pitch(-34., 22.),
            zoom: 1.,
            pan: [0.; 2],
            fit_lock: None,
        };
        let b = geom::build(sc, 1, params, &layers, &v, (940., 720.), &[], cache);
        assert!(b.err.is_none(), "{} {:?}", sc.title, b.err);
        assert!(!b.prims.is_empty());
        b
    }
    #[test]
    fn bundle() {
        let scenes = larin();
        assert_eq!(scenes.len(), 7);
        for sc in scenes {
            let b = frame(&sc, &HashMap::new(), &mut ScanCache::default());
            let a = answer::summary(&sc, &b.rows).unwrap().1;
            println!("{}  -> {}", sc.title, a);
            for row in &b.rows {
                assert_ne!(row.approx, "нет", "{} {}", sc.title, row.name);
            }
            let svg = paint::svg(&b.prims, 940., 720.);
            assert!(!svg.contains("NaN") && !svg.contains("inf\""));
            if let Ok(dir) = std::env::var("EMG_PREVIEW") {
                paint::png(
                    &svg,
                    &std::path::Path::new(&dir).join(format!(
                        "{}.png",
                        sc.title.split_whitespace().next().unwrap()
                    )),
                    1,
                )
                .unwrap();
                std::fs::write(
                    format!("{dir}/{}.svg", sc.title.split_whitespace().next().unwrap()),
                    svg,
                )
                .unwrap();
            }
        }
    }
    #[test]
    fn both_answers_and_old_json() {
        let mut sc = larin().remove(0);
        let b = frame(&sc, &HashMap::new(), &mut ScanCache::default());
        assert_eq!(b.rows[2].exact, "2");
        assert_eq!(b.rows[3].approx, "≈ 19,635");
        assert_eq!(b.rows[4].approx, "≈ 24,347");
        sc.answer_text = None;
        let (fixed, a) = answer::summary(&sc, &b.rows).unwrap();
        assert!(fixed && a.contains("25") && a.contains("31"), "{a}");
        sc.proof = None;
        let (fixed, a) = answer::summary(&sc, &b.rows).unwrap();
        assert!(!fixed && a.lines().count() == 2 && a.contains("19,635") && a.contains("24,347"));
    }
    #[test]
    fn parameters_and_cache() {
        let sc = larin().remove(5);
        let mut cache = ScanCache::default();
        for tick in -96..=24 {
            let a = tick as f64 / 24.;
            let p = HashMap::from([("a".to_string(), a)]);
            let b = frame(&sc, &p, &mut cache);
            let want = if tick == -72 || tick == -2 || (0..12).contains(&tick) {
                "2"
            } else if tick < 0 {
                "3"
            } else {
                "1"
            };
            assert_eq!(b.rows[5].exact, want, "a={a}");
            assert_eq!(b.rows[6].exact, want, "a={a}");
            if tick == 0 {
                assert!(b.snaps.iter().any(|v| (v.1 + 1. / 12.).abs() < 1e-12));
                assert_eq!(b.snaps.len(), 2, "{:?}", b.snaps);
                assert_eq!(b.snaps[0].1, -3.0);
            }
        }
    }
    #[test]
    fn builtin_parameter() {
        let sc: Scene = serde_json::from_str(include_str!("../scenes/task18.json")).unwrap();
        let mut cache = ScanCache::default();
        for i in -400..=400 {
            let a = i as f64 / 100.;
            let b = frame(&sc, &HashMap::from([("a".to_string(), a)]), &mut cache);
            let want = if [-200, 50, 200].contains(&i) {
                "1"
            } else if i < -200 || (51..200).contains(&i) {
                "0"
            } else {
                "2"
            };
            assert_eq!(b.rows[0].exact, want, "a={a}");
            if i == 400 {
                assert_eq!(b.rows[2].approx, "≈ 10,000");
                assert_eq!(
                    b.snaps.iter().map(|v| v.1).collect::<Vec<_>>(),
                    vec![-2., 0.5, 2.]
                );
            }
        }
    }
    #[test]
    fn arithmetic_overflow() {
        let e = expr::parse("10000000000^4").unwrap();
        let v = expr::eval(&e, &expr::Env::new()).unwrap();
        assert!(v.f.is_finite() && v.ex.is_none());
    }
}

#[test]
fn import_forms() {
    let src = include_str!("../scenes/EMG_Larin_509_fixed.json");
    let scenes = loader::parse_any(src).unwrap();
    assert_eq!(scenes.len(), 7);
    let one = serde_json::to_string(&scenes[0]).unwrap();
    let wrapped = format!("\u{feff}```json\n[{one}]\n```");
    assert_eq!(loader::parse_any(&wrapped).unwrap().len(), 1);
    assert_eq!(loader::parse_any(&one).unwrap().len(), 1);
    assert!(loader::parse_any("[]").is_err());
    let mut bad = scenes[0].clone();
    bad.params[0].step = 0.;
    assert!(loader::parse_any(&serde_json::to_string(&bad).unwrap()).is_err());
    for src in [
        include_str!("../scenes/task14.json"),
        include_str!("../scenes/task16.json"),
        include_str!("../scenes/task17.json"),
        include_str!("../scenes/task18.json"),
    ] {
        assert_eq!(loader::parse_any(src).unwrap().len(), 1);
    }
}

#[path = "../src/formula.rs"]
mod formula;
#[path = "../src/mathtex.rs"]
mod mathtex;
#[test]
fn formulas_for_all_scenes() {
    let ctx = egui::Context::default();
    let mut count = 0;
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(390., 10000.),
        )),
        ..Default::default()
    };
    let scenes = loader::parse_any(include_str!("../scenes/EMG_Larin_509_fixed.json")).unwrap();
    let out = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            for scene in &scenes {
                for body in [&scene.problem, &scene.proof].into_iter().flatten() {
                    for block in latex::blocks(body) {
                        if let latex::Block::Math(tex) = block {
                            let b = mathtex::layout_math(ctx, &tex, 17.);
                            assert!(b.w.is_finite() && b.w > 0.);
                            formula::display(ui, &tex, egui::Color32::WHITE);
                            count += 1;
                        }
                    }
                }
            }
        });
    });
    assert!(count >= 30 && !out.shapes.is_empty());
}
#[path = "../src/desk.rs"]
mod desk;
#[path = "../src/runner.rs"]
pub mod runner;
#[cfg(test)]
mod screen;
#[path = "../src/theme.rs"]
mod theme;
