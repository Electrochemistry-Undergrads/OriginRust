//! Discriminant analysis (T778) on Fisher's iris data (1936, a public textbook set). The printed numbers of
//! OriginLab's tutorial "Discriminant Analysis" (canonical coefficients, eigenvalues, Wilks' Lambda, chi-square, the
//! posterior probabilities of row 84 and the classification counts) are Origin's own output. The other numbers were
//! computed with numpy and scipy from the textbook formulas (quadratic and leave-one-out by brute force).

use argos_calc::{DiscrimOptions, Discriminant, Priors, discriminant};

fn iris() -> (Vec<Vec<f64>>, Vec<usize>) {
    let text = include_str!("../data/iris_fisher.csv");
    let names = ["setosa", "versicolor", "virginica"];
    let mut rows = Vec::new();
    let mut group = Vec::new();
    for line in text.lines().skip(1) {
        let cells: Vec<&str> = line.split(',').collect();
        rows.push(cells[..4].iter().map(|c| c.parse().unwrap()).collect());
        group.push(names.iter().position(|n| *n == cells[4]).unwrap());
    }
    (rows, group)
}

#[track_caller]
fn close(got: f64, want: f64, tol: f64) {
    assert!((got - want).abs() <= tol, "{got} is not {want}");
}

#[test]
fn origin_tutorial_numbers_for_the_iris_data() {
    let (rows, group) = iris();
    let a = discriminant(&rows, &group, 3, &[], &DiscrimOptions::default()).unwrap();
    let c = a.canonical.as_ref().unwrap();
    close(c.eigenvalues[0], 32.19193, 5e-6);
    close(c.eigenvalues[1], 0.28539, 5e-6);
    close(c.percent[0], 99.12, 5e-3);
    close(c.correlation[0], 0.98482, 5e-6);
    close(c.correlation[1], 0.4712, 5e-5);
    let constants = [-2.10511, -6.66147];
    let coefficients = [[-0.82938, 0.0241], [-1.53447, 2.16452], [2.20121, -0.93192], [2.81046, 2.83919]];
    for k in 0..2 {
        close(c.constant[k], constants[k], 5e-6);
        for (got, want) in c.coefficients.iter().zip(&coefficients) {
            close(got[k], want[k], 5e-6);
        }
    }
    close(c.wilks[0].lambda, 0.02344, 5e-6);
    close(c.wilks[1].lambda, 0.77797, 5e-6);
    close(c.wilks[0].chi_square, 546.1153, 5e-5);
    close(c.wilks[1].chi_square, 36.52966, 5e-6);
    assert_eq!((c.wilks[0].df, c.wilks[1].df), (8.0, 3.0));
    // Row 84: 4.24195E-32, 0.14339, 0.85661.
    let r = &a.training[83];
    close(r.posterior[0] / 4.24195e-32, 1.0, 1e-5);
    close(r.posterior[1], 0.14339, 5e-6);
    close(r.posterior[2], 0.85661, 5e-6);
    assert_eq!(r.allocated, 2);
    // Classification count 50/0/0, 0/48/2, 0/1/49.
    let count = |g: usize, to: usize| (0..150).filter(|&i| group[i] == g && a.training[i].allocated == to).count();
    assert_eq!([count(0, 0), count(1, 1), count(1, 2), count(2, 1), count(2, 2)], [50, 48, 2, 1, 49]);
}

