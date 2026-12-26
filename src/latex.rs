//! LaTeX → Unicode + разбор proof на блоки + rich_job + to_tex для экспорта.
use egui::text::{FontFamily, LayoutJob, TextFormat};
use egui::Color32;

/* ================= LaTeX → Unicode ================= */

pub fn to_unicode(src: &str) -> String {
    let ch: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = String::new();
    parse_into(&ch, &mut i, &mut out, None);
    out
}

fn parse_into(ch: &[char], i: &mut usize, out: &mut String, stop: Option<char>) {
    while *i < ch.len() {
        let c = ch[*i];
        if let Some(s) = stop {
            if c == s {
                *i += 1;
                return;
            }
        }
        match c {
            '$' => {
                *i += 1;
            }
            '~' => {
                out.push(' ');
                *i += 1;
            }
            '^' => {
                *i += 1;
                let g = read_group(ch, i);
                out.push_str(&lift(&g, sup_map, '^'));
            }
            '_' => {
                *i += 1;
                let g = read_group(ch, i);
                out.push_str(&lift(&g, sub_map, '_'));
            }
            '{' => {
                *i += 1;
                parse_into(ch, i, out, Some('}'));
            }
            '\\' => {
                *i += 1;
                handle_cmd(ch, i, out);
            }
            _ => {
                out.push(c);
                *i += 1;
            }
        }
    }
}

fn skip_ws(ch: &[char], i: &mut usize) {
    while *i < ch.len() && ch[*i].is_whitespace() {
        *i += 1;
    }
}

fn read_group(ch: &[char], i: &mut usize) -> String {
    skip_ws(ch, i);
    if *i >= ch.len() {
        return String::new();
    }
    if ch[*i] == '{' {
        *i += 1;
        let mut s = String::new();
        parse_into(ch, i, &mut s, Some('}'));
        s
    } else if ch[*i] == '\\' {
        *i += 1;
        let mut s = String::new();
        handle_cmd(ch, i, &mut s);
        s
    } else {
        let c = ch[*i];
        *i += 1;
        c.to_string()
    }
}

fn handle_cmd(ch: &[char], i: &mut usize, out: &mut String) {
    if *i >= ch.len() {
        return;
    }
    let c0 = ch[*i];
    if !c0.is_ascii_alphabetic() {
        *i += 1;
        match c0 {
            ',' | ';' | ':' => out.push('\u{2009}'),
            ' ' => out.push(' '),
            '\\' => out.push('\n'),
            _ => out.push(c0),
        }
        return;
    }
    let st = *i;
    while *i < ch.len() && ch[*i].is_ascii_alphabetic() {
        *i += 1;
    }
    let cmd: String = ch[st..*i].iter().collect();
    match cmd.as_str() {
        "sqrt" => {
            if *i < ch.len() && ch[*i] == '[' {
                *i += 1;
                let mut idx = String::new();
                parse_into(ch, i, &mut idx, Some(']'));
                let body = read_group(ch, i);
                let rad = match idx.trim() {
                    "3" => "∛",
                    "4" => "∜",
                    _ => "√",
                };
                out.push_str(rad);
                wrap(out, &body);
            } else {
                let body = read_group(ch, i);
                out.push('√');
                wrap(out, &body);
            }
        }
        "frac" | "dfrac" | "tfrac" => {
            let a = read_group(ch, i);
            let b = read_group(ch, i);
            push_group(out, &a);
            out.push('/');
            push_group(out, &b);
        }
        "text" | "mbox" | "mathrm" | "mathbf" | "textbf" | "operatorname" => {
            skip_ws(ch, i);
            if *i < ch.len() && ch[*i] == '{' {
                *i += 1;
                parse_into(ch, i, out, Some('}'));
            }
        }
        "underbrace" | "overbrace" => {
            let g = read_group(ch, i);
            out.push_str(&g);
        }
        "overline" | "bar" => {
            let g = read_group(ch, i);
            for c in g.chars() {
                out.push(c);
                out.push('\u{0305}');
            }
        }
        "vec" => {
            let g = read_group(ch, i);
            out.push_str(&g);
            out.push('\u{20D7}');
        }
        "boxed" => {
            let g = read_group(ch, i);
            out.push_str(&g);
        }
        "left" | "right" | "displaystyle" | "limits" | "nolimits" => {}
        "begin" | "end" => {
            let _ = read_group(ch, i);
        }
        "quad" => out.push_str("  "),
        "qquad" => out.push_str("    "),
        _ => {
            if let Some(s) = sym(&cmd) {
                out.push_str(s);
            } else {
                out.push_str(&cmd);
            }
        }
    }
}

