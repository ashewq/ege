//! Мини-тайпсеттер математических формул (LaTeX-подмножество) для egui:
//! дроби в две ступени, корни с чертой, верхние/нижние индексы, курсив переменных,
//! рамка \boxed{...}.
use egui::{Color32, Context, Pos2, Stroke};

const ASC: f32 = 0.86;
const DESC: f32 = 0.22;

#[derive(Clone, Copy, PartialEq)]
pub enum Cls {
    Ord,
    Bin,
    Rel,
    Punct,
    Open,
    Close,
    Fn,
}

pub enum N {
    T(String, bool, Cls),
    Sp(f32),
    Frac(Box<N>, Box<N>),
    Sqrt(Box<N>),
    Boxed(Box<N>),
    Scr {
        base: Box<N>,
        sup: Option<Box<N>>,
        sub: Option<Box<N>>,
    },
    Row(Vec<N>),
}

pub enum ItemKind {
    Tx {
        t: String,
        x: f32,
        y: f32,
        s: f32,
        ital: bool,
    },
    Rl {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        th: f32,
    },
}
pub struct Item {
    pub kind: ItemKind,
}
pub struct B {
    pub w: f32,
    pub a: f32,
    pub d: f32,
    pub it: Vec<Item>,
}

fn shift(it: &Item, dx: f32) -> Item {
    match &it.kind {
        ItemKind::Tx { t, x, y, s, ital } => Item {
            kind: ItemKind::Tx {
                t: t.clone(),
                x: x + dx,
                y: *y,
                s: *s,
                ital: *ital,
            },
        },
        ItemKind::Rl { x1, y1, x2, y2, th } => Item {
            kind: ItemKind::Rl {
                x1: x1 + dx,
                y1: *y1,
                x2: x2 + dx,
                y2: *y2,
                th: *th,
            },
        },
    }
}
fn off_y(it: Item, dy: f32) -> Item {
    match it.kind {
        ItemKind::Tx { t, x, y, s, ital } => Item {
            kind: ItemKind::Tx {
                t,
                x,
                y: y + dy,
                s,
                ital,
            },
        },
        ItemKind::Rl { x1, y1, x2, y2, th } => Item {
            kind: ItemKind::Rl {
                x1,
                y1: y1 + dy,
                x2,
                y2: y2 + dy,
                th,
            },
        },
    }
}

/* ================= парсер ================= */

pub fn parse_math(src: &str) -> N {
    let ch: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    seq(&ch, &mut i, &mut out, None);
    if out.len() == 1 {
        out.pop().unwrap()
    } else {
        N::Row(out)
    }
}

fn pack(g: Vec<N>) -> N {
    if g.len() == 1 {
        g.into_iter().next().unwrap()
    } else {
        N::Row(g)
    }
}

fn seq(ch: &[char], i: &mut usize, out: &mut Vec<N>, stop: Option<char>) {
    while *i < ch.len() {
        let c = ch[*i];
        if let Some(st) = stop {
            if c == st {
                *i += 1;
                return;
            }
        }
        match c {
            ' ' | '\t' | '\n' | '\r' => {
                *i += 1;
            }
            '{' => {
                *i += 1;
                let mut g = Vec::new();
                seq(ch, i, &mut g, Some('}'));
                out.push(pack(g));
            }
            '^' => {
                *i += 1;
                let su = grab(ch, i);
                attach(out, Some(su), None);
            }
            '_' => {
                *i += 1;
                let su = grab(ch, i);
                attach(out, None, Some(su));
            }
            '\\' => {
                *i += 1;
                cmd(ch, i, out);
            }
            _ => {
                *i += 1;
                out.push(atom(c));
            }
        }
    }
}

fn grab(ch: &[char], i: &mut usize) -> N {
    while *i < ch.len() && ch[*i].is_whitespace() {
        *i += 1;
    }
    if *i >= ch.len() {
        return N::Row(vec![]);
    }
    match ch[*i] {
        '{' => {
            *i += 1;
            let mut g = Vec::new();
            seq(ch, i, &mut g, Some('}'));
            pack(g)
        }
        '\\' => {
            *i += 1;
            let mut g = Vec::new();
            cmd(ch, i, &mut g);
            pack(g)
        }
        c => {
            *i += 1;
            atom(c)
        }
    }
}

