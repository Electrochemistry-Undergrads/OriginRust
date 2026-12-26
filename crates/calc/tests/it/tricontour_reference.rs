//! Contours of scattered points against scipy and shapely (`tools/tricontour-ref.py`; none of these numbers come from
//! Origin).

#[path = "../fixtures/tricontour.rs"]
mod fixtures;

use argos_calc::tricontour::{LevelLine, Outline, Point, TriMesh, between};
use fixtures::{CASES, Case, WIDE};

/// The case's points, and the lower left corner and the size of their box.
fn mesh(c: &Case) -> (TriMesh, Point, f64) {
    let m = TriMesh::new(c.x, c.y, c.z).unwrap();
    let range = |v: &[f64]| v.iter().fold((f64::MAX, f64::MIN), |r, &a| (r.0.min(a), r.1.max(a)));
    let (x, y) = (range(c.x), range(c.y));
    (m, (x.0, y.0), (x.1 - x.0).max(y.1 - y.0))
}

/// Twice the area is summed from the first corner on, which keeps it exact far from zero.
fn area(p: &[Point]) -> f64 {
    let Some(o) = p.first() else { return 0.0 };
    let twice = |a: Point, b: Point| (a.0 - o.0) * (b.1 - o.1) - (b.0 - o.0) * (a.1 - o.1);
    p.windows(2).map(|w| twice(w[0], w[1])).sum::<f64>() / 2.0
}

fn length(l: &LevelLine) -> f64 {
    let open: f64 = l.points.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
    let (a, b) = (l.points[0], l.points[l.points.len() - 1]);
    open + if l.closed { (a.0 - b.0).hypot(a.1 - b.1) } else { 0.0 }
}

#[test]
fn the_triangles_are_scipys() {
    for c in CASES {
        let (m, ..) = mesh(c);
        let mut got = m.triangles.clone();
        got.iter_mut().for_each(|t| t.sort_unstable());
        got.sort_unstable();
        assert_eq!(got, c.triangles, "{}", c.name);
    }
}

/// X and Y are used as they are also where one range is a hundred to a million times the other.
#[test]
fn many_points_with_very_different_ranges_get_scipys_triangles() {
    for &(n, ratio, count, key) in WIDE {
        let x: Vec<f64> = (0..n).map(|i| ((i * i * 31 + i * 7919) % 100_003) as f64).collect();
        let y: Vec<f64> = (0..n).map(|i| ((i * i * 6151 + i * 977) % 100_003) as f64 / ratio).collect();
        let m = TriMesh::new(&x, &y, &vec![0.0; x.len()]).unwrap();
        let sum = m.triangles.iter().fold(0u64, |sum, t| {
            let mut t = t.map(|i| i as u64);
            t.sort_unstable();
            sum.wrapping_add((t[0] * 1_000_003 + t[1]).wrapping_mul(1_000_003).wrapping_add(t[2]))
        });
        assert_eq!((m.triangles.len(), sum), (count, key), "{n} points, ratio {ratio}");
    }
}

#[test]
fn values_between_the_points_are_scipys() {
    for c in CASES {
        let (m, ..) = mesh(c);
        let r = m.reader();
        let size = c.z.iter().fold(0.0f64, |a, z| a.max(z.abs()));
        // Where the points stand far from zero, a place is known to fewer digits.
        let tol = if c.name == "a million away" { 1e-9 } else { 1e-12 };
        for &[x, y, want] in c.places {
            let got = r.at((x, y));
            assert_eq!(got.is_none(), want.is_nan(), "{}: ({x}, {y})", c.name);
            assert!(got.is_none_or(|z| (z - want).abs() <= tol * size), "{}: ({x}, {y}): {got:?}, {want}", c.name);
        }
        assert!(c.places.iter().any(|p| p[2].is_nan()) && c.places.iter().any(|p| p[2].is_finite()));
    }
}

#[test]
fn the_lines_go_through_every_crossing_once() {
    for c in CASES {
        let (m, low, size) = mesh(c);
        for l in c.levels {
            let lines = m.level_lines(l.level);
            let what = format!("{} at {}", c.name, l.level);
            let points = || lines.iter().flat_map(|l| &l.points);
            assert_eq!(points().count(), l.crossings, "{what}");
            let sums = points().fold((0.0, 0.0), |s, p| (s.0 + p.0 - low.0, s.1 + p.1 - low.1));
            let tol = 1e-8 * size;
            assert!(
                (sums.0 - l.sums[0]).abs() < tol && (sums.1 - l.sums[1]).abs() < tol,
                "{what}: {sums:?} {:?}",
                l.sums
            );
            let got: f64 = lines.iter().map(length).sum();
            assert!((got - l.length).abs() < tol, "{what}: length {got}, {}", l.length);
        }
    }
}

#[test]
fn the_areas_below_a_level_match_with_and_without_an_outline() {
    for c in CASES {
        let (m, _, size) = mesh(c);
        let outline = Outline::new(c.outline.0, c.outline.1).unwrap();
        for l in c.levels {
            let (mut below, mut inside) = (0.0, 0.0);
            for t in 0..m.triangles.len() {
                let p = m.band(t, f64::NEG_INFINITY, l.level);
                below += area(&p).abs();
                let part = area(&between(&m.inside(t, &outline), f64::NEG_INFINITY, l.level)).abs();
                inside += part;
                // The short cut for polygons no side of the outline comes near.
                match p.is_empty().then_some(false).or_else(|| outline.holds(&p)) {
                    Some(true) => assert!((part - area(&p).abs()).abs() < 1e-9 * size * size),
                    Some(false) => assert!(part < 1e-9 * size * size),
                    None => {}
                }
            }
            let tol = 1e-8 * size * size;
            let what = format!("{} at {}", c.name, l.level);
            assert!((below - l.below).abs() < tol, "{what}: {below}, {}", l.below);
            assert!((inside - l.below_inside).abs() < tol, "{what}: {inside}, {}", l.below_inside);
        }
    }
}

#[test]
fn a_line_is_cut_where_the_outline_cuts_it() {
    for c in CASES {
        let (m, _, size) = mesh(c);
        let outline = Outline::new(c.outline.0, c.outline.1).unwrap();
        for l in c.levels {
            for line in m.level_lines(l.level) {
                let parts = outline.clip_line(&line);
                // The length inside, from walking along the line in small steps.
                let kept: f64 = parts.iter().map(length).sum();
                let n = line.points.len();
                let mut walked = 0.0;
                for i in 0..if line.closed { n } else { n - 1 } {
                    let (a, b) = (line.points[i], line.points[(i + 1) % n]);
                    let step = (b.0 - a.0).hypot(b.1 - a.1) / 200.0;
                    let at = |k: usize| {
                        let t = (k as f64 + 0.5) / 200.0;
                        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
                    };
                    walked += (0..200).filter(|&k| outline.contains(at(k))).count() as f64 * step;
                }
                assert!((kept - walked).abs() < 0.01 * size, "{} at {}: {kept}, {walked}", c.name, l.level);
            }
        }
    }
}