#[test]
fn statistics_against_numpy_and_scipy() {
    let (rows, group) = iris();
    let options = DiscrimOptions { cross_validation: true, ..Default::default() };
    let a = discriminant(&rows, &group, 3, &[], &options).unwrap();
    // scipy.stats.f_oneway per variable.
    let f = [119.26450218450472, 49.160040089612075, 1180.161182252976, 960.0071468018067];
    let p = [1.6696691907693648e-31, 4.492017133309084e-17, 2.856776610962404e-91, 4.169445839443833e-85];
    for j in 0..4 {
        close(a.anova[j].f / f[j], 1.0, 1e-10);
        close(a.anova[j].p / p[j], 1.0, 1e-8);
    }
    let e = a.equality.as_ref().unwrap();
    for (got, want) in e.logdet.iter().zip([-13.067360326587803, -10.874325040246486, -8.927058478258859]) {
        close(*got, want, 1e-9);
    }
    close(e.logdet_pooled, -9.958538770047975, 1e-9);
    close(e.chi_square, 140.94304992349774, 1e-8);
    close(e.p / 3.352034178317213e-20, 1.0, 1e-7);
    assert_eq!(e.df, 20.0);
    close(a.distances[0][1], 89.864186, 5e-7);
    close(a.distances[2][0], 179.384713, 5e-7);
    let (coef, constant) = a.functions.as_ref().unwrap();
    close(coef[0][0], 23.54416672, 1e-8);
    close(constant[0], -85.20985768500591, 1e-8);
    close(constant[2], -103.26970769778174, 1e-8);
    // Atypicality index of NAG g03dc: Beta(p/2, (n - groups - p + 1)/2).
    close(a.training[83].distance[1], 8.439262821512456, 1e-9);
    close(a.training[83].atypicality[1], 0.906175644541363, 1e-9);
    // Leave-one-out: rows 71, 84 and 134 are misclassified.
    let cv = a.cross.unwrap().unwrap();
    let wrong: Vec<usize> = (0..150).filter(|&i| cv[i].allocated != group[i]).map(|i| i + 1).collect();
    assert_eq!(wrong, [71, 84, 134]);
    close(cv[83].posterior[1], 9.92415287e-02, 1e-9);
    close(cv[133].posterior[1], 7.87623756e-01, 1e-9);
}

#[test]
fn quadratic_function_and_proportional_priors() {
    let (rows, group) = iris();
    let options = DiscrimOptions { function: Discriminant::Quadratic, cross_validation: true, ..Default::default() };
    let a = discriminant(&rows, &group, 3, &[], &options).unwrap();
    assert!(a.functions.is_none());
    close(a.training[83].posterior[1], 0.154348331, 1e-9);
    close(a.training[133].posterior[2], 0.395038868, 1e-9);
    close(a.training[83].atypicality[1], 0.8665696552920763, 1e-9);
    let cv = a.cross.unwrap().unwrap();
    let wrong: Vec<usize> = (0..150).filter(|&i| cv[i].allocated != group[i]).map(|i| i + 1).collect();
    assert_eq!(wrong, [69, 71, 84, 134]);
    close(cv[83].posterior[1], 7.13328172e-02, 1e-9);
    // Unequal groups: rows 1..=120 of the data in a fixed order, the other 30 as test data.
    let test: Vec<Option<Vec<f64>>> = rows[120..].iter().cloned().map(Some).collect();
    let options = DiscrimOptions { priors: Priors::Proportional, ..Default::default() };
    let b = discriminant(&rows[..120], &group[..120], 3, &test, &options).unwrap();
    assert_eq!(b.counts, [50, 50, 20]);
    close(b.priors[2], 20.0 / 120.0, 1e-15);
    assert_eq!(b.test.len(), 30);
    // numpy: q = -D2/2 + ln pi with the pooled covariance of the 120 training rows (with equal priors row 84 is
    // 0.303 / 0.697 and only one test row goes to versicolor).
    close(b.training[70].posterior[1], 0.585978627, 1e-9);
    close(b.training[83].posterior[1], 0.521106909, 1e-9);
    let tested: Vec<_> = b.test.iter().map(|c| c.as_ref().unwrap()).collect();
    close(tested[13].posterior[1], 0.971566294, 1e-9);
    close(tested[29].posterior[2], 0.943299104, 1e-9);
    assert_eq!([0, 1, 2].map(|g| tested.iter().filter(|c| c.allocated == g).count()), [0, 3, 27]);
}

#[test]
fn correlations_do_not_depend_on_the_unit_of_the_data() {
    let (rows, group) = iris();
    let plain = discriminant(&rows, &group, 3, &[], &DiscrimOptions::default()).unwrap();
    for unit in [1e120, 1e-120] {
        let scaled: Vec<Vec<f64>> = rows.iter().map(|r| r.iter().map(|v| v * unit).collect()).collect();
        let a = discriminant(&scaled, &group, 3, &[], &DiscrimOptions::default()).unwrap();
        let matrices =
            [(&a.total_correlation, &plain.total_correlation), (&a.pooled_correlation, &plain.pooled_correlation)];
        for (got, want) in matrices {
            for (g, w) in got.iter().flatten().zip(want.iter().flatten()) {
                close(*g, *w, 1e-9);
            }
        }
    }
}
