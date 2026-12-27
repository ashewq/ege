//! Резолв сцены (params → vars → points) → примитивы + строки вычислений.
//! Вращение 3d — матрица (трекбол): сингулярностей yaw/pitch нет.

use crate::latex;
use crate::{
    expr::{self, Env, Val},
    paint::*,
    scene::*,
};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

pub type P3 = [f64; 3];
pub type P2 = [f32; 2];
pub type Mat3 = [[f64; 3]; 3];

/* ---------- матрицы вращения ---------- */

pub fn mat_yaw_pitch(yaw_deg: f32, pitch_deg: f32) -> Mat3 {
    mat_mul(
        &mat_rot_x(pitch_deg as f64 * std::f64::consts::PI / 180.0),
        &mat_rot_y(yaw_deg as f64 * std::f64::consts::PI / 180.0),
    )
}
pub fn mat_rot_x(a: f64) -> Mat3 {
    let (c, s) = (a.cos(), a.sin());
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}
pub fn mat_rot_y(a: f64) -> Mat3 {
    let (c, s) = (a.cos(), a.sin());
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
pub fn mat_mul(a: &Mat3, b: &Mat3) -> Mat3 {
    let mut r = [[0.0f64; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    r
}

/* ---------- типы кадра ---------- */

pub struct View {
    pub rot: Mat3,
    pub zoom: f32,
    pub pan: [f32; 2],
    /// Заморозка автоподгонки на время захвата вершины: (масштаб, центр)
    pub fit_lock: Option<(f32, [f64; 3])>,
}

pub struct Row {
    pub name: String,
    pub exact: String,
    pub approx: String,
    pub answer: bool,
    pub hl: Vec<String>,
}

pub struct Built {
    pub prims: Vec<Prim>,
    pub rows: Vec<Row>,
    pub snaps: Vec<(String, f64)>,
    pub err: Option<String>,
    /// Экранные позиции именованных точек (для захвата мышью)
    pub handles: Vec<(String, P2)>,
    /// Текущие (масштаб, центр) — чтобы можно было их заморозить
    pub fit: (f32, [f64; 3]),
}

#[derive(Default)]
pub struct ScanCache {
    key: u64,
    counts: Vec<(f64, usize)>,
    snaps: Vec<(String, f64)>,
}

/* ---------- векторная математика ---------- */

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn dist(a: P3, b: P3) -> f64 {
    let d = sub(a, b);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}
fn ekey(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.into(), b.into())
    } else {
        (b.into(), a.into())
    }
}
fn unit2(d: P2) -> P2 {
    let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
    [d[0] / l, d[1] / l]
}

pub fn circumcenter(a: P3, b: P3, c: P3) -> Option<P3> {
    let d = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    if d.abs() < 1e-9 {
        return None;
    }
    let (a2, b2, c2) = (
        a[0] * a[0] + a[1] * a[1],
        b[0] * b[0] + b[1] * b[1],
        c[0] * c[0] + c[1] * c[1],
    );
    let ux = (a2 * (b[1] - c[1]) + b2 * (c[1] - a[1]) + c2 * (a[1] - b[1])) / d;
    let uy = (a2 * (c[0] - b[0]) + b2 * (a[0] - c[0]) + c2 * (b[0] - a[0])) / d;
    Some([ux, uy, 0.0])
}

/* ---------- поиск корней (знак + касания) ---------- */

fn push_root(out: &mut Vec<f64>, x: f64, tol: f64) {
    if x.is_finite() && out.iter().all(|&r| (r - x).abs() > tol) {
        out.push(x);
    }
}

/// Без второй части (экстремумы с |F|≈0) теряются все кратные корни —
/// а в №18 все три ответа именно такие.
pub fn find_roots(mut f: impl FnMut(f64) -> f64, lo: f64, hi: f64, n: usize) -> Vec<f64> {
    let n = n.max(16);
    let tol = (hi - lo) * 1e-4;
    let mut out: Vec<f64> = Vec::new();
    let xs: Vec<(f64, f64)> = (0..=n)
        .map(|i| {
            let x = lo + (hi - lo) * i as f64 / n as f64;
            (x, f(x))
        })
        .collect();

    for w in xs.windows(2) {
        let (x0, y0) = w[0];
        let (x1, y1) = w[1];
        if !y0.is_finite() || !y1.is_finite() {
            continue;
        }
        if y0.abs() < 1e-9 {
            push_root(&mut out, x0, tol);
        }
        if y0 * y1 < 0.0 {
            let (mut a, mut b, mut fa) = (x0, x1, y0);
            for _ in 0..64 {
                let m = 0.5 * (a + b);
                let fm = f(m);
                if fa * fm <= 0.0 {
                    b = m;
                } else {
                    a = m;
                    fa = fm;
                }
            }
            push_root(&mut out, 0.5 * (a + b), tol);
        }
    }

    for w in xs.windows(3) {
        let (x0, y0) = w[0];
        let (_, y1) = w[1];
        let (x2, y2) = w[2];
        if !y0.is_finite() || !y1.is_finite() || !y2.is_finite() {
            continue;
        }
        let (d0, d1) = (y1 - y0, y2 - y1);
        if (d0 < 0.0 && d1 > 0.0) || (d0 > 0.0 && d1 < 0.0) {
            let sgn = if d0 < 0.0 { 1.0 } else { -1.0 };
            let (mut a, mut b) = (x0, x2);
            let g = 0.618_033_988_749_894_9;
            let (mut c, mut d) = (b - g * (b - a), a + g * (b - a));
            let (mut fc, mut fd) = (sgn * f(c), sgn * f(d));
            for _ in 0..60 {
                if fc < fd {
                    b = d;
                    d = c;
                    fd = fc;
                    c = b - g * (b - a);
                    fc = sgn * f(c);
                } else {
                    a = c;
                    c = d;
                    fc = fd;
                    d = a + g * (b - a);
                    fd = sgn * f(d);
                }
            }
            let xm = 0.5 * (a + b);
            if f(xm).abs() < 1e-6 {
                push_root(&mut out, xm, tol);
            }
        }
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn roots_of(ast: &expr::Expr, env: &Env, lo: f64, hi: f64, n: usize) -> Vec<f64> {
    let mut e2 = env.clone();
    let f = |x: f64| {
        e2.insert("x".into(), Val::bare(x));
        expr::eval(ast, &e2).map(|v| v.f).unwrap_or(f64::NAN)
    };
    find_roots(f, lo, hi, n)
}

/* ---------- резолв сцены ---------- */

fn resolve(
    sc: &Scene,
    params: &HashMap<String, f64>,
) -> Result<(Env, HashMap<String, P3>), String> {
    let mut env = Env::new();
    env.insert("pi".into(), Val::bare(std::f64::consts::PI));
    env.insert("e".into(), Val::bare(std::f64::consts::E));
    for p in &sc.params {
        let v = params
            .get(&p.id)
            .copied()
            .unwrap_or(p.default)
            .clamp(p.min, p.max);
        env.insert(p.id.clone(), Val::n(v));
    }
    for v in &sc.vars {
        let val = expr::eval(
            &expr::parse(&v.expr).map_err(|e| format!("var {}: {e}", v.id))?,
            &env,
        )
        .map_err(|e| format!("var {}: {e}", v.id))?;
        env.insert(v.id.clone(), val);
    }
    let mut pts: HashMap<String, P3> = HashMap::new();
    for pd in &sc.points {
        let p = match &pd.at {
            PointAt::Coords(cs) => {
                let mut a = [0.0; 3];
                for (i, c) in cs.iter().enumerate().take(3) {
                    a[i] = expr::eval(&expr::parse(c)?, &env)
                        .map_err(|e| format!("точка {}: {e}", pd.id))?
                        .f;
                }
                a
            }
            PointAt::Call(s) => {
                let open = s
                    .find('(')
                    .ok_or_else(|| format!("точка {}: ожидался вызов", pd.id))?;
                let name = s[..open].trim();
                let inner = s[open + 1..]
                    .trim()
                    .strip_suffix(')')
                    .ok_or_else(|| format!("точка {}: нет ')'", pd.id))?;
                let args: Vec<&str> = inner.split(',').map(|x| x.trim()).collect();
                let gp = |n: &str| -> Result<P3, String> {
                    pts.get(n)
                        .copied()
                        .ok_or_else(|| format!("точка '{n}' ещё не определена (порядок важен)"))
                };
                match name {
                    "midpoint" | "lerp" => {
                        if args.len() < 2 {
                            return Err("lerp/midpoint: мало аргументов".into());
                        }
                        let (a, b) = (gp(args[0])?, gp(args[1])?);
                        let t = if name == "midpoint" {
                            0.5
                        } else {
                            if args.len() < 3 {
                                return Err("lerp(P,Q,t): нет t".into());
                            }
                            expr::eval(&expr::parse(args[2])?, &env)?.f
                        };
                        [
                            a[0] + (b[0] - a[0]) * t,
                            a[1] + (b[1] - a[1]) * t,
                            a[2] + (b[2] - a[2]) * t,
                        ]
                    }
                    "circumcenter" => {
                        if args.len() < 3 {
                            return Err("circumcenter(A,B,C)".into());
                        }
                        circumcenter(gp(args[0])?, gp(args[1])?, gp(args[2])?)
                            .ok_or("вырожденная окружность")?
                    }
                    _ => return Err(format!("неизвестный конструктор '{name}'")),
                }
            }
        };
        pts.insert(pd.id.clone(), p);
    }
    Ok((env, pts))
}

/* ---------- камера ---------- */

struct Cam {
    m: Mat3,
    s: f32,
    cx: f32,
    cyy: f32,
    off: P3,
    pan: [f32; 2],
    mode: Mode,
}

impl Cam {
    fn rot(&self, p: P3) -> P3 {
        if self.mode == Mode::D2 {
            return p;
        }
        let m = &self.m;
        [
            m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2],
            m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2],
            m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2],
        ]
    }
    fn scr(&self, p: P3) -> P2 {
        let r = self.rot(p);
        [
            self.cx + (r[0] - self.off[0]) as f32 * self.s + self.pan[0],
            self.cyy - (r[1] - self.off[1]) as f32 * self.s + self.pan[1],
        ]
    }
}

