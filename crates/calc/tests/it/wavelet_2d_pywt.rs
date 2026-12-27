//! Two-dimensional and multi-level wavelet transforms against independent references: the 2D
//! quarters are from a numpy implementation of the periodic rule of `wavelet2d.rs` (filters of
//! PyWavelets, the index rule of `docs/spec/analysis-tools.md` 19.2), which equals `pywt.dwt2` for
//! Haar exactly (orientation and sign included); the zero-padded levels are PyWavelets' `wavedec`
//! with `mode="zero"`. Tolerance 1e-12.
#![allow(clippy::excessive_precision)] // the digits as the reference printed them

use argos_calc::wavelet::{Extension, Wavelet, decompose};
use argos_calc::wavelet2d::{dwt2, idwt2};

const ROWS: usize = 4;
const COLS: usize = 6;

/// `sin(0.7 i) + cos(1.3 j) + 0.1 i j`, the same matrix as the reference script.
fn matrix() -> Vec<f64> {
    (0..ROWS)
        .flat_map(|i| (0..COLS).map(move |j| (0.7 * i as f64).sin() + (1.3 * j as f64).cos() + 0.1 * (i * j) as f64))
        .collect()
}

/// `haar` on the 4 x 6 matrix (`matrix()`): the quarters ca, ch, cv, cd, 2 x 3 each.
const HAAR: [&[f64]; 4] = [
    &[
        1.961716515862279e+00,
        -6.886033703313963e-01,
        2.539321984266092e+00,
        3.366157925261922e+00,
        1.515838039068247e+00,
        5.543763393665735e+00,
    ],
    &[
        -6.942176872376912e-01,
        -8.942176872376911e-01,
        -1.094217687237691e+00,
        7.224036333958636e-02,
        -1.277596366604138e-01,
        -3.277596366604144e-01,
    ],
    &[
        6.825011713754127e-01,
        -1.809564491688075e-01,
        -5.580709544276464e-01,
        4.825011713754126e-01,
        -3.809564491688076e-01,
        -7.580709544276467e-01,
    ],
    &[
        5.000000000000016e-02,
        4.999999999999993e-02,
        4.999999999999993e-02,
        4.999999999999991e-02,
        4.999999999999998e-02,
        4.999999999999991e-02,
    ],
];

/// `db2` on the 4 x 6 matrix (`matrix()`): the quarters ca, ch, cv, cd, 2 x 3 each.
const DB2: [&[f64]; 4] = [
    &[
        5.322340270432716e+00,
        2.737061503817746e+00,
        1.348505324254713e+00,
        3.196467034026891e+00,
        1.857598428925698e+00,
        -2.237780736648864e-01,
    ],
    &[
        -1.740395247180249e+00,
        -1.020780004909586e+00,
        -1.420780004909586e+00,
        3.720077617683682e-01,
        3.720077617683685e-01,
        3.720077617683685e-01,
    ],
    &[
        -1.048103916762453e-01,
        -7.856957276863954e-01,
        2.741722660062672e-01,
        4.148048505944183e-01,
        -7.856957276863955e-01,
        2.741722660062675e-01,
    ],
    &[
        3.000000000000000e-01,
        5.551115123125783e-17,
        -1.526556658859590e-16,
        1.387778780781446e-16,
        -6.938893903907228e-17,
        -5.551115123125783e-17,
    ],
];

/// `bior2.2` on the 4 x 6 matrix (`matrix()`): the quarters ca, ch, cv, cd, 2 x 3 each.
const BIOR2_2: [&[f64]; 4] = [
    &[
        5.399212977982716e+00,
        4.826024369619420e+00,
        1.350209086259682e+00,
        1.528313518005797e+00,
        2.555124909642500e+00,
        -1.420690373717239e+00,
    ],
    &[
        -1.320484501654644e+00,
        -5.204845016546440e-01,
        -7.704845016546438e-01,
        -1.514928222434612e-01,
        -1.514928222434609e-01,
        -1.514928222434609e-01,
    ],
    &[
        -9.923292900778344e-01,
        -1.959432053090611e-01,
        5.317462631658547e-01,
        -3.923292900778352e-01,
        -1.959432053090611e-01,
        5.317462631658549e-01,
    ],
    &[
        3.000000000000003e-01,
        -1.526556658859590e-16,
        -2.775557561562891e-17,
        -4.857225732735060e-17,
        5.551115123125783e-17,
        -1.179611963664229e-16,
    ],
];

fn assert_close(got: &[f64], want: &[f64], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (k, (a, b)) in got.iter().zip(want).enumerate() {
        assert!((a - b).abs() < 1e-12, "{what}[{k}]: {a} vs {b}");
    }
}

#[test]
fn quarters_match_the_reference_for_haar_db2_and_bior2_2() {
    for (w, reference) in [(Wavelet::Haar, HAAR), (Wavelet::Db(2), DB2), (Wavelet::Bior(2, 2), BIOR2_2)] {
        let d = dwt2(&matrix(), ROWS, COLS, w).unwrap();
        assert_close(&d.ca, reference[0], "ca");
        assert_close(&d.ch, reference[1], "ch");
        assert_close(&d.cv, reference[2], "cv");
        assert_close(&d.cd, reference[3], "cd");
    }
}

#[test]
fn the_inverse_returns_the_matrix_for_every_wavelet() {
    for w in Wavelet::all() {
        let d = dwt2(&matrix(), ROWS, COLS, w).unwrap();
        assert_close(&idwt2(&d, w).unwrap(), &matrix(), &format!("{w:?} round trip"));
    }
}

#[test]
fn zero_padded_levels_match_pywavelets_wavedec() {
    // x[i] = sin(0.5 i) + 0.3 (i mod 3), 20 points, db2, three levels: wavedec gives
    // [cA3, cD3, cD2, cD1] with lengths 5, 5, 7, 11.
    let x: Vec<f64> = (0..20).map(|i| (0.5 * i as f64).sin() + 0.3 * (i % 3) as f64).collect();
    let d = decompose(&x, Wavelet::Db(2), Extension::ZeroPadded, 3).unwrap();
    assert_close(
        &d.approx,
        &[
            -1.354375223999548e-01,
            1.265977546363670e+00,
            3.901143839794985e-02,
            2.124788660539309e+00,
            9.029876482634366e-02,
        ],
        "cA3",
    );
    assert_close(
        &d.details[2],
        &[
            -5.054597148478793e-01,
            2.243482052994366e+00,
            -1.037619666151524e+00,
            -4.017041952749135e-01,
            -2.419548111274665e-02,
        ],
        "cD3",
    );
    assert_close(
        &d.details[1],
        &[
            -4.929685320793642e-01,
            4.160855598958660e-01,
            1.686760918427782e-02,
            -4.534414261094868e-01,
            3.253225909175850e-01,
            -2.862203076729696e-01,
            -5.009801053917731e-02,
        ],
        "cD2",
    );
    assert_close(
        &d.details[0],
        &[
            -3.764336287035335e-01,
            5.493574405059614e-01,
            2.265695900340475e-02,
            -2.825491816384945e-01,
            3.340634257427536e-01,
            -2.608297178389611e-01,
            -3.735921772369393e-01,
            5.191686216751541e-01,
            3.023880614038310e-02,
            -2.441673838259884e-01,
            -1.037305539942871e-01,
        ],
        "cD1",
    );
}