fn wrap(out: &mut String, s: &str) {
    if needs_parens(s) {
        out.push('(');
        out.push_str(s);
        out.push(')');
    } else {
        out.push_str(s);
    }
}
fn push_group(out: &mut String, s: &str) {
    if needs_parens(s) {
        out.push('(');
        out.push_str(s);
        out.push(')');
    } else {
        out.push_str(s);
    }
}
fn needs_parens(s: &str) -> bool {
    s.chars().count() > 1
        && s.chars()
            .any(|c| matches!(c, '+' | '-' | '=' | '/' | '<' | '>'))
}

fn sup_map(c: char) -> Option<char> {
    Some(match c {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'n' => 'ⁿ',
        'i' => 'ⁱ',
        _ => return None,
    })
}
fn sub_map(c: char) -> Option<char> {
    Some(match c {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '-' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        _ => return None,
    })
}
fn lift(s: &str, f: fn(char) -> Option<char>, prefix: char) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match f(c) {
            Some(u) => out.push(u),
            None => {
                return if s.chars().count() == 1 {
                    format!("{prefix}{s}")
                } else {
                    format!("{prefix}({s})")
                };
            }
        }
    }
    if out.is_empty() {
        format!("{prefix}")
    } else {
        out
    }
}

fn sym(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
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
        "le" => "≤",
        "leq" => "≤",
        "ge" => "≥",
        "geq" => "≥",
        "ne" => "≠",
        "neq" => "≠",
        "approx" => "≈",
        "cong" => "≅",
        "equiv" => "≡",
        "sim" => "∼",
        "simeq" => "≃",
        "propto" => "∝",
        "ll" => "≪",
        "gg" => "≫",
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
        "in" => "∈",
        "notin" => "∉",
        "ni" => "∋",
        "subset" => "⊂",
        "supset" => "⊃",
        "subseteq" => "⊆",
        "supseteq" => "⊇",
        "cup" => "∪",
        "cap" => "∩",
        "emptyset" => "∅",
        "varnothing" => "∅",
        "infty" => "∞",
        "forall" => "∀",
        "exists" => "∃",
        "neg" => "¬",
        "lnot" => "¬",
        "sum" => "∑",
        "prod" => "∏",
        "int" => "∫",
        "oint" => "∮",
        "bigcup" => "⋃",
        "bigcap" => "⋂",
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
        "langle" => "⟨",
        "rangle" => "⟩",
        "mid" => "∣",
        _ => return None,
    })
}

/* ================= блоки proof ================= */

pub enum Block {
    Heading(String),
    Para(String),
    Math(String),
    Table(Vec<Vec<String>>),
    Gap,
}

pub fn blocks(src: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut table: Vec<Vec<String>> = Vec::new();
    for line in src.lines() {
        let t = line.trim();
        if !t.starts_with('|') && !table.is_empty() {
            out.push(Block::Table(std::mem::take(&mut table)));
        }
        if t.is_empty() {
            out.push(Block::Gap);
            continue;
        }
        if t.starts_with('|') {
            let cells: Vec<String> = t
                .trim_matches('|')
                .split('|')
                .map(|s| s.trim().to_string())
                .collect();
            let is_sep = cells
                .iter()
                .all(|c| c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' '));
            if !is_sep && !cells.is_empty() {
                table.push(cells);
            }
            continue;
        }
        if let Some(inner) = t.strip_prefix("$$").and_then(|s| s.strip_suffix("$$")) {
            out.push(Block::Math(inner.trim().to_string()));
            continue;
        }
        if t.len() >= 4 && t.starts_with("**") && t.ends_with("**") {
            let inner = &t[2..t.len() - 2];
            if !inner.contains("**") {
                out.push(Block::Heading(inner.to_string()));
                continue;
            }
        }
        out.push(Block::Para(t.to_string()));
    }
    if !table.is_empty() {
        out.push(Block::Table(table));
    }
    out
}