fn attach(out: &mut Vec<N>, sup: Option<N>, sub: Option<N>) {
    let base = out.pop().unwrap_or(N::T(String::new(), false, Cls::Ord));
    let sup = sup.map(Box::new);
    let sub = sub.map(Box::new);
    match base {
        N::Scr {
            base: b,
            sup: s1,
            sub: s2,
        } => out.push(N::Scr {
            base: b,
            sup: sup.or(s1),
            sub: sub.or(s2),
        }),
        other => out.push(N::Scr {
            base: Box::new(other),
            sup,
            sub,
        }),
    }
}

const FN_NAMES: &[&str] = &[
    "sin", "cos", "tan", "cot", "sec", "csc", "log", "ln", "lim", "min", "max", "arg", "det",
    "gcd", "deg", "exp",
];

fn cmd(ch: &[char], i: &mut usize, out: &mut Vec<N>) {
    if *i >= ch.len() {
        return;
    }
    let c0 = ch[*i];
    if !c0.is_ascii_alphabetic() {
        *i += 1;
        out.push(match c0 {
            ',' => N::T(",".into(), false, Cls::Punct),
            ';' => N::T(";".into(), false, Cls::Punct),
            ' ' => N::Sp(0.25),
            _ => N::T(c0.to_string(), false, Cls::Ord),
        });
        return;
    }
    let st = *i;
    while *i < ch.len() && ch[*i].is_ascii_alphabetic() {
        *i += 1;
    }
    let name: String = ch[st..*i].iter().collect();
    match name.as_str() {
        "frac" | "dfrac" | "tfrac" => {
            let a = grab(ch, i);
            let b = grab(ch, i);
            out.push(N::Frac(Box::new(a), Box::new(b)));
        }
        "sqrt" => {
            if *i < ch.len() && ch[*i] == '[' {
                while *i < ch.len() && ch[*i] != ']' {
                    *i += 1;
                }
                *i += 1;
            }
            let a = grab(ch, i);
            out.push(N::Sqrt(Box::new(a)));
        }
        "boxed" => {
            let a = grab(ch, i);
            out.push(N::Boxed(Box::new(a)));
        }
        "text" | "mbox" | "mathrm" | "operatorname" => {
            while *i < ch.len() && ch[*i].is_whitespace() {
                *i += 1;
            }
            if *i < ch.len() && ch[*i] == '{' {
                *i += 1;
                let mut s = String::new();
                while *i < ch.len() && ch[*i] != '}' {
                    s.push(ch[*i]);
                    *i += 1;
                }
                *i += 1;
                out.push(N::T(s, false, Cls::Ord));
            }
        }
        "left" | "right" => {
            while *i < ch.len() && ch[*i].is_whitespace() {
                *i += 1;
            }
            if *i < ch.len() {
                let c = ch[*i];
                *i += 1;
                if c != '.' {
                    out.push(atom(c));
                }
            }
        }
        "quad" => out.push(N::Sp(0.5)),
        "qquad" => out.push(N::Sp(1.0)),
        "overline" | "bar" | "vec" | "underbrace" | "overbrace" => {
            let a = grab(ch, i);
            out.push(a);
        }
        "begin" | "end" => {
            let _ = grab(ch, i);
        }
        other => {
            if let Some((t, cls)) = sym_cls(other) {
                out.push(N::T(t.to_string(), greek_lower(other), cls));
            } else if FN_NAMES.contains(&other) {
                out.push(N::T(other.to_string(), false, Cls::Fn));
            } else {
                out.push(N::T(other.to_string(), false, Cls::Ord));
            }
        }
    }
}

fn atom(c: char) -> N {
    if c.is_ascii_alphabetic() {
        return N::T(c.to_string(), true, Cls::Ord);
    }
    if c.is_ascii_digit() {
        return N::T(c.to_string(), false, Cls::Ord);
    }
    let (t, cls) = match c {
        '+' => ("+", Cls::Bin),
        '-' => ("−", Cls::Bin),
        '=' => ("=", Cls::Rel),
        '<' => ("<", Cls::Rel),
        '>' => (">", Cls::Rel),
        ':' => (":", Cls::Rel),
        ',' => (",", Cls::Punct),
        ';' => (";", Cls::Punct),
        '(' => ("(", Cls::Open),
        ')' => (")", Cls::Close),
        '[' => ("[", Cls::Open),
        ']' => ("]", Cls::Close),
        _ => return N::T(c.to_string(), greek_char(c), cls_of_char(c)),
    };
    N::T(t.to_string(), false, cls)
}

fn greek_char(c: char) -> bool {
    ('α'..='ω').contains(&c)
}

