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
    fn rational(n: i64, d: i64) -> Option<Ex> {
        if n == i64::MIN || d == i64::MIN || d == 0 {
            None
        } else {
            Some(Self::r(n, d))
        }
    }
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

    fn radical(k: i64, m: i64, den: i64) -> Option<Ex> {
        // Bound trial division and keep f64 if the symbolic part overflows.
        if !(0..=1_000_000_000).contains(&m) || den == i64::MIN || k == i64::MIN {
            return None;
        }
        k.abs().checked_mul((m as f64).sqrt().ceil() as i64)?;
        Some(Ex::s(k, m, den))
    }
    fn s(k: i64, m: i64, den: i64) -> Ex {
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
            1i64, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 15, 16, 18, 20, 25, 50, 100, 200, 250,
            500, 1000, 2000, 5000, 10000,
        ] {
            let n = v * d as f64;
            if (n - n.round()).abs() < 1e-9 && n.abs() < 1e12 && (v == 0.0 || n.round() != 0.0) {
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
            (Ex::R(n1, d1), Ex::R(n2, d2)) => Self::rational(
                n1.checked_mul(d2)?.checked_add(n2.checked_mul(d1)?)?,
                d1.checked_mul(d2)?,
            ),
            (Ex::S(k1, m1, d1), Ex::S(k2, m2, d2)) if m1 == m2 => Ex::radical(
                k1.checked_mul(d2)?.checked_add(k2.checked_mul(d1)?)?,
                m1,
                d1.checked_mul(d2)?,
            ),
            _ => None,
        }
    }

    pub fn mul(self, o: Ex) -> Option<Ex> {
        match (self, o) {
            (Ex::R(n1, d1), Ex::R(n2, d2)) => {
                Self::rational(n1.checked_mul(n2)?, d1.checked_mul(d2)?)
            }
            (Ex::R(n, d), Ex::S(k, m, e)) | (Ex::S(k, m, e), Ex::R(n, d)) => {
                Ex::radical(n.checked_mul(k)?, m, d.checked_mul(e)?)
            }
            (Ex::S(k1, m1, d1), Ex::S(k2, m2, d2)) => Ex::radical(
                k1.checked_mul(k2)?,
                m1.checked_mul(m2)?,
                d1.checked_mul(d2)?,
            ),
        }
    }

    pub fn inv(self) -> Option<Ex> {
        match self {
            Ex::R(n, d) if n != 0 => Some(Ex::r(d, n)),
            Ex::S(k, m, d) if k != 0 => Ex::radical(d, m, k.checked_mul(m)?),
            _ => None,
        }
    }

    pub fn sqrt(self) -> Option<Ex> {
        match self {
            Ex::R(n, d) if n >= 0 => Ex::radical(1, n.checked_mul(d)?, d),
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