/* ---------- форматирование ---------- */

fn fmt(v: f64) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    let s = format!("{v:.3}");
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}

fn tmpl(s: &str, env: &Env) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        out += &rest[..i];
        if let Some(j) = rest[i..].find('}') {
            let key = &rest[i + 1..i + j];
            out += &env
                .get(key)
                .map(|v| fmt(v.f))
                .unwrap_or_else(|| format!("{{{key}}}"));
            rest = &rest[i + j + 1..];
        } else {
            out += &rest[i..];
            rest = "";
        }
    }
    out += rest;
    out
}

fn fx(ehl: &[String], layer: &str, hl: &[String]) -> (f32, f32) {
    if hl.is_empty() {
        return (1.0, 0.0);
    }
    let set: HashSet<&str> = hl.iter().map(|s| s.as_str()).collect();
    let matched = ehl.iter().any(|t| set.contains(t.as_str())) || set.contains(layer);
    if matched {
        (1.0, 0.8)
    } else {
        (0.15, 0.0)
    }
}

/* ---------- скан по параметру ---------- */

fn scan_key(
    sc: &Scene,
    scene_hash: u64,
    params: &HashMap<String, f64>,
    param: &str,
    lo: f64,
    hi: f64,
    steps: usize,
    target: usize,
) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    scene_hash.hash(&mut h);
    param.hash(&mut h);
    lo.to_bits().hash(&mut h);
    hi.to_bits().hash(&mut h);
    steps.hash(&mut h);
    target.hash(&mut h);
    let mut others: Vec<&String> = sc
        .params
        .iter()
        .map(|p| &p.id)
        .filter(|id| *id != param)
        .collect();
    others.sort();
    for id in others {
        id.hash(&mut h);
        params
            .get(id)
            .copied()
            .unwrap_or(0.0)
            .to_bits()
            .hash(&mut h);
    }
    h.finish()
}

