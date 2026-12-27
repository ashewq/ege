use crate::scene::{Bundle, Element, Scene};
use serde_json::Value;

pub fn parse_any(src: &str) -> Result<Vec<Scene>, String> {
    let scenes = parse_raw(src)?;
    for s in &scenes {
        for p in &s.params {
            if p.min > p.max || p.step <= 0. || !(p.min..=p.max).contains(&p.default) {
                return Err(format!(
                    "{} — проверьте границы, шаг и начальное значение {}",
                    s.title, p.id
                ));
            }
        }
        for element in &s.elements {
            match element {
                Element::Segment { pts, .. } if pts.len() != 2 => {
                    return Err(format!("{} — у отрезка должны быть две точки", s.title))
                }
                Element::Edges { segs, .. } if segs.iter().any(|e| e.len() != 2) => {
                    return Err(format!("{} — проверьте пары вершин", s.title))
                }
                Element::Plot { domain, .. } | Element::Roots { domain, .. }
                    if domain[0] > domain[1] =>
                {
                    return Err(format!("{} — обратный порядок границ domain", s.title))
                }
                Element::ParamScan {
                    param, min, max, ..
                } if min >= max || !s.params.iter().any(|p| &p.id == param) => {
                    return Err(format!(
                        "{} — проверьте диапазон сканирования {}",
                        s.title, param
                    ))
                }
                _ => {}
            }
        }
    }
    Ok(scenes)
}
fn trim_keys(v: &mut Value) {
    match v {
        Value::Object(m) => {
            let old = std::mem::take(m);
            for (k, mut val) in old {
                trim_keys(&mut val);
                m.insert(k.trim().to_string(), val);
            }
        }
        Value::Array(a) => {
            for x in a {
                trim_keys(x);
            }
        }
        Value::String(s) => {
            *s = s.trim().to_string();
        }
        _ => {}
    }
}

fn parse_raw(src: &str) -> Result<Vec<Scene>, String> {
    let src = src.trim().trim_start_matches('\u{feff}').trim();
    let src = src
        .strip_prefix("```json")
        .or_else(|| src.strip_prefix("```"))
        .and_then(|v| v.strip_suffix("```"))
        .unwrap_or(src);
    let mut v: Value = serde_json::from_str(src.trim()).map_err(|e| format!("JSON: {e}"))?;
    trim_keys(&mut v);
    if v.is_array() {
        let list: Vec<Scene> =
            serde_json::from_value(v).map_err(|e| format!("массив сцен: {e}"))?;
        if list.is_empty() {
            return Err("пустой массив сцен".into());
        }
        Ok(list)
    } else if v.get("scenes").is_some() {
        let b: Bundle = serde_json::from_value(v).map_err(|e| format!("вариант: {e}"))?;
        if b.scenes.is_empty() {
            return Err("в варианте нет сцен".into());
        }
        Ok(b.scenes)
    } else {
        let s: Scene = serde_json::from_value(v).map_err(|e| format!("сцена: {e}"))?;
        Ok(vec![s])
    }
}
