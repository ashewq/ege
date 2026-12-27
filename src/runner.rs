//! Exercise the same loader, scene builder and root finder used by the viewer.
use crate::{geom, loader};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    input: String,
    tolerance: f64,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    scene: usize,
    #[serde(default)]
    params: HashMap<String, f64>,
    #[serde(default)]
    rows: BTreeMap<usize, f64>,
    roots: Option<Vec<f64>>,
}
#[derive(Serialize)]
pub struct Check {
    pub field: String,
    pub expected: Vec<f64>,
    pub actual: Vec<f64>,
    pub ok: bool,
}
#[derive(Serialize)]
pub struct ResultCase {
    pub name: String,
    pub params: HashMap<String, f64>,
    pub checks: Vec<Check>,
    pub ok: bool,
    pub error: Option<String>,
}
#[derive(Serialize)]
pub struct Report {
    pub passed: usize,
    pub total: usize,
    pub tolerance: f64,
    pub results: Vec<ResultCase>,
}
fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{} — {e}", path.display()))
}
pub fn run(path: Option<&Path>) -> Result<Report, String> {
    let text = match path {
        Some(p) => read(p)?,
        None => include_str!("../tests/larin.json").to_owned(),
    };
    let suite: Suite = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Набор проверок — {e}"))?;
    let data = match path {
        Some(p) => read(&p.with_file_name(&suite.input))?,
        None => include_str!("../scenes/EMG_Larin_509_fixed.json").to_owned(),
    };
    evaluate(suite, &data)
}
fn evaluate(suite: Suite, data: &str) -> Result<Report, String> {
    let scenes = loader::parse_any(data)?;
    let tolerance = suite.tolerance;
    if suite.cases.is_empty() || tolerance < 0. || !tolerance.is_finite() {
        return Err("Пустой набор или неверная погрешность".into());
    }
    let mut results = vec![];
    let mut cache = geom::ScanCache::default();
    let view = geom::View {
        rot: geom::mat_yaw_pitch(-34., 22.),
        zoom: 1.,
        pan: [0.; 2],
        fit_lock: None,
    };
    for c in suite.cases {
        let sc = scenes
            .get(c.scene.wrapping_sub(1))
            .ok_or_else(|| format!("{} — нет задачи {}", c.name, c.scene))?;
        if c.rows.is_empty() && c.roots.is_none() {
            return Err(format!("{} — нет ожидаемых результатов", c.name));
        }
        for (id, x) in &c.params {
            if !sc
                .params
                .iter()
                .any(|p| p.id == *id && (p.min..=p.max).contains(x))
            {
                return Err(format!("{} — недопустимый параметр {id} = {x}", c.name));
            }
        }
        let layers = sc.layers.iter().map(|l| (l.id.clone(), l.on)).collect();
        let b = geom::build(
            sc,
            c.scene as u64,
            &c.params,
            &layers,
            &view,
            (940., 720.),
            &[],
            &mut cache,
        );
        let mut checks = vec![];
        let mut compare = |field: String, expected: Vec<f64>, actual: Vec<f64>| {
            let ok = expected.len() == actual.len()
                && expected
                    .iter()
                    .zip(&actual)
                    .all(|(e, a)| (e - a).abs() <= tolerance);
            checks.push(Check {
                field,
                expected,
                actual,
                ok,
            });
        };
        for (index, y) in c.rows {
            let calc = sc
                .calcs
                .get(index.wrapping_sub(1))
                .ok_or_else(|| format!("{} — нет строки {index}", c.name))?;
            compare(
                format!("{index} · {}", calc.expr),
                vec![y],
                b.rows
                    .get(index - 1)
                    .and_then(|r| r.value)
                    .into_iter()
                    .collect(),
            );
        }
        if let Some(expected) = c.roots {
            if b.err.is_none() && cache.first_roots().is_none() {
                return Err(format!("{} — отсутствует элемент roots", c.name));
            }
            compare(
                "Корни".into(),
                expected,
                if b.err.is_some() {
                    vec![]
                } else {
                    cache.first_roots().unwrap_or_default().to_vec()
                },
            );
        }
        let ok = b.err.is_none() && checks.iter().all(|v| v.ok);
        results.push(ResultCase {
            name: c.name,
            params: c.params,
            checks,
            ok,
            error: b.err,
        });
    }
    Ok(Report {
        passed: results.iter().filter(|v| v.ok).count(),
        total: results.len(),
        tolerance,
        results,
    })
}
pub fn cli(mut args: impl Iterator<Item = PathBuf>) -> ExitCode {
    let path = args.next();
    if args.next().is_some() {
        eprintln!("emg-tests --cli [suite.json]");
        return ExitCode::from(2);
    }
    match run(path.as_deref()) {
        Ok(r) => {
            println!("{}", serde_json::to_string_pretty(&r).unwrap());
            ExitCode::from(u8::from(r.passed != r.total))
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_suite() {
        let r = run(None).unwrap();
        for v in &r.results {
            if !v.ok {
                println!("{}", serde_json::to_string(v).unwrap());
            }
        }
        assert_eq!(r.passed, r.total);
    }
    #[test]
    fn changed_expectation_fails() {
        let mut s: Suite = serde_json::from_str(include_str!("../tests/larin.json")).unwrap();
        s.cases.truncate(1);
        s.cases[0].rows.insert(3, 3.);
        let r = evaluate(s, include_str!("../scenes/EMG_Larin_509_fixed.json")).unwrap();
        assert_eq!(r.passed, 0);
        assert!(!r.results[0].checks[1].ok)
    }
}
#[cfg(test)]
#[test]
fn rejects_empty_or_unknown_assertions() {
    let src = include_str!("../scenes/EMG_Larin_509_fixed.json");
    let mut suite: Suite = serde_json::from_str(include_str!("../tests/larin.json")).unwrap();
    suite.cases.clear();
    assert!(evaluate(suite, src).is_err());
    for key in ["0", "10"] {
        let s:Suite=serde_json::from_value(serde_json::json!({"input":"demo","tolerance":0,"cases":[{"name":"bad","scene":1,"rows":{(key):1}}]})).unwrap();
        assert!(evaluate(s, src).is_err());
    }
}
