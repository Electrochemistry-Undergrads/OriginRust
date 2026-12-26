//! The two questions a Delaunay triangulation asks, answered without rounding: on which side of a line a point is,
//! and whether it is inside a circle. A quick answer is taken when it is far enough from zero to be sure; otherwise the
//! determinant is worked out exactly, as a sum of numbers that do not overlap (J. R. Shewchuk, "Adaptive Precision
//! Floating-Point Arithmetic and Fast Robust Geometric Predicates", 1997).
//!
//! The coordinates must be of moderate size (say 1e-60 to 1e60, or zero), so that no product leaves the range of
//! the numbers.

type P = (f64, f64);

/// Half the distance from 1 to the next number.
const EPS: f64 = f64::EPSILON / 2.0;

/// The sum and its rounding error.
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let bv = s - a;
    (s, (a - (s - bv)) + (b - bv))
}

/// The product and its rounding error.
fn two_product(a: f64, b: f64) -> (f64, f64) {
    let split = |a: f64| {
        let c = 134_217_729.0 * a;
        let hi = c - (c - a);
        (hi, a - hi)
    };
    let p = a * b;
    let ((ah, al), (bh, bl)) = (split(a), split(b));
    (p, al * bl - (((p - ah * bh) - al * bh) - ah * bl))
}

/// An exact number: the sum of its parts, which do not overlap, the smallest first and none of them zero.
#[derive(Clone)]
struct Exact(Vec<f64>);

impl Exact {
    fn difference(a: f64, b: f64) -> Exact {
        let (s, e) = two_sum(a, -b);
        Exact([e, s].into_iter().filter(|v| *v != 0.0).collect())
    }

    fn plus(&self, other: &Exact) -> Exact {
        let (e, f) = (&self.0, &other.0);
        let mut parts = Vec::with_capacity(e.len() + f.len());
        let (mut i, mut j) = (0, 0);
        while i < e.len() || j < f.len() {
            if j == f.len() || (i < e.len() && e[i].abs() < f[j].abs()) {
                parts.push(e[i]);
                i += 1;
            } else {
                parts.push(f[j]);
                j += 1;
            }
        }
        let mut out = Vec::with_capacity(parts.len());
        let mut q = 0.0;
        for p in parts {
            let (s, err) = two_sum(q, p);
            if err != 0.0 {
                out.push(err);
            }
            q = s;
        }
        if q != 0.0 {
            out.push(q);
        }
        Exact(out)
    }

    fn scaled(&self, b: f64) -> Exact {
        let mut out = Vec::with_capacity(2 * self.0.len());
        let mut q = 0.0;
        for &e in &self.0 {
            let (p, low) = two_product(e, b);
            let (s, err) = two_sum(q, low);
            let (t, err2) = two_sum(p, s);
            out.extend([err, err2].into_iter().filter(|v| *v != 0.0));
            q = t;
        }
        if q != 0.0 {
            out.push(q);
        }
        Exact(out)
    }

    fn times(&self, other: &Exact) -> Exact {
        other.0.iter().fold(Exact(Vec::new()), |sum, &f| sum.plus(&self.scaled(f)))
    }

    fn minus(&self, other: &Exact) -> Exact {
        self.plus(&Exact(other.0.iter().map(|v| -v).collect()))
    }

    /// The largest part: it has the sign of the whole.
    fn leading(&self) -> f64 {
        self.0.last().copied().unwrap_or(0.0)
    }
}

/// Positive when `a`, `b`, `c` turn counterclockwise, negative when clockwise, zero when they are on one line. The
/// value is about twice the area of the triangle.
pub(crate) fn orient(a: P, b: P, c: P) -> f64 {
    let (left, right) = ((a.0 - c.0) * (b.1 - c.1), (a.1 - c.1) * (b.0 - c.0));
    let det = left - right;
    if det.abs() > (3.0 + 16.0 * EPS) * EPS * (left.abs() + right.abs()) {
        return det;
    }
    let d = Exact::difference;
    d(a.0, c.0).times(&d(b.1, c.1)).minus(&d(a.1, c.1).times(&d(b.0, c.0))).leading()
}

