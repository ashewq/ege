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
            Some(Tok::Ch('-')) => {
                self.i += 1;
                Ok(Expr::Neg(Box::new(self.atom()?)))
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
    let mut p = Parser { t: lex(s)?, i: 0 };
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
    match e {
        Expr::Num(v) => Ok(Val::n(*v)),
        Expr::Var(n) => env
            .get(n)
            .copied()
            .ok_or_else(|| format!("нет переменной '{n}'")),
        Expr::Neg(a) => {
            let v = eval(a, env)?;
            Ok(Val {
                f: -v.f,
                ex: v.ex.map(|x| x.neg()),
            })
        }
        Expr::Bin(op, a, b) => bin(*op, eval(a, env)?, eval(b, env)?),
        Expr::Call(name, args) => {
            let vs: Vec<Val> = args
                .iter()
                .map(|a| eval(a, env))
                .collect::<Result<_, _>>()?;
            let fs: Vec<f64> = vs.iter().map(|v| v.f).collect();
            let d = std::f64::consts::PI / 180.0;
            let (f, ex): (f64, Option<Ex>) = match (name.as_str(), vs.len()) {
                ("sqrt", 1) => (fs[0].sqrt(), vs[0].ex.and_then(|x| x.sqrt())),
                ("abs", 1) => (
                    fs[0].abs(),
                    vs[0].ex.map(|x| if x.val() < 0.0 { x.neg() } else { x }),
                ),
                ("sign", 1) => (fs[0].signum(), None),
                ("floor", 1) => (fs[0].floor(), None),
                ("ceil", 1) => (fs[0].ceil(), None),
                ("round", 1) => (fs[0].round(), None),
                ("sin", 1) => (fs[0].sin(), None),
                ("cos", 1) => (fs[0].cos(), None),
                ("tan", 1) => (fs[0].tan(), None),
                ("sind", 1) => ((fs[0] * d).sin(), None),
                ("cosd", 1) => ((fs[0] * d).cos(), None),
                ("tand", 1) => ((fs[0] * d).tan(), None),
                ("acos", 1) => (fs[0].clamp(-1.0, 1.0).acos(), None),
                ("asin", 1) => (fs[0].clamp(-1.0, 1.0).asin(), None),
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
            Ok(Val { f, ex })
        }
    }
}