fn cls_of_char(c: char) -> Cls {
    match c {
        '≤' | '≥' | '≠' | '≈' | '≡' | '∈' | '∉' | '⊂' | '⊃' | '⊆' | '⊇' | '⇒' | '→' | '↔' | '⇔'
        | '⊥' | '∥' | '∼' | '≅' | '∝' => Cls::Rel,
        '±' | '·' | '×' | '÷' | '∪' | '∩' => Cls::Bin,
        ',' | ';' => Cls::Punct,
        '(' | '[' => Cls::Open,
        ')' | ']' => Cls::Close,
        _ => Cls::Ord,
    }
}

fn greek_lower(name: &str) -> bool {
    matches!(
        name,
        "alpha"
            | "beta"
            | "gamma"
            | "delta"
            | "epsilon"
            | "varepsilon"
            | "zeta"
            | "eta"
            | "theta"
            | "vartheta"
            | "iota"
            | "kappa"
            | "lambda"
            | "mu"
            | "nu"
            | "xi"
            | "pi"
            | "rho"
            | "sigma"
            | "tau"
            | "upsilon"
            | "phi"
            | "varphi"
            | "chi"
            | "psi"
            | "omega"
    )
}

fn sym_cls(name: &str) -> Option<(&'static str, Cls)> {
    let t = match name {
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" => "ε",
        "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "vartheta" => "ϑ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "rho" => "ρ",
        "sigma" => "σ",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" => "φ",
        "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        "angle" => "∠",
        "measuredangle" => "∡",
        "triangle" => "△",
        "perp" => "⊥",
        "parallel" => "∥",
        "square" => "□",
        "bigcirc" => "○",
        "circ" => "∘",
        "degree" => "°",
        "prime" => "′",
        "infty" => "∞",
        "emptyset" => "∅",
        "varnothing" => "∅",
        "partial" => "∂",
        "nabla" => "∇",
        "ell" => "ℓ",
        "hbar" => "ℏ",
        "Re" => "ℜ",
        "Im" => "ℑ",
        "dots" => "…",
        "ldots" => "…",
        "cdots" => "⋯",
        "vdots" => "⋮",
        "sum" => "∑",
        "prod" => "∏",
        "int" => "∫",
        "oint" => "∮",
        "bigcup" => "⋃",
        "bigcap" => "⋂",
        "le" => "≤",
        "leq" => "≤",
        "ge" => "≥",
        "geq" => "≥",
        "ne" => "≠",
        "neq" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "simeq" => "≃",
        "cong" => "≅",
        "propto" => "∝",
        "ll" => "≪",
        "gg" => "≫",
        "in" => "∈",
        "notin" => "∉",
        "ni" => "∋",
        "subset" => "⊂",
        "supset" => "⊃",
        "subseteq" => "⊆",
        "supseteq" => "⊇",
        "to" => "→",
        "rightarrow" => "→",
        "gets" => "←",
        "leftarrow" => "←",
        "leftrightarrow" => "↔",
        "Rightarrow" => "⇒",
        "Longrightarrow" => "⇒",
        "implies" => "⇒",
        "Leftarrow" => "⇐",
        "Longleftarrow" => "⇐",
        "Leftrightarrow" => "⇔",
        "Longleftrightarrow" => "⇔",
        "iff" => "⇔",
        "mapsto" => "↦",
        "uparrow" => "↑",
        "downarrow" => "↓",
        "mid" => "∣",
        "cdot" => "·",
        "times" => "×",
        "div" => "÷",
        "pm" => "±",
        "mp" => "∓",
        "ast" => "∗",
        "star" => "⋆",
        "oplus" => "⊕",
        "ominus" => "⊖",
        "otimes" => "⊗",
        "oslash" => "⊘",
        "odot" => "⊙",
        "bullet" => "•",
        "setminus" => "∖",
        "wedge" => "∧",
        "vee" => "∨",
        "cup" => "∪",
        "cap" => "∩",
        "langle" => "⟨",
        "rangle" => "⟩",
        _ => return None,
    };
    let cls = match name {
        "le" | "leq" | "ge" | "geq" | "ne" | "neq" | "approx" | "equiv" | "sim" | "simeq"
        | "cong" | "propto" | "ll" | "gg" | "in" | "notin" | "ni" | "subset" | "supset"
        | "subseteq" | "supseteq" | "to" | "rightarrow" | "gets" | "leftarrow"
        | "leftrightarrow" | "Rightarrow" | "Longrightarrow" | "implies" | "Leftarrow"
        | "Longleftarrow" | "Leftrightarrow" | "Longleftrightarrow" | "iff" | "mapsto"
        | "uparrow" | "downarrow" | "mid" | "perp" | "parallel" => Cls::Rel,
        "cdot" | "times" | "div" | "pm" | "mp" | "ast" | "star" | "oplus" | "ominus" | "otimes"
        | "oslash" | "odot" | "bullet" | "setminus" | "wedge" | "vee" | "cup" | "cap" => Cls::Bin,
        "langle" => Cls::Open,
        "rangle" => Cls::Close,
        _ => Cls::Ord,
    };
    Some((t, cls))
}