/// Positive when `d` is inside the circle through the counterclockwise triangle `a`, `b`, `c`, zero when it is on it.
pub(crate) fn in_circle(a: P, b: P, c: P, d: P) -> f64 {
    let [(ax, ay), (bx, by), (cx, cy)] = [a, b, c].map(|p| (p.0 - d.0, p.1 - d.1));
    let (a2, b2, c2) = (ax * ax + ay * ay, bx * bx + by * by, cx * cx + cy * cy);
    let (bc, cb, ca, ac, ab, ba) = (bx * cy, cx * by, cx * ay, ax * cy, ax * by, bx * ay);
    let det = a2 * (bc - cb) + b2 * (ca - ac) + c2 * (ab - ba);
    let size = a2 * (bc.abs() + cb.abs()) + b2 * (ca.abs() + ac.abs()) + c2 * (ab.abs() + ba.abs());
    if det.abs() > (10.0 + 96.0 * EPS) * EPS * size {
        return det;
    }
    let [a, b, c] = [a, b, c].map(|p| (Exact::difference(p.0, d.0), Exact::difference(p.1, d.1)));
    let part = |p: &(Exact, Exact), q: &(Exact, Exact), r: &(Exact, Exact)| {
        let square = p.0.times(&p.0).plus(&p.1.times(&p.1));
        q.0.times(&r.1).minus(&r.0.times(&q.1)).times(&square)
    };
    part(&a, &b, &c).plus(&part(&b, &c, &a)).plus(&part(&c, &a, &b)).leading()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_on_a_line_or_off_it_by_the_last_digit() {
        assert_eq!(orient((0.0, 0.0), (0.25, 0.75), (0.5, 1.5)), 0.0);
        for k in 1..50 {
            let (x, up) = (f64::from(k) / 64.0 + 12.0, (f64::from(k) / 64.0 + 12.0).next_up());
            let (a, b) = ((0.5, 0.5), (24.0, 24.0));
            assert_eq!(orient(a, b, (x, x)), 0.0);
            assert!(orient(a, b, (x, up)) > 0.0 && orient(a, b, (up, x)) < 0.0);
            assert!(orient(b, a, (x, up)) < 0.0);
        }
    }

    #[test]
    fn points_on_a_circle_or_off_it_by_the_last_digit() {
        // Points on the circle of radius 65 round the origin, whole and divided by 2^20, moved by a whole number.
        let p = [(63.0, 16.0), (-33.0, 56.0), (-52.0, -39.0), (25.0, -60.0), (0.0, 65.0), (65.0, 0.0)];
        for (scale, shift) in [(1.0, 0.0), (1.0 / 1_048_576.0, 0.0), (1.0, 1_000_000.0), (1.0 / 4096.0, 300.0)] {
            let q = p.map(|(x, y): P| (x * scale + shift, y * scale - 2.0 * shift));
            for k in 3..6 {
                assert_eq!(in_circle(q[0], q[1], q[2], q[k]), 0.0);
            }
            let (x, y) = q[5];
            assert!(in_circle(q[0], q[1], q[2], (x.next_down(), y)) > 0.0);
            assert!(in_circle(q[0], q[1], q[2], (x.next_up(), y)) < 0.0);
        }
    }

    #[test]
    fn small_whole_numbers_match_whole_number_arithmetic() {
        let mut s = 99u64;
        let mut rnd = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            i128::from(s >> 40) - (1 << 23)
        };
        // Coordinates of 24 bits: the determinant needs up to about 100 bits, twice as many as a number has.
        let sum = |a: i128, b: i128| a * a + b * b;
        for _ in 0..300 {
            let [mut a, b, c, d] = std::array::from_fn(|_| (rnd(), rnd()));
            // Half of the time a point close to another one.
            if rnd() > 0 {
                a = (b.0 + 1, b.1 - 1);
            }
            let f = |p: (i128, i128)| (p.0 as f64, p.1 as f64);
            let [u, v, w] = [a, b, c].map(|p| (p.0 - d.0, p.1 - d.1));
            let det = sum(u.0, u.1) * (v.0 * w.1 - w.0 * v.1)
                + sum(v.0, v.1) * (w.0 * u.1 - u.0 * w.1)
                + sum(w.0, w.1) * (u.0 * v.1 - v.0 * u.1);
            let sign = |v: f64| if v == 0.0 { 0 } else { v.signum() as i128 };
            assert_eq!(sign(in_circle(f(a), f(b), f(c), f(d))), det.signum());
            let turn = (a.0 - c.0) * (b.1 - c.1) - (a.1 - c.1) * (b.0 - c.0);
            assert_eq!(sign(orient(f(a), f(b), f(c))), turn.signum());
            // The exact way alone, on numbers with a rounding error in every difference.
            let e = Exact::difference(0.1, 1e-20).times(&Exact::difference(3.0, 1e-17));
            assert!(e.minus(&e.clone()).0.is_empty() && e.0.len() > 2);
        }
    }
}