fn compute_scan(
    sc: &Scene,
    params: &HashMap<String, f64>,
    param: &str,
    lo: f64,
    hi: f64,
    steps: usize,
    target: usize,
) -> (Vec<(f64, usize)>, Vec<(String, f64)>) {
    let roots_el = sc.elements.iter().find_map(|e| match e {
        Element::Roots {
            expr,
            domain,
            samples,
            ..
        } => Some((expr.clone(), *domain, samples.unwrap_or(320))),
        _ => None,
    });
    let Some((rexpr, domain, ns)) = roots_el else {
        return (vec![], vec![]);
    };
    let ast = match expr::parse(&rexpr) {
        Ok(a) => a,
        Err(_) => return (vec![], vec![]),
    };

    let steps = steps.clamp(20, 2000);
    let mut counts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let v = lo + (hi - lo) * i as f64 / steps as f64;
        let mut pp = params.clone();
        pp.insert(param.to_string(), v);
        let cnt = match resolve(sc, &pp) {
            Ok((env, _)) => roots_of(&ast, &env, domain[0], domain[1], ns).len(),
            Err(_) => 0,
        };
        counts.push((v, cnt));
    }

    let mut snaps = Vec::new();
    let mut i = 0;
    while i < counts.len() {
        if counts[i].1 != target {
            i += 1;
            continue;
        }
        let start = i;
        while i + 1 < counts.len() && counts[i + 1].1 == target {
            i += 1;
        }
        let end = i;
        if start == end {
            snaps.push((param.to_string(), counts[start].0));
        } else {
            snaps.push((param.to_string(), counts[start].0));
            snaps.push((param.to_string(), counts[end].0));
        }
        i += 1;
    }
    for (_, v) in snaps.iter_mut() {
        *v = (*v * 1e9).round() / 1e9;
    }
    (counts, snaps)
}

/* ---------- сборка кадра ---------- */

pub fn build(
    sc: &Scene,
    scene_hash: u64,
    params: &HashMap<String, f64>,
    layers: &HashMap<String, bool>,
    v: &View,
    wh: (f32, f32),
    hl: &[String],
    cache: &mut ScanCache,
) -> Built {
    match try_build(sc, scene_hash, params, layers, v, wh, hl, cache) {
        Ok(b) => b,
        Err(e) => Built {
            prims: vec![],
            rows: vec![],
            snaps: vec![],
            err: Some(e),
            handles: vec![],
            fit: (1.0, [0.0; 3]),
        },
    }
}

/// Автоподгонка: масштаб + центр по всем точкам сцены.
fn fit_camera(sc: &Scene, pts: &HashMap<String, P3>, v: &View, wh: (f32, f32)) -> (f32, [f64; 3]) {
    if let Some(lock) = v.fit_lock {
        return lock;
    }
    let n = pts.len().max(1) as f64;
    let sum = pts
        .values()
        .fold([0.0; 3], |a, p| [a[0] + p[0], a[1] + p[1], a[2] + p[2]]);
    let centroid = [sum[0] / n, sum[1] / n, sum[2] / n];
    let minwh = wh.0.min(wh.1).max(50.0);
    if sc.mode == Mode::D3 {
        let radius = pts
            .values()
            .map(|p| dist(*p, centroid))
            .fold(0.0f64, f64::max)
            .max(1e-6);
        (v.zoom * 0.40 * minwh / radius as f32, [0.0; 3])
    } else {
        let xs: Vec<f64> = pts.values().map(|p| p[0]).collect();
        let ys: Vec<f64> = pts.values().map(|p| p[1]).collect();
        let x0 = xs.iter().cloned().fold(f64::INFINITY, f64::min);
        let x1 = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let y0 = ys.iter().cloned().fold(f64::INFINITY, f64::min);
        let y1 = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let span = (x1 - x0).max(y1 - y0).max(1e-6);
        (
            v.zoom * 0.66 * minwh / span as f32,
            [(x0 + x1) / 2.0, (y0 + y1) / 2.0, 0.0],
        )
    }
}

