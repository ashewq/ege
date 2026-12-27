//! Pratt-парсер + вычисление в паре (f64, Option<Ex>).

use crate::exact::Ex;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub enum Expr {
    Num(f64),
    Var(String),
    Neg(Box<Expr>),
    Bin(char, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Id(String),
    Ch(char),
}

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let st = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == '.') {
                i += 1;
            }
            let s: String = b[st..i].iter().collect();
            out.push(Tok::Num(
                s.parse().map_err(|_| format!("некорректное число '{s}'"))?,
            ));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let st = i;
            while i < b.len() && (b[i].is_alphanumeric() || b[i] == '_' || b[i] == '.') {
                i += 1;
            }
            out.push(Tok::Id(b[st..i].iter().collect()));
            continue;
        }
        if "+-*/^(),".contains(c) {
            out.push(Tok::Ch(c));
            i += 1;
            continue;
        }
        return Err(format!("недопустимый символ '{c}'"));
    }
    Ok(out)
}

struct Parser {
    t: Vec<Tok>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }

    fn expr(&mut self, min: u8) -> Result<Expr, String> {
        let mut lhs = self.atom()?;
        loop {
            let (op, prec, right) = match self.peek() {
                Some(Tok::Ch(c)) => match c {
                    '+' => ('+', 1, false),
                    '-' => ('-', 1, false),
                    '*' => ('*', 2, false),
                    '/' => ('/', 2, false),
                    '^' => ('^', 4, true),
                    _ => break,
                },
                _ => break,
            };
            if prec < min {
                break;
            }
            self.i += 1;
            let rhs = self.expr(if right { prec } else { prec + 1 })?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn atom(&mut self) -> Result<Expr, String> {
        match self.t.get(self.i).cloned() {
            Some(Tok::Num(v)) => {
                self.i += 1;
                Ok(Expr::Num(v))
            }
            Some(Tok::Id(name)) => {
                self.i += 1;
                if self.peek() == Some(&Tok::Ch('(')) {
                    self.i += 1;
                    let mut args = Vec::new();
                    if self.peek() != Some(&Tok::Ch(')')) {
                        loop {
                            args.push(self.expr(0)?);
                            if self.peek() == Some(&Tok::Ch(',')) {
                                self.i += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    if self.peek() != Some(&Tok::Ch(')')) {
                        return Err(format!("нет ')' после {name}"));
                    }
                    self.i += 1;
                    Ok(Expr::Call(name, args))
                } else {
                    Ok(Expr::Var(name))
                }
            }
            Some(Tok::Ch('+')) => {
                self.i += 1;
                self.expr(3)
            }
            Some(Tok::Ch('-')) => {
                self.i += 1;
                Ok(Expr::Neg(Box::new(self.expr(3)?)))
            }
            Some(Tok::Ch('(')) => {
                self.i += 1;
                let e = self.expr(0)?;
                if self.peek() != Some(&Tok::Ch(')')) {
                    return Err("нет ')'".into());
                }
                self.i += 1;
                Ok(e)
            }
            _ => Err("неожиданный конец выражения".into()),
        }
    }
}

pub fn parse(s: &str) -> Result<Expr, String> {
    let t = lex(s)?;
    if t.len() > 512 {
        return Err("слишком длинное выражение".into());
    }
    let mut p = Parser { t, i: 0 };
    let e = p.expr(0)?;
    if p.i != p.t.len() {
        return Err("лишние символы в выражении".into());
    }
    Ok(e)
}

#[derive(Clone, Copy)]
pub struct Val {
    pub f: f64,
    pub ex: Option<Ex>,
}
impl Val {
    pub fn n(f: f64) -> Val {
        Val {
            f,
            ex: Ex::from_f64(f),
        }
    }
    pub fn bare(f: f64) -> Val {
        Val { f, ex: None }
    }
}
pub type Env = HashMap<String, Val>;

fn bin(op: char, a: Val, b: Val) -> Result<Val, String> {
    let ex = match op {
        '+' => a.ex.zip(b.ex).and_then(|(x, y)| x.add(y)),
        '-' => a.ex.zip(b.ex).and_then(|(x, y)| x.add(y.neg())),
        '*' => a.ex.zip(b.ex).and_then(|(x, y)| x.mul(y)),
        '/' => {
            a.ex.zip(b.ex.and_then(|y| y.inv()))
                .and_then(|(x, y)| x.mul(y))
        }
        '^' => {
            if (b.f - b.f.round()).abs() < 1e-9 && b.f.abs() <= 12.0 {
                a.ex.and_then(|x| x.powi(b.f as i32))
            } else {
                None
            }
        }
        _ => None,
    };
    let f = match op {
        '+' => a.f + b.f,
        '-' => a.f - b.f,
        '*' => a.f * b.f,
        '/' => a.f / b.f,
        '^' => a.f.powf(b.f),
        _ => return Err("неизвестный оператор".into()),
    };
    Ok(Val { f, ex })
}

pub fn eval(e: &Expr, env: &Env) -> Result<Val, String> {
    eval_inner(e, env, None)
}

// Sampling uses floating point only. Pass x directly and use stack space
// for function arguments instead of allocating two Vecs per evaluation.
pub fn sample(e: &Expr, env: &Env, x: f64) -> Result<f64, String> {
    eval_inner(e, env, Some(x)).map(|v| v.f)
}
fn eval_inner(e: &Expr, env: &Env, x: Option<f64>) -> Result<Val, String> {
    match e {
        Expr::Num(v) => Ok(if x.is_some() {
            Val::bare(*v)
        } else {
            Val::n(*v)
        }),
        Expr::Var(n) if n == "x" && x.is_some() => Ok(Val::bare(x.unwrap_or_default())),
        Expr::Var(n) if x.is_some() => env
            .get(n)
            .map(|v| Val::bare(v.f))
            .ok_or_else(|| format!("нет переменной '{n}'")),
        Expr::Var(n) => env
            .get(n)
            .copied()
            .ok_or_else(|| format!("нет переменной '{n}'")),
        Expr::Neg(a) => {
            let v = eval_inner(a, env, x)?;
            Ok(Val {
                f: -v.f,
                ex: v.ex.map(|x| x.neg()),
            })
        }
        Expr::Bin(op, a, b) => bin(*op, eval_inner(a, env, x)?, eval_inner(b, env, x)?),
        Expr::Call(name, args) => {
            if args.len() > 3 {
                return Err(format!("слишком много аргументов у {name}"));
            }
            let mut vs = [Val::bare(0.); 3];
            for (i, arg) in args.iter().enumerate() {
                vs[i] = eval_inner(arg, env, x)?;
            }
            let fs = vs.map(|v| v.f);
            if fs[..args.len()].iter().any(|v| !v.is_finite()) {
                return Ok(Val::bare(f64::NAN));
            }
            let d = std::f64::consts::PI / 180.0;
            let (f, ex): (f64, Option<Ex>) = match (name.as_str(), args.len()) {
                ("sqrt", 1) => (fs[0].sqrt(), vs[0].ex.and_then(|x| x.sqrt())),
                ("abs", 1) => (
                    fs[0].abs(),
                    vs[0].ex.map(|x| if x.val() < 0.0 { x.neg() } else { x }),
                ),
                ("sign", 1) => (if fs[0] == 0. { 0. } else { fs[0].signum() }, None),
                ("floor", 1) => (fs[0].floor(), None),
                ("ceil", 1) => (fs[0].ceil(), None),
                ("round", 1) => (fs[0].round(), None),
                ("sin", 1) => (fs[0].sin(), None),
                ("cos", 1) => (fs[0].cos(), None),
                ("tan", 1) => (fs[0].tan(), None),
                ("sind", 1) => ((fs[0] * d).sin(), None),
                ("cosd", 1) => ((fs[0] * d).cos(), None),
                ("tand", 1) => ((fs[0] * d).tan(), None),
                ("acos", 1) => (
                    if fs[0].abs() <= 1. + 8. * f64::EPSILON {
                        fs[0].clamp(-1., 1.).acos()
                    } else {
                        f64::NAN
                    },
                    None,
                ),
                ("asin", 1) => (
                    if fs[0].abs() <= 1. + 8. * f64::EPSILON {
                        fs[0].clamp(-1., 1.).asin()
                    } else {
                        f64::NAN
                    },
                    None,
                ),
                ("atan", 1) => (fs[0].atan(), None),
                ("atan2", 2) => (fs[0].atan2(fs[1]), None),
                ("hypot", 2) => (fs[0].hypot(fs[1]), None),
                ("clamp", 3) => (fs[0].clamp(fs[1].min(fs[2]), fs[1].max(fs[2])), None),
                ("min", 2) => {
                    if fs[0] <= fs[1] {
                        (fs[0], vs[0].ex)
                    } else {
                        (fs[1], vs[1].ex)
                    }
                }
                ("max", 2) => {
                    if fs[0] >= fs[1] {
                        (fs[0], vs[0].ex)
                    } else {
                        (fs[1], vs[1].ex)
                    }
                }
                ("exp", 1) => (fs[0].exp(), None),
                ("ln", 1) => (fs[0].ln(), None),
                ("log", 2) => (fs[0].log(fs[1]), None),
                _ => return Err(format!("неизвестная функция '{name}'")),
            };
            if x.is_none()
                && matches!(name.as_str(), "floor" | "ceil" | "round" | "sign" | "clamp")
                && f.fract() == 0.
            {
                return Ok(Val::n(f));
            }
            Ok(Val { f, ex })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn precedence_and_domain() {
        for (src, want) in [
            ("-2^2", -4.),
            ("(-2)^2", 4.),
            ("2^-2", 0.25),
            ("2^3^2", 512.),
            ("sign(0)", 0.),
        ] {
            let ast = parse(src).unwrap();
            assert_eq!(eval(&ast, &Env::new()).unwrap().f, want);
            assert_eq!(sample(&ast, &Env::new(), 0.).unwrap(), want);
        }
        assert!(sample(&parse("acos(x)").unwrap(), &Env::new(), 2.)
            .unwrap()
            .is_nan());
    }
}