pub fn rich_job(
    s: &str,
    size: f32,
    color: Color32,
    math_color: Color32,
    bold_fam: &FontFamily,
) -> LayoutJob {
    let mk = |bold: bool, ital: bool, col: Color32| TextFormat {
        font_id: egui::FontId::new(
            size,
            if bold {
                bold_fam.clone()
            } else {
                FontFamily::Proportional
            },
        ),
        color: col,
        italics: ital,
        ..Default::default()
    };
    let mut job = LayoutJob::default();
    let mut rest = s;
    let (mut bold, mut ital) = (false, false);
    while !rest.is_empty() {
        if rest.starts_with("**") {
            bold = !bold;
            rest = &rest[2..];
            continue;
        }
        if rest.starts_with('*') {
            ital = !ital;
            rest = &rest[1..];
            continue;
        }
        if rest.starts_with('$') {
            if let Some(end) = rest[1..].find('$') {
                let m = &rest[1..1 + end];
                job.append(&to_unicode(m), 0.0, mk(bold, ital, math_color));
                rest = &rest[2 + end..];
                continue;
            }
        }
        let cut = rest
            .char_indices()
            .find(|(_, c)| *c == '*' || *c == '$')
            .map(|(i, _)| i)
            .unwrap_or(rest.len());
        let cut = if cut == 0 {
            rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1)
        } else {
            cut
        };
        job.append(&to_unicode(&rest[..cut]), 0.0, mk(bold, ital, color));
        rest = &rest[cut..];
    }
    job
}

/* ================= LaTeX → LaTeX-safe (для экспорта в .tex) ================= */

const TEXT_CMDS: &[&str] = &[
    "text",
    "mbox",
    "mathrm",
    "mathbf",
    "textbf",
    "textit",
    "operatorname",
];
const FRAC_SQRT: &[&str] = &["frac", "dfrac", "tfrac", "sqrt"];
const MATH_SINGLE: &[&str] = &[
    "perp",
    "parallel",
    "angle",
    "triangle",
    "alpha",
    "beta",
    "gamma",
    "delta",
    "epsilon",
    "varepsilon",
    "zeta",
    "eta",
    "theta",
    "vartheta",
    "iota",
    "kappa",
    "lambda",
    "mu",
    "nu",
    "xi",
    "pi",
    "rho",
    "sigma",
    "tau",
    "upsilon",
    "phi",
    "varphi",
    "chi",
    "psi",
    "omega",
    "Gamma",
    "Delta",
    "Theta",
    "Lambda",
    "Xi",
    "Pi",
    "Sigma",
    "Upsilon",
    "Phi",
    "Psi",
    "Omega",
    "cdot",
    "times",
    "div",
    "pm",
    "mp",
    "le",
    "leq",
    "ge",
    "geq",
    "ne",
    "neq",
    "approx",
    "equiv",
    "sim",
    "simeq",
    "cong",
    "in",
    "notin",
    "ni",
    "subset",
    "supset",
    "subseteq",
    "supseteq",
    "cup",
    "cap",
    "to",
    "rightarrow",
    "gets",
    "leftarrow",
    "leftrightarrow",
    "Rightarrow",
    "Leftarrow",
    "Leftrightarrow",
    "mapsto",
    "uparrow",
    "downarrow",
    "infty",
    "partial",
    "nabla",
    "ell",
    "hbar",
    "Re",
    "Im",
    "dots",
    "ldots",
    "cdots",
    "vdots",
    "sum",
    "prod",
    "int",
    "oint",
    "bigcup",
    "bigcap",
    "forall",
    "exists",
    "neg",
    "lnot",
    "wedge",
    "vee",
    "setminus",
    "ast",
    "star",
    "oplus",
    "ominus",
    "otimes",
    "oslash",
    "odot",
    "bullet",
    "propto",
    "ll",
    "gg",
    "prime",
    "circ",
    "square",
    "bigcirc",
    "measuredangle",
    "mid",
    "langle",
    "rangle",
];

pub fn to_tex(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while !rest.is_empty() {
        if let Some(end) = rest.find("$$") {
            if let Some(end2) = rest[end + 2..].find("$$") {
                let end = end + 2 + end2 + 2;
                out.push_str(&rest[..end]);
                rest = &rest[end..];
                continue;
            }
        }
        if rest.starts_with('$') {
            if let Some(end) = rest[1..].find('$') {
                let end = end + 2;
                out.push_str(&rest[..end]);
                rest = &rest[end..];
                continue;
            }
        }
        let cut = rest.find('$').unwrap_or(rest.len());
        out.push_str(&tex_free(&rest[..cut]));
        rest = &rest[cut..];
    }
    out
}

