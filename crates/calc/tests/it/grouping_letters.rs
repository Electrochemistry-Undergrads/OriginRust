//! Grouping letters of the means comparisons (`grouping_letters`, T833). The expected letters are the ones listed in
//! the T833 brief; the one-way cases take their p-values from the same comparisons Tukey and Fisher give in the brief.

use argos_calc::{Comparison, MeansComparison, anova_one_way, grouping_letters};

/// A comparison of groups `i` and `j` (`i < j`) that is significant or not; the other fields are not used.
fn pair(i: usize, j: usize, significant: bool) -> Comparison {
    Comparison {
        i,
        j,
        diff: 0.0,
        se: 1.0,
        stat: 0.0,
        p: if significant { 0.001 } else { 0.5 },
        lcl: f64::NAN,
        ucl: f64::NAN,
        alpha: 0.05,
        significant,
    }
}

/// All pairs of `k` groups, significant unless listed in `not_sig`.
fn all_pairs(k: usize, not_sig: &[(usize, usize)]) -> Vec<Comparison> {
    let mut out = Vec::new();
    for i in 0..k {
        for j in i + 1..k {
            let sig = !not_sig.contains(&(i, j));
            out.push(pair(i, j, sig));
        }
    }
    out
}

fn letters(got: &[(usize, String)]) -> Vec<String> {
    got.iter().map(|(_, l)| l.clone()).collect()
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn five_groups_with_a_chain_of_equal_neighbours() {
    // Means 5,4,3,2,1; only the neighbours (0,1),(1,2),(2,3),(3,4) are not significant.
    let means = [5.0, 4.0, 3.0, 2.0, 1.0];
    let pairs = all_pairs(5, &[(0, 1), (1, 2), (2, 3), (3, 4)]);
    let got = grouping_letters(&means, &pairs).unwrap();
    assert_eq!(letters(&got), s(&["A", "AB", "BC", "CD", "D"]));
    assert_eq!(got.iter().map(|(g, _)| *g).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4]);
}

#[test]
fn four_groups_where_the_first_is_equal_to_the_rest_but_they_differ() {
    // Means 4,3,2,1; group 0 is not different from groups 1, 2 and 3, which differ among themselves.
    let means = [4.0, 3.0, 2.0, 1.0];
    let pairs = all_pairs(4, &[(0, 1), (0, 2), (0, 3)]);
    let got = grouping_letters(&means, &pairs).unwrap();
    assert_eq!(letters(&got), s(&["ABC", "A", "B", "C"]));
}

#[test]
fn no_significant_pair_gives_one_letter() {
    let means = [1.0, 2.0, 3.0];
    let got = grouping_letters(&means, &all_pairs(3, &[(0, 1), (0, 2), (1, 2)])).unwrap();
    assert_eq!(letters(&got), s(&["A", "A", "A"]));
}

#[test]
fn every_pair_significant_gives_one_letter_per_group() {
    let means = [1.0, 2.0, 3.0, 4.0];
    let got = grouping_letters(&means, &all_pairs(4, &[])).unwrap();
    assert_eq!(letters(&got), s(&["A", "B", "C", "D"]));
    assert_eq!(got.iter().map(|(g, _)| *g).collect::<Vec<_>>(), vec![3, 2, 1, 0]);
}

#[test]
fn unsorted_means_come_back_sorted_with_their_indexes() {
    let means = [1.0, 3.0, 2.0];
    let got = grouping_letters(&means, &all_pairs(3, &[])).unwrap();
    assert_eq!(got, vec![(1, "A".to_string()), (2, "B".to_string()), (0, "C".to_string())]);
}

#[test]
fn equal_means_keep_their_input_order() {
    let means = [2.0, 2.0];
    let got = grouping_letters(&means, &all_pairs(2, &[])).unwrap();
    assert_eq!(got, vec![(0, "A".to_string()), (1, "B".to_string())]);
}

#[test]
fn a_group_without_a_finite_mean_is_left_out() {
    let means = [2.0, f64::NAN, 1.0];
    let pairs = vec![pair(0, 1, true), pair(0, 2, true), pair(1, 2, true)];
    let got = grouping_letters(&means, &pairs).unwrap();
    assert_eq!(got, vec![(0, "A".to_string()), (2, "B".to_string())]);
}

