//! Точная арифметика класса «рациональные + k·√m/n» (m свободно от квадратов).

#[derive(Clone, Copy, Debug)]
pub enum Ex {
    R(i64, i64),      // n/d
    S(i64, i64, i64), // k·√m / den, m > 1
}

fn gcd(a: i64, b: i64) -> i64 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 {
        1
    } else {
        a
    }
}

impl Ex {
    pub fn r(n: i64, d: i64) -> Ex {
        if d == 0 {
            return Ex::R(0, 1);
        }
        let (mut n, mut d) = (n, d);
        if d < 0 {
            n = -n;
            d = -d;
        }
        let g = gcd(n, d);
        Ex::R(n / g, d / g)
    }

    pub fn s(k: i64, m: i64, den: i64) -> Ex {
        if k == 0 || den == 0 || m <= 0 {
            return Ex::R(0, 1);
        }
        let (mut k, mut m, mut den) = (k, m, den);
        if den < 0 {
            k = -k;
            den = -den;
        }
        let mut i = 2;
        while i * i <= m {
            while m % (i * i) == 0 {
                m /= i * i;
                k *= i;
            }
            i += 1;
        }
        if m == 1 {
            return Ex::r(k, den);
        }
        let g = gcd(k, den);
        Ex::S(k / g, m, den / g)
    }

    pub fn from_f64(v: f64) -> Option<Ex> {
        if !v.is_finite() {
            return None;
        }
        for d in [
            1i64, 2, 4, 5, 8, 10, 20, 25, 50, 100, 200, 250, 500, 1000, 2000, 5000, 10000,
        ] {
            let n = v * d as f64;
            if (n - n.round()).abs() < 1e-9 && n.abs() < 1e12 {
                return Some(Ex::r(n.round() as i64, d));
            }
        }
        None
    }

    pub fn val(&self) -> f64 {
        match *self {
            Ex::R(n, d) => n as f64 / d as f64,
            Ex::S(k, m, d) => k as f64 * (m as f64).sqrt() / d as f64,
        }
    }

    pub fn neg(self) -> Ex {
        match self {
            Ex::R(n, d) => Ex::R(-n, d),
            Ex::S(k, m, d) => Ex::S(-k, m, d),
        }
    }

    pub fn add(self, o: Ex) -> Option<Ex> {
        match (self, o) {
            (Ex::R(n1, d1), Ex::R(n2, d2)) => Some(Ex::r(n1 * d2 + n2 * d1, d1 * d2)),
            (Ex::S(k1, m1, d1), Ex::S(k2, m2, d2)) if m1 == m2 => {
                Some(Ex::s(k1 * d2 + k2 * d1, m1, d1 * d2))
            }
            _ => None,
        }
    }

    pub fn mul(self, o: Ex) -> Option<Ex> {
        match (self, o) {
            (Ex::R(n1, d1), Ex::R(n2, d2)) => Some(Ex::r(n1 * n2, d1 * d2)),
            (Ex::R(n, d), Ex::S(k, m, e)) | (Ex::S(k, m, e), Ex::R(n, d)) => {
                Some(Ex::s(n * k, m, d * e))
            }
            (Ex::S(k1, m1, d1), Ex::S(k2, m2, d2)) => Some(Ex::s(k1 * k2, m1 * m2, d1 * d2)),
        }
    }

    pub fn inv(self) -> Option<Ex> {
        match self {
            Ex::R(n, d) if n != 0 => Some(Ex::r(d, n)),
            Ex::S(k, m, d) if k != 0 => Some(Ex::s(d, m, k * m)),
            _ => None,
        }
    }

    pub fn sqrt(self) -> Option<Ex> {
        match self {
            Ex::R(n, d) if n >= 0 => Some(Ex::s(1, n * d, d)),
            _ => None,
        }
    }

    pub fn powi(self, n: i32) -> Option<Ex> {
        if n == 0 {
            return Some(Ex::R(1, 1));
        }
        let base = if n < 0 { self.inv()? } else { self };
        let mut acc = Ex::R(1, 1);
        for _ in 0..n.unsigned_abs() {
            acc = acc.mul(base)?;
        }
        Some(acc)
    }

    pub fn pretty(&self) -> String {
        match *self {
            Ex::R(n, d) => {
                if d == 1 {
                    format!("{n}")
                } else {
                    format!("{n}/{d}")
                }
            }
            Ex::S(k, m, d) => {
                let ks = if k == 1 {
                    String::new()
                } else if k == -1 {
                    "-".into()
                } else {
                    format!("{k}")
                };
                let core = format!("{ks}√{m}");
                if d == 1 {
                    core
                } else {
                    format!("{core}/{d}")
                }
            }
        }
    }
}