fn tex_free(s: &str) -> String {
    let mut out = String::new();
    let ch: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < ch.len() {
        let c = ch[i];
        if c == '\\' {
            let st = i + 1;
            let mut e = st;
            while e < ch.len() && ch[e].is_ascii_alphabetic() {
                e += 1;
            }
            let cmd: String = ch[st..e].iter().collect();
            i = e;
            if cmd.is_empty() {
                out.push('\\');
                continue;
            }
            if TEXT_CMDS.contains(&cmd.as_str()) {
                out.push('\\');
                out.push_str(&cmd);
                if i < ch.len() && ch[i] == '{' {
                    let (grp, ni) = read_brace(&ch, i);
                    out.push_str(&grp);
                    i = ni;
                }
            } else if FRAC_SQRT.contains(&cmd.as_str()) {
                let mut inner = format!("\\{}", cmd);
                while i < ch.len() && ch[i] == '{' {
                    let (grp, ni) = read_brace(&ch, i);
                    inner.push_str(&grp);
                    i = ni;
                }
                out.push('$');
                out.push_str(&inner);
                out.push('$');
            } else if MATH_SINGLE.contains(&cmd.as_str()) {
                out.push_str("$\\");
                out.push_str(&cmd);
                out.push('$');
            } else if cmd == "boxed" {
                out.push_str("\\boxed");
                if i < ch.len() && ch[i] == '{' {
                    let (g, ni) = read_brace(&ch, i);
                    out.push_str(&g);
                    i = ni;
                }
            } else {
                out.push('\\');
                out.push_str(&cmd);
            }
            continue;
        }
        if let Some(cmd) = umap(c) {
            out.push_str("$\\");
            out.push_str(cmd);
            out.push('$');
            i += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn read_brace(ch: &[char], mut i: usize) -> (String, usize) {
    let mut depth = 0;
    let mut s = String::new();
    while i < ch.len() {
        let c = ch[i];
        s.push(c);
        if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth == 0 {
                i += 1;
                break;
            }
        }
        i += 1;
    }
    (s, i)
}

fn umap(c: char) -> Option<&'static str> {
    Some(match c {
        '⊥' => "perp",
        '∥' => "parallel",
        '∠' => "angle",
        '△' => "triangle",
        'α' => "alpha",
        'β' => "beta",
        'γ' => "gamma",
        'δ' => "delta",
        'θ' => "theta",
        'λ' => "lambda",
        'μ' => "mu",
        'ν' => "nu",
        'π' => "pi",
        'ρ' => "rho",
        'σ' => "sigma",
        'φ' => "phi",
        'ω' => "omega",
        'Γ' => "Gamma",
        'Δ' => "Delta",
        'Θ' => "Theta",
        'Λ' => "Lambda",
        'Π' => "Pi",
        'Σ' => "Sigma",
        'Φ' => "Phi",
        'Ψ' => "Psi",
        'Ω' => "Omega",
        '·' => "cdot",
        '×' => "times",
        '÷' => "div",
        '±' => "pm",
        '−' => "-",
        '≤' => "leq",
        '≥' => "geq",
        '≠' => "neq",
        '≈' => "approx",
        '≡' => "equiv",
        '∼' => "sim",
        '≅' => "cong",
        '∈' => "in",
        '∉' => "notin",
        '⊂' => "subset",
        '⊃' => "supset",
        '⊆' => "subseteq",
        '⊇' => "supseteq",
        '∪' => "cup",
        '∩' => "cap",
        '→' => "to",
        '⇒' => "Rightarrow",
        '←' => "gets",
        '↔' => "leftrightarrow",
        '⇔' => "Leftrightarrow",
        '↦' => "mapsto",
        '∞' => "infty",
        '∂' => "partial",
        '∇' => "nabla",
        'ℓ' => "ell",
        '∑' => "sum",
        '∏' => "prod",
        '∫' => "int",
        '∀' => "forall",
        '∃' => "exists",
        '¬' => "neg",
        '∧' => "wedge",
        '∨' => "vee",
        '∖' => "setminus",
        '∗' => "ast",
        '⊕' => "oplus",
        '⊗' => "otimes",
        '•' => "bullet",
        '∝' => "propto",
        '≪' => "ll",
        '≫' => "gg",
        '′' => "prime",
        '∘' => "circ",
        '□' => "square",
        '○' => "bigcirc",
        '⋯' => "cdots",
        '…' => "dots",
        _ => return None,
    })
}