#[test]
fn letters_after_z_are_lower_case_then_numbered() {
    // 54 groups, all significant: the 53rd letter is "(53)" and the 54th "(54)".
    let k = 54;
    let means: Vec<f64> = (0..k).map(|g| 100.0 - g as f64).collect();
    let got = grouping_letters(&means, &all_pairs(k, &[])).unwrap();
    assert_eq!(got[0].1, "A");
    assert_eq!(got[25].1, "Z");
    assert_eq!(got[26].1, "a");
    assert_eq!(got[51].1, "z");
    assert_eq!(got[52].1, "(53)");
    assert_eq!(got[53].1, "(54)");
}

#[test]
fn more_than_200_letter_sets_give_up() {
    // 201 groups, all pairs significant: 201 sets needed.
    let means: Vec<f64> = (0..201).map(|g| 300.0 - g as f64).collect();
    assert!(grouping_letters(&means, &all_pairs(201, &[])).is_none());
    // 200 is the largest that still gives a table.
    let means: Vec<f64> = (0..200).map(|g| 300.0 - g as f64).collect();
    let got = grouping_letters(&means, &all_pairs(200, &[])).unwrap();
    assert_eq!(got.len(), 200);
}

#[test]
fn one_way_tukey_three_groups_matches_the_reference_letters() {
    // Columns P, Q, R; MSE 1.854166667 on 9 error df. Tukey p values (scipy): Q-P 0.1497, R-P 0.00519, R-Q 0.1233.
    let p = [10.0, 11.0, 12.0, 13.0];
    let q = [12.0, 13.0, 14.0, 15.0];
    let r = [14.0, 15.0, 16.0, 17.5];
    let anova = anova_one_way(&[&p, &q, &r]).unwrap();
    let pairs = anova.compare(MeansComparison::Tukey, 0.05);
    let means: Vec<f64> = anova.groups.iter().map(|g| g.mean).collect();
    let got = grouping_letters(&means, &pairs).unwrap();
    assert_eq!(got, vec![(2, "A".to_string()), (1, "AB".to_string()), (0, "B".to_string())]);
}

#[test]
fn one_way_tukey_five_groups_matches_the_reference_letters() {
    // Tukey p values (scipy studentized range): c-a 0.0737, c-b 0.1585, e-b 0.0564 are not significant, the rest are.
    let a = [20.1, 21.4, 19.8, 20.6];
    let b = [23.0, 22.1, 24.2, 23.5];
    let c = [21.9, 22.6, 21.0, 22.3];
    let d = [26.8, 27.5, 25.9, 27.0];
    let e = [24.9, 24.1, 25.6, 24.4];
    let anova = anova_one_way(&[&a, &b, &c, &d, &e]).unwrap();
    let pairs = anova.compare(MeansComparison::Tukey, 0.05);
    let means: Vec<f64> = anova.groups.iter().map(|g| g.mean).collect();
    let got = grouping_letters(&means, &pairs).unwrap();
    let want = vec![(3, "A"), (4, "B"), (1, "BC"), (2, "CD"), (0, "D")];
    let want: Vec<(usize, String)> = want.into_iter().map(|(g, l)| (g, l.to_string())).collect();
    assert_eq!(got, want);
}

#[test]
fn one_way_fisher_lsd_five_groups_gives_one_letter_each() {
    let a = [20.1, 21.4, 19.8, 20.6];
    let b = [23.0, 22.1, 24.2, 23.5];
    let c = [21.9, 22.6, 21.0, 22.3];
    let d = [26.8, 27.5, 25.9, 27.0];
    let e = [24.9, 24.1, 25.6, 24.4];
    let anova = anova_one_way(&[&a, &b, &c, &d, &e]).unwrap();
    let pairs = anova.compare(MeansComparison::FisherLsd, 0.05);
    let means: Vec<f64> = anova.groups.iter().map(|g| g.mean).collect();
    let got = grouping_letters(&means, &pairs).unwrap();
    let want = vec![(3, "A"), (4, "B"), (1, "C"), (2, "D"), (0, "E")];
    let want: Vec<(usize, String)> = want.into_iter().map(|(g, l)| (g, l.to_string())).collect();
    assert_eq!(got, want);
}
