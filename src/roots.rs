//! Numerical candidates on a bounded interval. A sign change alone does not
//! certify a zero (poles). A sampled scan is never a proof of an interval.
fn bracket(
    f: &mut impl FnMut(f64) -> f64,
    out: &mut Vec<f64>,
    (mut a, mut fa): (f64, f64),
    (mut b, fb): (f64, f64),
) {
    if !fa.is_finite()
        || !fb.is_finite()
        || fa == 0.
        || fb == 0.
        || fa.is_sign_positive() == fb.is_sign_positive()
    {
        return;
    }
    let scale = fa.abs().max(fb.abs());
    let mut best = (a, fa.abs());
    for _ in 0..72 {
        let x = a + (b - a) * 0.5;
        if x == a || x == b {
            break;
        }
        let fx = f(x);
        if !fx.is_finite() {
            return;
        }
        if fx.abs() < best.1 {
            best = (x, fx.abs())
        }
        if fx == 0. {
            break;
        }
        if fa.is_sign_positive() == fx.is_sign_positive() {
            a = x;
            fa = fx
        } else {
            b = x
        }
    }
    if best.1 <= 1e-8 * scale && best.1 < 1e-7 * scale.min(1.0) {
        out.push(best.0);
    }
}

pub fn find_roots(mut f: impl FnMut(f64) -> f64, lo: f64, hi: f64, n: usize) -> Vec<f64> {
    if !lo.is_finite() || !hi.is_finite() || hi < lo || !(hi - lo).is_finite() {
        return vec![];
    }
    if hi == lo {
        return if f(lo) == 0. { vec![lo] } else { vec![] };
    }
    let n = n.clamp(16, 20000);
    let mut out = Vec::new();
    let mut prev = (lo, f(lo));
    let mut before = prev;
    for i in 1..=n {
        let x = if i == n {
            hi
        } else {
            lo + (hi - lo) * (i as f64 / n as f64)
        };
        let next = (x, f(x));
        let (mid, fm) = prev;
        if fm == 0. || (i == 1 && next.1.is_finite() && fm.abs() <= 1e-11 * next.1.abs().min(1.)) {
            out.push(mid);
        }
        if i == n && (next.1 == 0. || (fm.is_finite() && next.1.abs() <= 1e-11 * fm.abs().min(1.)))
        {
            out.push(x)
        }
        bracket(&mut f, &mut out, prev, next);
        if i >= 2 && before.1.is_finite() && fm.is_finite() && next.1.is_finite() {
            let sign = if before.1 > fm && fm <= next.1 {
                1.
            } else if before.1 < fm && fm >= next.1 {
                -1.
            } else {
                0.
            };
            if sign != 0. && sign * before.1 > 0. && sign * next.1 > 0. && sign * fm >= 0. {
                // Refine one extremum. If it crosses the axis there are two
                // distinct roots inside the bracket, not one tangency.
                let (mut a, mut b) = (before.0, next.0);
                let g = 0.6180339887498949;
                let (mut c, mut d) = (b - g * (b - a), a + g * (b - a));
                let (mut fc, mut fd) = (sign * f(c), sign * f(d));
                for _ in 0..70 {
                    if !fc.is_finite() || !fd.is_finite() || c == d {
                        break;
                    }
                    if fc < fd {
                        b = d;
                        d = c;
                        fd = fc;
                        c = b - g * (b - a);
                        fc = sign * f(c)
                    } else {
                        a = c;
                        c = d;
                        fc = fd;
                        d = a + g * (b - a);
                        fd = sign * f(d)
                    }
                }
                let xm = a + (b - a) * 0.5;
                let v = f(xm);
                let scale = before.1.abs().max(next.1.abs()).min(1.);
                if v.is_finite() && fc.is_finite() && fd.is_finite() {
                    if v.abs() <= scale * 1e-10 {
                        if fm != 0. {
                            out.push(xm)
                        }
                    } else if sign * v < 0. {
                        bracket(&mut f, &mut out, before, (xm, v));
                        bracket(&mut f, &mut out, (xm, v), next);
                    }
                }
            }
        }
        before = prev;
        prev = next;
    }
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() <= 1e-10 + 64. * f64::EPSILON * a.abs().max(b.abs()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoints() {
        assert_eq!(find_roots(|x| x * (x - 1.), 0., 1., 45), vec![0., 1.]);
        assert_eq!(find_roots(|x| x.sqrt(), -1., 1., 80), vec![0.]);
        assert_eq!(find_roots(f64::sin, 0., std::f64::consts::PI, 100).len(), 2);
    }
    #[test]
    fn no_poles() {
        for p in [0., 0.1223, -0.83] {
            assert!(find_roots(|x| 1. / (x - p), -1., 1., 100).is_empty());
        }
        assert!(find_roots(f64::tan, 1., 2., 101).is_empty());
        assert!(find_roots(|x| x * x + 1e-8, -1., 1., 123).is_empty());
    }
    #[test]
    fn close_and_double() {
        let rs = find_roots(|x| (x - 0.1234) * (x - 0.12341), 0., 1., 100);
        assert_eq!(rs.len(), 2);
        assert!((rs[0] - 0.1234).abs() < 1e-9 && (rs[1] - 0.12341).abs() < 1e-9);
        let rs = find_roots(|x| (x - 0.1234).powi(2), 0., 1., 100);
        assert_eq!(rs.len(), 1);
        assert!((rs[0] - 0.1234).abs() < 1e-9);
    }
}