/// Быстрый зонд: только точки → экран, без элементов/корней/скана.
/// Нужен для расчёта градиентов при захвате вершины.
pub fn probe(
    sc: &Scene,
    params: &HashMap<String, f64>,
    v: &View,
    wh: (f32, f32),
) -> Option<(HashMap<String, P2>, f32, [f64; 3])> {
    let (_, pts) = resolve(sc, params).ok()?;
    let (s, off) = fit_camera(sc, &pts, v, wh);
    let cam = Cam {
        m: v.rot,
        s,
        cx: wh.0 / 2.0,
        cyy: wh.1 / 2.0,
        off,
        pan: v.pan,
        mode: sc.mode,
    };
    let scr = pts.iter().map(|(k, p)| (k.clone(), cam.scr(*p))).collect();
    Some((scr, s, off))
}

fn try_build(
    sc: &Scene,
    scene_hash: u64,
    params: &HashMap<String, f64>,
    layers: &HashMap<String, bool>,
    v: &View,
    wh: (f32, f32),
    hl: &[String],
    cache: &mut ScanCache,
) -> Result<Built, String> {
    let (mut env, pts) = resolve(sc, params)?;

    // --- pre-pass: корни → nroots / root1..N ---
    let mut root_sets: Vec<Vec<f64>> = Vec::new();
    for el in &sc.elements {
        if let Element::Roots {
            expr: fe,
            domain,
            samples,
            ..
        } = el
        {
            let ast = expr::parse(fe).map_err(|e| format!("roots: {e}"))?;
            let rs = roots_of(&ast, &env, domain[0], domain[1], samples.unwrap_or(800));
            env.insert("nroots".into(), Val::n(rs.len() as f64));
            for (i, r) in rs.iter().enumerate() {
                env.insert(format!("root{}", i + 1), Val::bare(*r));
            }
            root_sets.push(rs);
        }
    }

    // --- строки вычислений ---
    let mut rows = Vec::new();
    for c in &sc.calcs {
        let val = expr::parse(&c.expr).and_then(|a| expr::eval(&a, &env));
        let (exact, approx) = match val {
            Ok(val) if val.f.is_finite() => (
                if c.exact {
                    val.ex.map(|x| x.pretty()).unwrap_or_else(|| "—".into())
                } else {
                    "—".into()
                },
                format!("≈ {:.3}{}", val.f, c.unit.as_deref().unwrap_or("")).replace('.', ","),
            ),
            _ => ("—".into(), "нет".into()),
        };
        rows.push(Row {
            name: latex::to_unicode(&c.name),
            exact,
            approx,
            answer: c.answer,
            hl: c.hl.clone(),
        });
    }

    // --- камера ---
    let (s, off) = fit_camera(sc, &pts, v, wh);
    let n = pts.len().max(1) as f64;
    let sum = pts
        .values()
        .fold([0.0; 3], |a, p| [a[0] + p[0], a[1] + p[1], a[2] + p[2]]);
    let centroid = [sum[0] / n, sum[1] / n, sum[2] / n];
    let cam = Cam {
        m: v.rot,
        s,
        cx: wh.0 / 2.0,
        cyy: wh.1 / 2.0,
        off,
        pan: v.pan,
        mode: sc.mode,
    };
    let scr: HashMap<String, P2> = pts.iter().map(|(k, p)| (k.clone(), cam.scr(*p))).collect();
    let cs = cam.scr(centroid);
    let handles: Vec<(String, P2)> = scr
        .iter()
        .filter(|(k, _)| !k.starts_with('W'))
        .map(|(k, p)| (k.clone(), *p))
        .collect();
    let pt = |name: &str| -> Result<P2, String> {
        scr.get(name)
            .copied()
            .ok_or_else(|| format!("нет точки '{name}'"))
    };
    let on = |l: &str| *layers.get(l).unwrap_or(&true);

    // --- видимость рёбер по нормалям граней ---
    let mut vis: HashMap<(String, String), bool> = HashMap::new();
    let mut faces_draw: Vec<(f32, Vec<P2>, Col)> = Vec::new();
    let cr = cam.rot(centroid);
    for el in &sc.elements {
        if let Element::Faces {
            polys,
            color,
            hl: ehl,
            layer,
        } = el
        {
            let base = Col::parse(color.as_deref().unwrap_or("cyan:0.09"));
            let (af, _) = fx(ehl, layer, hl);
            for poly in polys {
                if poly.len() < 3 {
                    continue;
                }
                let rp: Vec<P3> = poly
                    .iter()
                    .filter_map(|nm| pts.get(nm).map(|p| cam.rot(*p)))
                    .collect();
                if rp.len() != poly.len() {
                    continue;
                }
                let nrm = cross(sub(rp[1], rp[0]), sub(rp[2], rp[0]));
                let fc = [
                    (rp[0][0] + rp[1][0] + rp[2][0]) / 3.0,
                    (rp[0][1] + rp[1][1] + rp[2][1]) / 3.0,
                    (rp[0][2] + rp[1][2] + rp[2][2]) / 3.0,
                ];
                let outward = dot(nrm, sub(fc, cr)) >= 0.0;
                let front = if outward { nrm[2] > 0.0 } else { nrm[2] < 0.0 };
                for i in 0..poly.len() {
                    let k = ekey(&poly[i], &poly[(i + 1) % poly.len()]);
                    let e = vis.entry(k).or_insert(false);
                    *e |= front;
                }
                let z = ((rp[0][2] + rp[1][2] + rp[2][2]) / 3.0) as f32;
                let sp2: Vec<P2> = poly.iter().filter_map(|nm| scr.get(nm).copied()).collect();
                let c = if front { base } else { base.alpha(0.45) };
                faces_draw.push((z, sp2, c.alpha(af)));
            }
        }
    }

    let mut prims: Vec<Prim> = Vec::new();

    // --- painter-батч ---
    if sc.mode == Mode::D3 {
        let mut batch: Vec<(f32, Vec<Prim>)> = Vec::new();
        for el in &sc.elements {
            if let Element::Faces { layer, .. } = el {
                if on(layer) {
                    for (z, sp2, c) in &faces_draw {
                        batch.push((
                            *z,
                            vec![Prim::Poly {
                                pts: sp2.clone(),
                                closed: true,
                                fill: Some(*c),
                                stroke: None,
                            }],
                        ));
                    }
                }
            }
            if let Element::Polygon {
                pts: names,
                layer,
                sort3d: true,
                fill,
                stroke,
                width,
                hl: ehl,
                ..
            } = el
            {
                if !on(layer) {
                    continue;
                }
                let (af, wb) = fx(ehl, layer, hl);
                let sp2: Vec<P2> = names.iter().filter_map(|nm| scr.get(nm).copied()).collect();
                if sp2.is_empty() {
                    continue;
                }
                let z = names
                    .iter()
                    .filter_map(|nm| pts.get(nm))
                    .map(|p| cam.rot(*p)[2])
                    .sum::<f64>()
                    / sp2.len() as f64;
                let mut item = Vec::new();
                if let Some(f) = fill {
                    item.push(Prim::Poly {
                        pts: sp2.clone(),
                        closed: true,
                        fill: Some(Col::parse(f).alpha(af)),
                        stroke: None,
                    });
                }
                if let Some(st) = stroke {
                    item.push(Prim::Poly {
                        pts: sp2,
                        closed: true,
                        fill: None,
                        stroke: Some((Col::parse(st).alpha(af), width.unwrap_or(2.2) + wb)),
                    });
                }
                batch.push((z as f32, item));
            }
        }
        batch.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, item) in batch {
            prims.extend(item);
        }
    }

    // --- элементы в порядке объявления ---
    let mut root_idx = 0usize;
    for el in &sc.elements {
        if !on(el.layer()) {
            if matches!(el, Element::Roots { .. }) {
                root_idx += 1;
            }
            continue;
        }
        if sc.mode == Mode::D3
            && matches!(
                el,
                Element::Faces { .. } | Element::Polygon { sort3d: true, .. }
            )
        {
            continue;
        }
        let (af, wb) = fx(el.hl(), el.layer(), hl);
        match el {
            Element::Faces { .. } => {}

            Element::Segment {
                pts: names,
                color,
                width,
                style,
                ..
            } => {
                if names.len() < 2 {
                    continue;
                }
                prims.push(Prim::Line {
                    a: pt(&names[0])?,
                    b: pt(&names[1])?,
                    c: Col::parse(color.as_deref().unwrap_or("cyan")).alpha(af),
                    w: width.unwrap_or(2.0) + wb,
                    dash: dash_pattern(style.as_deref()),
                });
            }

            Element::Polygon {
                pts: names,
                fill,
                stroke,
                width,
                ..
            } => {
                let sp2: Vec<P2> = names.iter().map(|nm| pt(nm)).collect::<Result<_, _>>()?;
                if let Some(f) = fill {
                    prims.push(Prim::Poly {
                        pts: sp2.clone(),
                        closed: true,
                        fill: Some(Col::parse(f).alpha(af)),
                        stroke: None,
                    });
                }
                if let Some(st) = stroke {
                    prims.push(Prim::Poly {
                        pts: sp2,
                        closed: true,
                        fill: None,
                        stroke: Some((Col::parse(st).alpha(af), width.unwrap_or(2.0) + wb)),
                    });
                }
            }

            Element::Edges {
                segs,
                hidden,
                color,
                ..
            } => {
                let c = Col::parse(color.as_deref().unwrap_or("cyan")).alpha(af);
                for sg in segs {
                    if sg.len() < 2 {
                        continue;
                    }
                    let visible = vis.get(&ekey(&sg[0], &sg[1])).copied().unwrap_or(true);
                    if visible {
                        prims.push(Prim::Line {
                            a: pt(&sg[0])?,
                            b: pt(&sg[1])?,
                            c,
                            w: 2.0 + wb,
                            dash: None,
                        });
                    } else if hidden.as_deref().map(|h| on(h)).unwrap_or(false) {
                        prims.push(Prim::Line {
                            a: pt(&sg[0])?,
                            b: pt(&sg[1])?,
                            c: c.alpha(0.45),
                            w: 1.3,
                            dash: Some(DASH),
                        });
                    }
                }
            }

            Element::Point {
                p, label, color, r, ..
            } => {
                let q = pt(p)?;
                let c = Col::parse(color.as_deref().unwrap_or("ink")).alpha(af);
                prims.push(Prim::Circle {
                    c: q,
                    r: r.unwrap_or(3.2),
                    fill: Some(c),
                    stroke: None,
                });
                if let Some(lb) = label {
                    let d = [q[0] - cs[0], q[1] - cs[1]];
                    let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-3);
                    prims.push(Prim::Text {
                        p: [q[0] + d[0] / l * 17.0, q[1] + d[1] / l * 17.0],
                        s: latex::to_unicode(lb),
                        size: 17.0,
                        c,
                    });
                }
            }

            Element::CircleThrough {
                pts: names, color, ..
            } => {
                if names.len() < 3 {
                    continue;
                }
                let (Some(&wa), Some(&wb2), Some(&wc)) =
                    (pts.get(&names[0]), pts.get(&names[1]), pts.get(&names[2]))
                else {
                    continue;
                };
                if let Some(cc) = circumcenter(wa, wb2, wc) {
                    let col = Col::parse(color.as_deref().unwrap_or("cyan")).alpha(af * 0.8);
                    prims.push(Prim::Circle {
                        c: cam.scr(cc),
                        r: dist(cc, wa) as f32 * cam.s,
                        fill: None,
                        stroke: Some((col, 1.4 + wb)),
                    });
                }
            }

            Element::Angle {
                vertex,
                from,
                to,
                label,
                color,
                double,
                r,
                ..
            } => {
                let (vv, pp, qq) = (pt(vertex)?, pt(from)?, pt(to)?);
                let col = Col::parse(color.as_deref().unwrap_or("amber")).alpha(af);
                let a1 = (pp[1] - vv[1]).atan2(pp[0] - vv[0]);
                let a2 = (qq[1] - vv[1]).atan2(qq[0] - vv[0]);
                let mut d = a2 - a1;
                d = ((d + std::f32::consts::PI).rem_euclid(2.0 * std::f32::consts::PI))
                    - std::f32::consts::PI;
                let l1 = ((pp[0] - vv[0]).powi(2) + (pp[1] - vv[1]).powi(2)).sqrt();
                let l2 = ((qq[0] - vv[0]).powi(2) + (qq[1] - vv[1]).powi(2)).sqrt();
                let rr = r.unwrap_or(26.0).min(0.34 * l1).min(0.34 * l2);
                if rr < 7.0 {
                    continue;
                }
                let radii: Vec<f32> = if *double {
                    vec![rr, rr + 4.0]
                } else {
                    vec![rr]
                };
                for rad in radii {
                    let arc: Vec<P2> = (0..=28)
                        .map(|i| {
                            let a = a1 + d * i as f32 / 28.0;
                            [vv[0] + rad * a.cos(), vv[1] + rad * a.sin()]
                        })
                        .collect();
                    prims.push(Prim::Poly {
                        pts: arc,
                        closed: false,
                        fill: None,
                        stroke: Some((col, 1.5 + wb)),
                    });
                }
                if let Some(lb) = label {
                    let am = a1 + d / 2.0;
                    let rl = rr + if *double { 4.0 } else { 0.0 } + 16.0;
                    prims.push(Prim::Text {
                        p: [vv[0] + rl * am.cos(), vv[1] + rl * am.sin()],
                        s: latex::to_unicode(&tmpl(lb, &env)),
                        size: 14.0,
                        c: col,
                    });
                }
            }

            Element::RightAngle {
                vertex,
                p1,
                p2,
                color,
                size,
                ..
            } => {
                let (vv, pp, qq) = (pt(vertex)?, pt(p1)?, pt(p2)?);
                let u = unit2([pp[0] - vv[0], pp[1] - vv[1]]);
                let w2 = unit2([qq[0] - vv[0], qq[1] - vv[1]]);
                let sz = size.unwrap_or(12.0);
                let a = [vv[0] + u[0] * sz, vv[1] + u[1] * sz];
                let b = [a[0] + w2[0] * sz, a[1] + w2[1] * sz];
                let c = [vv[0] + w2[0] * sz, vv[1] + w2[1] * sz];
                prims.push(Prim::Poly {
                    pts: vec![a, b, c],
                    closed: false,
                    fill: None,
                    stroke: Some((
                        Col::parse(color.as_deref().unwrap_or("amber")).alpha(af),
                        1.4 + wb,
                    )),
                });
            }

            Element::Dim {
                p1,
                p2,
                label,
                color,
                offset,
                side,
                ..
            } => {
                let (a, b) = (pt(p1)?, pt(p2)?);
                let d = [b[0] - a[0], b[1] - a[1]];
                let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
                if len < 14.0 {
                    continue;
                }
                let nn = [-d[1] / len, d[0] / len];
                let sg = match side {
                    Some(x) if *x != 0.0 => x.signum(),
                    _ => {
                        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                        if (cs[0] - mid[0]) * nn[0] + (cs[1] - mid[1]) * nn[1] > 0.0 {
                            -1.0
                        } else {
                            1.0
                        }
                    }
                };
                let offv = offset.unwrap_or(30.0).abs() * sg;
                let col = Col::parse(color.as_deref().unwrap_or("cyan")).alpha(af);
                let aa = [a[0] + nn[0] * offv, a[1] + nn[1] * offv];
                let bb = [b[0] + nn[0] * offv, b[1] + nn[1] * offv];
                for (p, q) in [(a, aa), (b, bb)] {
                    prims.push(Prim::Line {
                        a: [p[0] + nn[0] * sg * 4.0, p[1] + nn[1] * sg * 4.0],
                        b: [q[0] + nn[0] * sg * 4.0, q[1] + nn[1] * sg * 4.0],
                        c: col.alpha(0.7),
                        w: 0.8,
                        dash: None,
                    });
                }
                prims.push(Prim::Line {
                    a: aa,
                    b: bb,
                    c: col,
                    w: 1.1 + wb,
                    dash: None,
                });
                let u = [d[0] / len, d[1] / len];
                let perp = [-u[1], u[0]];
                for (tip, dir) in [(aa, u), (bb, [-u[0], -u[1]])] {
                    let b1 = [
                        tip[0] + dir[0] * 9.0 + perp[0] * 3.5,
                        tip[1] + dir[1] * 9.0 + perp[1] * 3.5,
                    ];
                    let b2 = [
                        tip[0] + dir[0] * 9.0 - perp[0] * 3.5,
                        tip[1] + dir[1] * 9.0 - perp[1] * 3.5,
                    ];
                    prims.push(Prim::Poly {
                        pts: vec![tip, b1, b2],
                        closed: true,
                        fill: Some(col),
                        stroke: None,
                    });
                }
                if let Some(lb) = label {
                    let mid = [
                        (aa[0] + bb[0]) / 2.0 + nn[0] * sg * 13.0,
                        (aa[1] + bb[1]) / 2.0 + nn[1] * sg * 13.0,
                    ];
                    prims.push(Prim::Text {
                        p: mid,
                        s: latex::to_unicode(&tmpl(lb, &env)),
                        size: 15.0,
                        c: col,
                    });
                }
            }

            Element::Plot {
                expr: fe,
                domain,
                color,
                width,
                samples,
                style,
                ..
            } => {
                let ast = expr::parse(fe).map_err(|e| format!("plot: {e}"))?;
                let ns = samples.unwrap_or(400).clamp(16, 4000);
                let col = Col::parse(color.as_deref().unwrap_or("cyan")).alpha(af);
                let mut e2 = env.clone();
                let mut run: Vec<P2> = Vec::new();
                let lim_x = wh.0 * 2.0;
                let lim_y = wh.1 * 3.0;
                let flush = |prims: &mut Vec<Prim>, run: &mut Vec<P2>| {
                    if run.len() > 1 {
                        prims.push(Prim::Poly {
                            pts: std::mem::take(run),
                            closed: false,
                            fill: None,
                            stroke: Some((col, width.unwrap_or(2.2) + wb)),
                        });
                    } else {
                        run.clear();
                    }
                };
                for i in 0..=ns {
                    let x = domain[0] + (domain[1] - domain[0]) * i as f64 / ns as f64;
                    e2.insert("x".into(), Val::bare(x));
                    let y = match expr::eval(&ast, &e2) {
                        Ok(v) => v.f,
                        Err(_) => f64::NAN,
                    };
                    if !y.is_finite() {
                        flush(&mut prims, &mut run);
                        continue;
                    }
                    let q = cam.scr([x, y, 0.0]);
                    let out = q[0] < -lim_x || q[0] > lim_x || q[1] < -lim_y || q[1] > lim_y;
                    run.push(q);
                    if out {
                        let last = run[run.len() - 1];
                        flush(&mut prims, &mut run);
                        run.push(last);
                    }
                }
                flush(&mut prims, &mut run);
                let _ = style;
            }

            Element::Roots {
                color,
                on: yexpr,
                labels,
                ..
            } => {
                let rs = root_sets.get(root_idx).cloned().unwrap_or_default();
                root_idx += 1;
                let col = Col::parse(color.as_deref().unwrap_or("red")).alpha(af);
                let yast = yexpr.as_deref().map(expr::parse).transpose().ok().flatten();
                let mut e2 = env.clone();
                for r in rs {
                    let mut q = cam.scr([r, 0.0, 0.0]);
                    if let Some(ast) = &yast {
                        e2.insert("x".into(), Val::bare(r));
                        if let Ok(y) = expr::eval(ast, &e2) {
                            if y.f.is_finite() {
                                let p = cam.scr([r, y.f, 0.0]);
                                prims.push(Prim::Line {
                                    a: q,
                                    b: p,
                                    c: col.alpha(0.5),
                                    w: 1.0,
                                    dash: Some(DASH),
                                });
                                q = p;
                            }
                        }
                    }
                    prims.push(Prim::Circle {
                        c: q,
                        r: 5.0,
                        fill: Some(col),
                        stroke: None,
                    });
                    prims.push(Prim::Circle {
                        c: q,
                        r: 9.0,
                        fill: None,
                        stroke: Some((col.alpha(0.6), 1.2)),
                    });
                    if *labels {
                        prims.push(Prim::Text {
                            p: [q[0], q[1] + 20.0],
                            s: format!("x = {}", fmt(r)),
                            size: 13.0,
                            c: col,
                        });
                    }
                }
            }

            Element::ParamScan {
                param,
                min,
                max,
                steps,
                target,
                ..
            } => {
                let key = scan_key(sc, scene_hash, params, param, *min, *max, *steps, *target);
                if cache.key != key || cache.counts.is_empty() {
                    let (counts, snaps) =
                        compute_scan(sc, params, param, *min, *max, *steps, *target);
                    cache.key = key;
                    cache.counts = counts;
                    cache.snaps = snaps;
                }
                let (x0, x1) = (wh.0 * 0.08, wh.0 * 0.92);
                let (y0, y1) = (wh.1 - 58.0, wh.1 - 40.0);
                let span = (max - min).max(1e-9);
                let tx = |val: f64| x0 + (x1 - x0) * ((val - min) / span).clamp(0.0, 1.0) as f32;
                for i in 0..cache.counts.len().saturating_sub(1) {
                    let (val, cnt) = cache.counts[i];
                    let nxt = cache.counts[i + 1].0;
                    let c = match cnt {
                        0 => DIMC,
                        1 => RED,
                        2 => CYAN,
                        _ => AMBER,
                    };
                    let (a, b) = (tx(val), tx(nxt));
                    prims.push(Prim::Poly {
                        pts: vec![[a, y0], [b + 0.6, y0], [b + 0.6, y1], [a, y1]],
                        closed: true,
                        fill: Some(c.alpha(af * 0.85)),
                        stroke: None,
                    });
                }
                prims.push(Prim::Poly {
                    pts: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
                    closed: true,
                    fill: None,
                    stroke: Some((Col::parse("cyan:0.35").alpha(af), 1.0)),
                });
                for (pid, val) in &cache.snaps {
                    if pid != param {
                        continue;
                    }
                    let x = tx(*val);
                    prims.push(Prim::Poly {
                        pts: vec![[x, y0 - 3.0], [x - 5.0, y0 - 12.0], [x + 5.0, y0 - 12.0]],
                        closed: true,
                        fill: Some(RED.alpha(af)),
                        stroke: None,
                    });
                    let ex = crate::exact::Ex::from_f64(*val)
                        .map(|e| e.pretty())
                        .unwrap_or_else(|| fmt(*val));
                    prims.push(Prim::Text {
                        p: [x, y0 - 22.0],
                        s: ex,
                        size: 13.0,
                        c: RED.alpha(af),
                    });
                }
                let cur = params.get(param).copied().unwrap_or(*min);
                let x = tx(cur);
                prims.push(Prim::Line {
                    a: [x, y0 - 4.0],
                    b: [x, y1 + 4.0],
                    c: INK.alpha(af),
                    w: 1.6,
                    dash: None,
                });
                prims.push(Prim::Text {
                    p: [(x0 + x1) / 2.0, y1 + 14.0],
                    s: format!("скан по {param}: 0 / 1 / 2 / 3+ корней · цель = {target}"),
                    size: 12.0,
                    c: Col::parse("ink:0.6").alpha(af),
                });
                prims.push(Prim::Text {
                    p: [x0 - 22.0, (y0 + y1) / 2.0],
                    s: fmt(*min),
                    size: 12.0,
                    c: Col::parse("ink:0.6").alpha(af),
                });
                prims.push(Prim::Text {
                    p: [x1 + 22.0, (y0 + y1) / 2.0],
                    s: fmt(*max),
                    size: 12.0,
                    c: Col::parse("ink:0.6").alpha(af),
                });
            }
        }
    }

    // --- рамка листа + штамп ---
    let (w, h) = wh;
    prims.push(Prim::Poly {
        pts: vec![
            [8.0, 8.0],
            [w - 8.0, 8.0],
            [w - 8.0, h - 8.0],
            [8.0, h - 8.0],
        ],
        closed: true,
        fill: None,
        stroke: Some((Col::parse("cyan:0.35"), 1.0)),
    });
    prims.push(Prim::Poly {
        pts: vec![
            [w - 282.0, 72.0],
            [w - 12.0, 72.0],
            [w - 12.0, 120.0],
            [w - 282.0, 120.0],
        ],
        closed: true,
        fill: Some(Col(11, 28, 51, 235)),
        stroke: Some((Col::parse("cyan:0.3"), 1.0)),
    });
    prims.push(Prim::Text {
        p: [w - 147.0, 86.0],
        s: latex::to_unicode(&sc.title),
        size: 12.0,
        c: Col::parse("cyan:0.9"),
    });
    let psum: Vec<String> = sc
        .params
        .iter()
        .map(|p| {
            format!(
                "{}={}",
                p.id,
                fmt(env.get(&p.id).map(|v| v.f).unwrap_or(p.default))
            )
        })
        .collect();
    prims.push(Prim::Text {
        p: [w - 147.0, 106.0],
        s: format!("{} · ×{:.2}", psum.join(" · "), v.zoom),
        size: 11.0,
        c: Col::parse("ink:0.55"),
    });

    Ok(Built {
        prims,
        rows,
        snaps: cache.snaps.clone(),
        err: None,
        handles,
        fit: (s, off),
    })
}