/* ================= метрики и раскладка ================= */

fn measure(ctx: &Context, t: &str, s: f32, ital: bool) -> f32 {
    if t.is_empty() {
        return 0.0;
    }
    let mut job = egui::text::LayoutJob::default();
    job.append(
        t,
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::proportional(s),
            italics: ital,
            color: Color32::WHITE,
            ..Default::default()
        },
    );
    ctx.fonts(|f| f.layout_job(job).size().x)
}

fn has_desc(t: &str) -> bool {
    t.chars().any(|c| "gpqyj(),/∫ξ".contains(c))
}

fn first_cls(n: &N) -> Cls {
    match n {
        N::T(_, _, c) => *c,
        N::Row(v) => v.first().map(first_cls).unwrap_or(Cls::Ord),
        N::Scr { base, .. } => first_cls(base),
        N::Boxed(inner) => first_cls(inner),
        _ => Cls::Ord,
    }
}
fn last_cls(n: &N) -> Cls {
    match n {
        N::T(_, _, c) => *c,
        N::Row(v) => v.last().map(last_cls).unwrap_or(Cls::Ord),
        N::Scr { base, .. } => last_cls(base),
        N::Boxed(inner) => last_cls(inner),
        _ => Cls::Ord,
    }
}

fn sp(l: Cls, r: Cls) -> f32 {
    use Cls::*;
    match (l, r) {
        (_, Punct) => 0.0,
        (Punct, _) => 0.17,
        (Open, _) | (_, Close) => 0.0,
        (Bin, _) | (_, Bin) => 0.22,
        (Rel, _) | (_, Rel) => 0.28,
        (Fn, _) => 0.17,
        _ => 0.0,
    }
}

fn layout(ctx: &Context, n: &N, s: f32) -> B {
    match n {
        N::Sp(e) => B {
            w: e * s,
            a: 0.0,
            d: 0.0,
            it: vec![],
        },
        N::T(t, ital, _) => {
            let w = measure(ctx, t, s, *ital);
            let d = if has_desc(t) { DESC * s } else { 0.0 };
            B {
                w,
                a: ASC * s,
                d,
                it: vec![Item {
                    kind: ItemKind::Tx {
                        t: t.clone(),
                        x: 0.0,
                        y: 0.0,
                        s,
                        ital: *ital,
                    },
                }],
            }
        }
        N::Row(v) => {
            let mut it = Vec::new();
            let (mut x, mut a, mut d) = (0.0f32, 0.0f32, 0.0f32);
            let mut prev: Option<Cls> = None;
            for c in v {
                if let Some(pc) = prev {
                    let g = sp(pc, first_cls(c));
                    if g > 0.0 {
                        x += g * s;
                    }
                }
                let b = layout(ctx, c, s);
                for itm in &b.it {
                    it.push(shift(itm, x));
                }
                x += b.w;
                a = a.max(b.a);
                d = d.max(b.d);
                prev = Some(last_cls(c));
            }
            B { w: x, a, d, it }
        }
        N::Frac(num, den) => {
            let ss = s * 0.92;
            let nb = layout(ctx, num, ss);
            let db = layout(ctx, den, ss);
            let pad = 0.10 * s;
            let w = nb.w.max(db.w) + 2.0 * pad;
            let bar = -0.27 * s;
            let gap = 0.14 * s;
            let ny = bar - gap - nb.d;
            let dy = bar + gap + db.a;
            let mut it = Vec::new();
            for itm in &nb.it {
                it.push(off_y(shift(itm, (w - nb.w) / 2.0), ny));
            }
            for itm in &db.it {
                it.push(off_y(shift(itm, (w - db.w) / 2.0), dy));
            }
            it.push(Item {
                kind: ItemKind::Rl {
                    x1: 0.0,
                    y1: bar,
                    x2: w,
                    y2: bar,
                    th: (0.055 * s).max(1.0),
                },
            });
            B {
                w,
                a: -ny + nb.a,
                d: dy + db.d,
                it,
            }
        }
        N::Sqrt(inner) => {
            let ib = layout(ctx, inner, s);
            let h = ib.a + 0.20 * s;
            let rw = 0.90 * s;
            let gap = 0.14 * s;
            let w = rw + gap + ib.w + 0.10 * s;
            let mut it = Vec::new();
            for itm in &ib.it {
                it.push(shift(itm, rw + gap));
            }
            let th = (0.05 * s).max(0.9);
            it.push(Item {
                kind: ItemKind::Rl {
                    x1: -0.05 * rw,
                    y1: -0.40 * h,
                    x2: 0.25 * rw,
                    y2: -0.30 * h,
                    th,
                },
            });
            it.push(Item {
                kind: ItemKind::Rl {
                    x1: 0.25 * rw,
                    y1: -0.30 * h,
                    x2: 0.55 * rw,
                    y2: -h,
                    th,
                },
            });
            it.push(Item {
                kind: ItemKind::Rl {
                    x1: 0.55 * rw,
                    y1: -h,
                    x2: w,
                    y2: -h,
                    th,
                },
            });
            B {
                w,
                a: h,
                d: ib.d,
                it,
            }
        }
        N::Boxed(inner) => {
            let ib = layout(ctx, inner, s);
            let pad = 0.18 * s;
            let w = ib.w + 2.0 * pad;
            let top = -(ib.a + pad);
            let bot = ib.d + pad;
            let th = (0.045 * s).max(0.9);
            let mut it = Vec::new();
            for itm in &ib.it {
                it.push(shift(itm, pad));
            }
            it.push(Item {
                kind: ItemKind::Rl {
                    x1: 0.0,
                    y1: top,
                    x2: 0.0,
                    y2: bot,
                    th,
                },
            });
            it.push(Item {
                kind: ItemKind::Rl {
                    x1: w,
                    y1: top,
                    x2: w,
                    y2: bot,
                    th,
                },
            });
            it.push(Item {
                kind: ItemKind::Rl {
                    x1: 0.0,
                    y1: top,
                    x2: w,
                    y2: top,
                    th,
                },
            });
            it.push(Item {
                kind: ItemKind::Rl {
                    x1: 0.0,
                    y1: bot,
                    x2: w,
                    y2: bot,
                    th,
                },
            });
            B {
                w,
                a: ib.a + pad,
                d: ib.d + pad,
                it,
            }
        }
        N::Scr { base, sup, sub } => {
            let bb = layout(ctx, base, s);
            let mut it = Vec::new();
            for itm in &bb.it {
                it.push(shift(itm, 0.0));
            }
            let (mut w, mut a, mut d) = (bb.w, bb.a, bb.d);
            let sx = bb.w + 0.06 * s;
            if let Some(su) = sup {
                let sb = layout(ctx, su, s * 0.7);
                let y = -0.40 * s;
                for itm in &sb.it {
                    it.push(off_y(shift(itm, sx), y));
                }
                w = w.max(sx + sb.w);
                a = a.max(-y + sb.a);
            }
            if let Some(su) = sub {
                let sb = layout(ctx, su, s * 0.7);
                let y = 0.28 * s;
                for itm in &sb.it {
                    it.push(off_y(shift(itm, sx), y));
                }
                w = w.max(sx + sb.w);
                d = d.max(y + sb.d);
            }
            B { w, a, d, it }
        }
    }
}

pub fn layout_math(ctx: &Context, src: &str, s: f32) -> B {
    layout(ctx, &parse_math(src), s)
}

pub fn paint_box(p: &egui::Painter, ctx: &Context, base: Pos2, b: &B, color: Color32) {
    for itm in &b.it {
        match &itm.kind {
            ItemKind::Tx { t, x, y, s, ital } => {
                let mut job = egui::text::LayoutJob::default();
                job.append(
                    t,
                    0.0,
                    egui::TextFormat {
                        font_id: egui::FontId::proportional(*s),
                        italics: *ital,
                        color,
                        ..Default::default()
                    },
                );
                let g = ctx.fonts(|f| f.layout_job(job));
                p.galley(Pos2::new(base.x + x, base.y + y - ASC * s), g, color);
            }
            ItemKind::Rl { x1, y1, x2, y2, th } => {
                p.line_segment(
                    [
                        Pos2::new(base.x + x1, base.y + y1),
                        Pos2::new(base.x + x2, base.y + y2),
                    ],
                    Stroke::new(*th, color),
                );
            }
        }
    }
}
