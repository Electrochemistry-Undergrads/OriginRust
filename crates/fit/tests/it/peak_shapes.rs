//! The 28 functions of Origin's Peak Analyzer as peaks of the multi-peak fit (T800): values against the
//! library functions, properties against mpmath (`tools/peak-shapes-ref.py`), and fits.

use argos_fit::library;
use argos_fit::multipeak::{FitBaseline, MultiPeak, PeakBounds, PeakShape, PeakStart};
use argos_fit::nlsf::{FitOptions, fit};
use argos_fit::peak_properties::{FittedPeak, resolutions};

/// Parameters of a peak near X = 5, then: place and height of the maximum, FWHM, width at 10 % of the height,
/// area, centre of gravity, second, third and fourth central moment, area above 10 % of the height, area
/// from X = 4 to 7, area up to 0.5 above the maximum. NAN: it does not exist.
type Case = (PeakShape, &'static [f64], [f64; 12]);

#[rustfmt::skip]
const CASES: [Case; 25] = [
    (PeakShape::Gauss, &[5.0, 1.4, -3.0], [5.0, -1.7097526302918542, 1.6483740315216646, 3.0043524368050862, -3.0, 5.0, 0.49, 0.0, 0.7203, -2.3907029839644673, -2.763896722530237, -2.2874242139190706]),
    (PeakShape::Lorentz, &[5.0, 1.4, 3.0], [5.0, 1.36418522650196, 1.4, 4.2, 3.0, f64::NAN, f64::NAN, f64::NAN, f64::NAN, 1.8125439107717765, 2.0952988930375436, 2.0922946298662395]),
    (PeakShape::Voigt, &[5.0, 3.0, 1.2, 0.8], [5.0, 1.382208985603067, 1.6839128150378035, 3.7131958604649262, 3.0, f64::NAN, f64::NAN, f64::NAN, f64::NAN, 2.0450553959069153, 2.3297153994285034, 2.1353176772194913]),
    (PeakShape::Asym2Sig, &[5.0, 3.0, 1.5, 0.2, 0.5], [4.822282410719777, 2.453955304357154, 1.742619441616762, 3.1885890926951275, 4.592948263362695, 5.205495629462648, 0.6371881962979694, 0.3822729907087038, 1.6426062499183294, 3.6309474583719634, 4.326575177817321, 2.7801483755385745]),
    (PeakShape::Bigaussian, &[5.0, 3.0, 0.5, 0.9], [5.0, 3.0, 1.6483740315216646, 3.0043524368050862, 5.263919376725101, 5.3191538243211465, 0.508140836421187, 0.15757209224979513, 0.8102129639351952, 4.194822587095026, 5.0894896541647245, 3.306255543125278]),
    (PeakShape::Bwf, &[5.0, 3.0, 0.6, 5.0], [5.12, 3.12, 1.3, 5.85, f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN, 4.191634129414688, 4.770585316818512, f64::NAN]),
    (PeakShape::Cce, &[5.0, 3.0, 0.3, 2.0, 6.0, 0.4, 1.5, 6.5], [5.008770669458907, 3.0219551511120386, 1.3853336237487057, 3.5911310685382243, 5.529475202011642, 5.430537411678512, 0.9162169249394957, 0.8711484187569498, 3.8380133390727593, 4.176175251215865, 5.0130009871748005, 3.431297541338244]),
    (PeakShape::ConsGaussian, &[5.0, 3.0, 0.2, 0.1], [5.0, 1.7097526302918542, 1.6483740315216646, 3.0043524368050862, 3.0, 5.0, 0.49, 0.0, 0.7203, 2.3907029839644673, 2.763896722530237, 2.2874242139190706]),
    (PeakShape::DoniachSunjic, &[5.0, 3.0, 0.6, 0.1], [4.95028258252954, 4.720217028085825, 1.3647154656616534, 5.064690736644489, f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN, 6.446424738070857, 6.8943186290523215, f64::NAN]),
    (PeakShape::Ecs, &[5.0, 3.0, 0.7, 0.3, 0.2], [4.885965254578935, 1.7414954994789584, 1.6991691413507564, 3.07410409848153, 3.15, 4.9, 0.5266666666666666, 0.012, 0.8763333333333333, 2.506155280952876, 2.810112715250242, 2.3643967085359794]),
    (PeakShape::FraserSuzuki, &[5.0, 3.0, 1.5, 0.35], [5.0, 3.0, 1.5308131261597366, 2.923155178100886, 5.006485415552875, 5.303714362487413, 0.553001078467061, 0.38653414223718074, 1.4100980416281024, 3.93163959204233, 4.82958435529651, 3.2965325762238997]),
    (PeakShape::GaussAmp, &[5.0, 0.7, 3.0], [5.0, 3.0, 1.6483740315216646, 3.0043524368050862, 5.263919376725101, 5.0, 0.49, 0.0, 0.7203, 4.194822587095026, 4.849643170997972, 4.013605547479592]),
    (PeakShape::Gaussian, &[5.0, 3.0, 1.4], [5.0, 2.0130798829278245, 1.4, 2.551662020326993, 3.0, 5.0, 0.353460285017796, 0.0, 0.3748025192545848, 2.3907029839644673, 2.8599987010890993, 2.3994841141934726]),
    (PeakShape::GaussianLorenCross, &[5.0, 3.0, 0.8, 0.4], [5.0, 3.0, 2.000853600657454, 3.5806260734962008, 6.371331650847125, 5.0, 0.708521636850896, 0.0, 1.5544493793801153, 5.082725264129098, 5.574635467915915, 4.609531614289619]),
    (PeakShape::GaussMod, &[3.0, 5.0, 0.5, 0.8], [5.455650315047274, 1.5802554589004882, 1.6529323938039233, 3.4953793937608375, 3.0, 5.8, 0.89, 1.024, 4.8339, 2.287019218775547, 2.687545188788005, 1.9211140064306187]),
    (PeakShape::Gcas, &[5.0, 3.0, 0.7, 0.3, 0.2], [4.899601446125539, 1.7709765285565593, 1.8099521490134645, 3.169198666779921, 3.3704561996521187, 4.958839017968691, 0.5489433547260915, -0.017921101099738455, 0.8946248591016139, 2.7061938578839673, 3.029611647252004, 2.418045896673077]),
    (PeakShape::Hvl, &[5.0, 3.0, 0.8, 0.3], [4.501701029000596, 0.9965979419988078, 1.900577938324852, 3.4716934907585237, 2.016702026523478, 4.648195480250237, 0.6591808919468987, 0.11473464978728283, 1.3093198777322246, 1.6068252945922985, 1.5751375583223286, 1.3716040736256663]),
    (PeakShape::InvsPoly, &[5.0, 1.5, 3.0, 0.5, 0.3, 0.2], [5.0, 3.0, 1.5, 2.563359702648129, 4.759562741934591, 5.0, 0.4062428646934379, 0.0, 0.9238879324702002, 3.79516252210453, 4.507801399867165, 3.7659473577211373]),
    (PeakShape::LogNormal, &[5.0, 0.3, 3.0], [4.569655926356141, 0.8346094795908278, 3.2957640781828736, 6.298740363181885, 3.0, 5.230139299543585, 2.5760769854149954, 3.9259900229753515, 30.824427323291367, 2.3552857586318323, 1.9214491842234518, 1.5551742593083886]),
    (PeakShape::PearsonVII, &[5.0, 3.0, 1.4, 4.0], [5.0, 1.898856091748259, 1.4, 2.839403244989417, 3.0, 5.0, 0.517950923772558, 0.0, 1.341365797184231, 2.303943147266291, 2.7637526764720133, 2.3427644093765556]),
    (PeakShape::PsdVoigt1, &[5.0, 3.0, 1.4, 0.3], [5.0, 1.818411486000065, 1.4, 2.7481043266350365, 3.0, f64::NAN, f64::NAN, f64::NAN, f64::NAN, 2.1865908208777474, 2.6305887586736327, 2.307327268895303]),
    (PeakShape::PsdVoigt2, &[5.0, 3.0, 1.2, 0.8, 0.4], [5.0, 2.364085576600849, 1.0480614816747735, 2.2330871471543965, 3.0, f64::NAN, f64::NAN, f64::NAN, f64::NAN, 2.1580724976669887, 2.7344299953788713, 2.448412148034007]),
    (PeakShape::Pulse, &[4.0, 3.0, 0.5, 1.5, 0.9], [4.6541664098250894, 0.9040588259405242, 1.454113387704541, 3.096286141178274, 1.5152508400397955, 5.328653636417298, 0.9360713707399512, 1.5339829379700503, 6.635312851172562, 1.1518211438339048, 1.4190589130654463, 0.8056335291854034]),
    (PeakShape::SchulzFlory, &[5.0, 0.4, 3.0], [5.0, 3.0, 3.3404870612956388, 6.132007090987407, 10.705842914308453, 5.4, 2.16, 1.728, 16.0704, 8.512752597031875, 7.407267755146126, 6.026486797979896]),
    (PeakShape::Weibull3, &[5.0, 3.0, 1.5, 2.3], [5.0, 3.0, 1.5417772592901398, 2.6022994202618523, 4.753435128732919, 5.158405862140719, 0.3754273922164305, 0.10461781205497198, 0.41806812285713657, 3.866097250503671, 4.703853371822693, 3.4329978986983454]),
];

/// Parameter, value and standard error.
const SCIPY_GAUSSMOD: [(&str, f64, f64); 10] = [
    ("y0", 0.4998977376597621, 0.0010968838059552683),
    ("m", 0.01999530410770205, 0.0001313688870052463),
    ("A1", 5.0005970106228865, 0.008963375724539197),
    ("xc1", 5.999961972291915, 0.00209618893052163),
    ("w1", 0.5000258899379508, 0.001506709787572607),
    ("t0__1", 0.8000952569543385, 0.005581115412826905),
    ("A2", 3.0004614367108178, 0.008462850137375733),
    ("xc2", 8.999786280785596, 0.003591438641825437),
    ("w2", 0.5999060125097085, 0.002919892327571644),
    ("t0__2", 0.5004099193622227, 0.005909786658091666),
];

fn close(got: f64, want: f64, tolerance: f64) -> bool {
    if want.is_nan() { got.is_nan() } else { (got - want).abs() <= tolerance * want.abs().max(0.1) }
}

fn measured(shape: PeakShape, p: &[f64]) -> [f64; 12] {
    let peak = FittedPeak::new(shape, p);
    let m = peak.moments();
    [
        peak.center(),
        peak.height(),
        peak.width_at(0.5),
        peak.width_at(0.1),
        peak.area(),
        m.mean,
        m.m2,
        m.m3,
        m.m4,
        peak.area_above(0.1),
        peak.area_between(4.0, 7.0),
        peak.area_to(0.5),
    ]
}

#[test]
fn the_properties_match_mpmath() {
    let mut bad = Vec::new();
    for (shape, p, want) in CASES {
        for (k, (got, want)) in measured(shape, p).into_iter().zip(want).enumerate() {
            if !close(got, want, 2e-10) {
                bad.push(format!("{} number {k}: {got} instead of {want}", shape.name()));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The same peak at 1e6 with a width 1000 times smaller and upside down.
#[test]
fn the_properties_move_and_scale_with_the_peak() {
    let mut seen = 0;
    for (shape, p, want) in CASES {
        // Functions of (x - xc) / w only, whose parameters scale one by one.
        let powers: &[f64] = match shape {
            PeakShape::Gauss | PeakShape::Lorentz => &[0.0, 1.0, 1.0],
            PeakShape::Bigaussian => &[0.0, 0.0, 1.0, 1.0],
            PeakShape::GaussMod => &[1.0, 0.0, 1.0, 1.0],
            PeakShape::Weibull3 | PeakShape::FraserSuzuki => &[0.0, 0.0, 1.0, 0.0],
            PeakShape::Asym2Sig => &[0.0, 0.0, 1.0, 1.0, 1.0],
            PeakShape::Ecs => &[0.0, 1.0, 1.0, 0.0, 0.0],
            _ => continue,
        };
        seen += 1;
        let k = 1e-3f64;
        let q: Vec<f64> = shape
            .params()
            .iter()
            .zip(p)
            .zip(powers)
            .map(|((&(_, role), &v), &e)| match role {
                argos_fit::peak_shapes::Role::Center => 1e6,
                argos_fit::peak_shapes::Role::Amplitude => -v * k.powf(e),
                _ => v * k.powf(e),
            })
            .collect();
        let peak = FittedPeak::new(shape, &q);
        let m = peak.moments();
        assert!(((peak.center() - 1e6) / k - (want[0] - 5.0)).abs() < 1e-6, "{}", shape.name());
        assert!(close(-peak.height(), want[1], 1e-9), "{}", shape.name());
        assert!(close(peak.width_at(0.5) / k, want[2], 1e-9), "{}", shape.name());
        assert!(close(-peak.area() / k, want[4], 1e-9), "{}", shape.name());
        assert!(close(m.m2 / (k * k), want[6], 1e-9), "{}: {}", shape.name(), m.m2);
        assert!(close(m.m4 / k.powi(4), want[8], 1e-9), "{}: {}", shape.name(), m.m4);
    }
    assert_eq!(seen, 8);
}

/// The functions of X itself far from 0, such as on a scale of dates: nearly a Gauss of standard deviation 0.5.
#[test]
fn a_narrow_peak_far_from_zero_keeps_its_digits() {
    let c = 2.46e6;
    for (shape, p) in [
        (PeakShape::SchulzFlory, vec![c, 0.25 / c, 3.0]),
        (PeakShape::LogNormal, vec![c, 0.5 / c, 3.0 * 0.5 * (2.0 * std::f64::consts::PI).sqrt()]),
    ] {
        let peak = FittedPeak::new(shape, &p);
        let (name, m) = (shape.name(), peak.moments());
        assert!((peak.center() - c).abs() < 1e-6 && close(peak.height(), 3.0, 1e-6), "{name}");
        assert!(close(peak.width_at(0.5), 0.5 * (8.0 * 2f64.ln()).sqrt(), 1e-6), "{name}: {}", peak.width_at(0.5));
        assert!(close(peak.area(), 1.5 * (2.0 * std::f64::consts::PI).sqrt(), 1e-6), "{name}: {}", peak.area());
        assert!(close(peak.area_between(c, c + 9.0), 0.5 * peak.area(), 1e-6), "{name}");
        assert!(close(m.m2, 0.25, 1e-6) && m.skew().abs() < 1e-5, "{name}: {m:?}");
    }
}

/// The Rust formulas are the library's (Origin's published ones).
#[test]
fn the_values_are_those_of_the_library_functions() {
    let mut compared = 0;
    let more: [(PeakShape, &[f64]); 3] = [
        (PeakShape::Sine, &[4.0, 2.5, 3.0]),
        (PeakShape::SineSqr, &[4.0, 2.5, 3.0]),
        (PeakShape::SineDamp, &[4.0, 2.5, 6.0, 3.0]),
    ];
    for (shape, p) in CASES.iter().map(|c| (c.0, c.1)).chain(more) {
        // FraserSuzuki has no formula in the library yet; mpmath checks it above.
        let Some(f) = library::get(shape.name()) else { continue };
        let names: Vec<&str> = shape.params().iter().map(|q| q.0).collect();
        let want: Vec<&str> = f.params.iter().map(|q| q.name.as_str()).filter(|n| *n != "y0").collect();
        assert_eq!(names, want, "{}", shape.name());
        let full: Vec<f64> =
            f.params.iter().map(|q| names.iter().position(|n| *n == q.name).map_or(0.0, |k| p[k])).collect();
        for k in 1..=160 {
            let x = 4.0 + f64::from(k) * 0.02;
            let (a, b) = (shape.eval(p, x), f.eval(&full, x));
            assert!((a - b).abs() < 1e-12, "{} at {x}: {a} and {b}", shape.name());
        }
        compared += 1;
    }
    assert!(compared >= 27, "{compared}");
}

#[test]
fn there_are_28_functions_and_their_names_load() {
    for shape in PeakShape::ALL {
        let json = serde_json::to_string(&shape).unwrap();
        assert_eq!(json, format!("\"{}\"", shape.name()));
        assert_eq!(serde_json::from_str::<PeakShape>(&json).unwrap(), shape);
        assert_eq!(PeakShape::from_name(&shape.name().to_lowercase()), Some(shape));
    }
    assert_eq!(PeakShape::from_name("gaussian-lorencross"), Some(PeakShape::GaussianLorenCross));
    assert_eq!(PeakShape::from_name("nothing"), None);
    let mut names: Vec<&str> = PeakShape::ALL.iter().map(|s| s.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 28);
}

/// Noise that is the same on every machine: the sum of 12 uniform numbers less 6.
fn noise(n: usize, size: f64) -> Vec<f64> {
    let mut state = 20_261_223_u64;
    let mut uniform = || {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..n).map(|_| size * ((0..12).map(|_| uniform()).sum::<f64>() - 6.0)).collect()
}

/// Three peaks of `shape` near X = 6, 15 and 24 with different parameters.
fn three(shape: PeakShape) -> Vec<Vec<f64>> {
    let at = [(6.0, 1.0, 1.0), (15.0, 1.4, 0.6), (24.0, 0.8, 1.7)];
    at.iter()
        .map(|&(c, w, h)| match shape {
            PeakShape::Gauss | PeakShape::Lorentz | PeakShape::LogNormal | PeakShape::SchulzFlory => match shape {
                PeakShape::LogNormal => vec![c, 0.12 * w, 9.0 * h],
                PeakShape::SchulzFlory => vec![c, 0.1 * w, 3.0 * h],
                _ => vec![c, 1.4 * w, 5.0 * h],
            },
            PeakShape::GaussAmp => vec![c, 0.7 * w, 3.0 * h],
            PeakShape::Voigt => vec![c, 5.0 * h, w, 0.7 * w],
            PeakShape::Asym2Sig => vec![c, 3.0 * h, 1.5 * w, 0.2, 0.4 * w],
            PeakShape::Bigaussian => vec![c, 3.0 * h, 0.5 * w, 0.9 * w],
            PeakShape::Bwf => vec![c, 3.0 * h, 0.5 * w, 6.0 / w],
            PeakShape::Cce => vec![c, 3.0 * h, 0.2 * w, 2.5, c + 2.0, 0.3, 1.5, c + 2.5],
            PeakShape::ConsGaussian => vec![c, 3.0 * h, 0.3, 0.04],
            PeakShape::DoniachSunjic => vec![c, 1.5 * h, 0.4 * w, 0.1 * w],
            PeakShape::Ecs | PeakShape::Gcas => vec![c, 5.0 * h, 0.7 * w, 0.4, 0.3],
            PeakShape::FraserSuzuki => vec![c, 3.0 * h, 1.5 * w, 0.4 - 0.2 * w],
            PeakShape::Gaussian => vec![c, 5.0 * h, 1.4 * w],
            PeakShape::GaussianLorenCross => vec![c, 3.0 * h, 0.7 * w, 0.4 * w],
            PeakShape::GaussMod => vec![5.0 * h, c, 0.5 * w, 0.8],
            PeakShape::Hvl => vec![c, 5.0 * h, 0.8 * w, 3.0 * 0.64 * w * w / c],
            PeakShape::InvsPoly => vec![c, 1.6 * w, 3.0 * h, 0.6, 0.25, 0.15],
            PeakShape::PearsonVII => vec![c, 5.0 * h, 1.4 * w, 2.0 + w],
            PeakShape::PsdVoigt1 => vec![c, 5.0 * h, 1.4 * w, 0.3 * w],
            PeakShape::PsdVoigt2 => vec![c, 5.0 * h, 1.5 * w, 0.9 * w, 0.4],
            PeakShape::Pulse => vec![c, 8.0 * h, 0.5 * w, 1.5, 0.9],
            PeakShape::Weibull3 => vec![c, 3.0 * h, 1.5 * w, 1.5 + w],
            PeakShape::Sine | PeakShape::SineDamp | PeakShape::SineSqr => unreachable!("fitted on their own"),
        })
        .collect()
}

fn data(shape: PeakShape, truth: &[Vec<f64>]) -> (Vec<f64>, Vec<f64>) {
    let x: Vec<f64> = (1..=600).map(|i| f64::from(i) * 0.05).collect();
    let y = x
        .iter()
        .zip(noise(600, 0.004))
        .map(|(&x, e)| 0.5 + 0.02 * x + truth.iter().map(|p| shape.eval(p, x)).sum::<f64>() + e)
        .collect();
    (x, y)
}

/// The place, FWHM and height a peak search would report, a little off, and the half widths.
fn found(shape: PeakShape, p: &[f64]) -> (PeakStart, (f64, f64)) {
    let peak = FittedPeak::new(shape, p);
    let half = |dir: f64| {
        let mut d = 0.0;
        while shape.eval(p, peak.center() + dir * d) > peak.height() / 2.0 {
            d += 0.01;
        }
        d
    };
    let start =
        PeakStart { center: peak.center() + 0.04, fwhm: 1.05 * peak.width_at(0.5), height: 0.97 * peak.height() };
    (start, (half(-1.0), half(1.0)))
}

#[test]
fn every_function_finds_three_noisy_peaks_again() {
    let mut bad = Vec::new();
    for shape in PeakShape::ALL {
        if shape.is_periodic() {
            continue;
        }
        let truth = three(shape);
        let (x, y) = data(shape, &truth);
        let (starts, halves): (Vec<_>, Vec<_>) = truth.iter().map(|p| found(shape, p)).unzip();
        let m = MultiPeak::new(&[shape], FitBaseline::Linear, &starts, &halves, None).unwrap();
        let f = m.func.clone().with_initial("y0", 0.45).with_initial("m", 0.0);
        let r = match fit(&f, &x, &y, &FitOptions::default()) {
            Ok(r) => r,
            Err(e) => {
                bad.push(format!("{}: {e}", shape.name()));
                continue;
            }
        };
        let values: Vec<f64> = r.params.iter().map(|p| p.value).collect();
        // CCE has a corner in its tail, where a fit can stop a little before the best place.
        let limit = if shape == PeakShape::Cce { 1.5 } else { 1.1 } * 0.004f64.powi(2);
        if r.stats.reduced_chi_sqr.is_nan() || r.stats.reduced_chi_sqr > limit {
            bad.push(format!("{}: reduced chi-square {:e}", shape.name(), r.stats.reduced_chi_sqr));
        }
        for (k, p) in truth.iter().enumerate() {
            let (got, want) = (FittedPeak::new(shape, &m.params_of(k, &values)), FittedPeak::new(shape, p));
            if (got.center() - want.center()).abs() > 0.02
                || (got.height() / want.height() - 1.0).abs() > 0.02
                || (got.width_at(0.5) / want.width_at(0.5) - 1.0).abs() > 0.03
            {
                bad.push(format!("{} peak {k}: {:?} for {p:?}", shape.name(), m.params_of(k, &values)));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// A skewed function whose two sides at half height hardly differ still finds the way it leans.
#[test]
fn a_negative_skew_is_found_too() {
    for (shape, p) in [
        (PeakShape::Ecs, vec![12.0, 5.0, 0.7, -0.4, 0.2]),
        (PeakShape::FraserSuzuki, vec![12.0, 3.0, 1.5, -0.4]),
        (PeakShape::Bwf, vec![12.0, 3.0, 0.5, -3.0]),
    ] {
        let (x, y) = data(shape, std::slice::from_ref(&p));
        let (start, halves) = found(shape, &p);
        let m = MultiPeak::new(&[shape], FitBaseline::Linear, &[start], &[halves], None).unwrap();
        let r = fit(&m.func.clone().with_initial("y0", 0.5).with_initial("m", 0.0), &x, &y, &FitOptions::default());
        let r = r.unwrap();
        for (got, want) in r.params[2..].iter().zip(&p) {
            assert!(
                (got.value - want).abs() < 0.03 * want.abs().max(1.0),
                "{} {}: {}",
                shape.name(),
                got.name,
                got.value
            );
        }
    }
}

/// The sines repeat for ever: one curve, no area, width at half height or moments of a whole.
#[test]
fn a_damped_sine_is_fitted_and_has_no_area() {
    let shape = PeakShape::SineDamp;
    let p = vec![2.0, 6.0, 20.0, 3.0];
    let (x, y) = data(shape, std::slice::from_ref(&p));
    let (start, halves) = found(shape, &p);
    let m = MultiPeak::new(&[shape], FitBaseline::Linear, &[start], &[halves], None).unwrap();
    let f = m.func.clone().with_initial("y0", 0.5).with_initial("m", 0.0);
    let r = fit(&f, &x, &y, &FitOptions::default()).unwrap();
    assert!(r.stats.reduced_chi_sqr < 1.1 * 0.004f64.powi(2), "{}", r.stats.reduced_chi_sqr);
    let peak = FittedPeak::new(shape, &p);
    assert!(peak.area().is_nan() && peak.moments().mean.is_nan() && peak.area_to(0.0).is_nan());
    // Its area between two X is that of the formula: int e^(-x/t) sin(k (x - c)) dx in closed form.
    let (k, t) = (std::f64::consts::PI / 6.0, 20.0f64);
    let g =
        |x: f64| -(-x / t).exp() * ((k * (x - 2.0)).sin() / t + k * (k * (x - 2.0)).cos()) / (k * k + 1.0 / (t * t));
    assert!((peak.area_between(3.0, 28.0) - 3.0 * (g(28.0) - g(3.0))).abs() < 1e-10);
}

/// Fits of GaussMod peaks to the numbers of scipy's curve_fit (`tools/peak-shapes-fit-ref.py`).
#[test]
fn an_exponentially_modified_gauss_fit_matches_scipy() {
    let shape = PeakShape::GaussMod;
    let truth = [vec![5.0, 6.0, 0.5, 0.8], vec![3.0, 9.0, 0.6, 0.5]];
    let x: Vec<f64> = (0..300).map(|i| f64::from(i) * 0.05).collect();
    let y: Vec<f64> = x
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let ripple = 0.01 * (37.0 * i as f64).sin() + 0.007 * (91.0 * i as f64).cos();
            0.5 + 0.02 * x + truth.iter().map(|p| shape.eval(p, x)).sum::<f64>() + ripple
        })
        .collect();
    let (starts, halves): (Vec<_>, Vec<_>) = truth.iter().map(|p| found(shape, p)).unzip();
    let m = MultiPeak::new(&[shape], FitBaseline::Linear, &starts, &halves, None).unwrap();
    let f = m.func.clone().with_initial("y0", 0.5).with_initial("m", 0.0);
    let r = fit(&f, &x, &y, &FitOptions { tolerance: 1e-14, ..FitOptions::default() }).unwrap();
    for (p, (name, value, error)) in r.params.iter().zip(SCIPY_GAUSSMOD) {
        assert_eq!(p.name, name);
        assert!((p.value - value).abs() < 1e-5 * value.abs(), "{name}: {} instead of {value}", p.value);
        assert!((p.std_error / error - 1.0).abs() < 1e-3, "{name}: {} instead of {error}", p.std_error);
    }
}

/// The areas inside and outside of the data make up the whole area.
#[test]
fn the_area_in_a_range_and_the_tails_make_the_whole() {
    for (shape, p, _) in CASES {
        let peak = FittedPeak::new(shape, p);
        let (below, above) = (peak.area_to(4.5 - peak.center()), peak.area_to(6.0 - peak.center()));
        if peak.area().is_nan() {
            assert!(below.is_nan(), "{}", shape.name());
            continue;
        }
        assert!(close(above - below, peak.area_between(4.5, 6.0), 1e-11), "{}", shape.name());
        assert!(close(peak.area_above(0.0), peak.area(), 1e-15), "{}", shape.name());
    }
    // The whole: far enough out nothing is left.
    let peak = FittedPeak::new(PeakShape::GaussMod, &[3.0, 5.0, 0.5, 0.8]);
    let whole = peak.area_between(-100.0, 100.0);
    assert!(close(whole, 3.0, 1e-10), "{whole}");
}

/// PearsonVII: a moment exists only where its tails fall fast enough (Origin leaves the centre of gravity
/// blank for m at 1 or below).
#[test]
fn moments_that_diverge_are_missing() {
    let at = |m: f64| FittedPeak::new(PeakShape::PearsonVII, &[5.0, 3.0, 1.4, m]).moments();
    assert!(at(0.9).area == 3.0 && at(0.9).mean.is_nan());
    assert!(at(1.2).mean == 5.0 && at(1.2).m2.is_nan() && at(1.2).skew().is_nan());
    assert!(at(1.8).m2 > 0.0 && at(1.8).m3.is_nan());
    assert!(at(2.2).skew() == 0.0 && at(2.2).excess().is_nan());
    assert!(at(3.0).excess() > 0.0);
    // Gauss: skewness and excess 0; GaussMod with w = t0: 2 / 2^1.5 and 6 / 4.
    let gauss = FittedPeak::new(PeakShape::Gauss, &[5.0, 1.4, 3.0]).moments();
    assert_eq!(gauss.skew(), 0.0);
    assert!(gauss.excess().abs() < 1e-15);
    let gmod = FittedPeak::new(PeakShape::GaussMod, &[3.0, 5.0, 0.5, 0.5]).moments();
    assert!((gmod.skew() - 0.5f64.sqrt()).abs() < 1e-14 && (gmod.excess() - 1.5).abs() < 1e-14);
}

#[test]
fn resolution_uses_the_tangent_base_width() {
    // 4 standard deviations of a Gauss; 2 sqrt(3) half widths of a Lorentz.
    let gauss = FittedPeak::new(PeakShape::Gauss, &[5.0, 1.4, -3.0]).base_width();
    assert!((gauss - 2.8).abs() < 1e-9, "{gauss}");
    let lorentz = FittedPeak::new(PeakShape::Lorentz, &[5.0, 1.4, 3.0]).base_width();
    assert!((lorentz - 1.4 * 3f64.sqrt()).abs() < 1e-9, "{lorentz}");
    let r = resolutions(&[(8.0, 2.0), (5.0, 2.8), (12.0, 1.0)]);
    assert!((r[1] - 3.0 / 2.4).abs() < 1e-15 && (r[0] - 4.0 / 1.5).abs() < 1e-15 && r[2].is_nan(), "{r:?}");
}

/// A rise far shorter than the decay (a fit gives that whenever the rise falls between two data points): the
/// slope just behind the maximum is that of the decay, not of the rise.
#[test]
fn the_base_width_of_a_peak_with_a_very_sharp_rise() {
    // tools/peak-base-width-ref.py (mpmath).
    for (w, want) in [(2e-5, 2.0001666400857), (0.0006, 2.0043607056828), (0.0067, 2.0427165681016)] {
        for (sign, xc) in [(1.0, 5.0), (-1.0, 5.0), (1.0, 4000.0)] {
            let got = FittedPeak::new(PeakShape::GaussMod, &[sign * 3.0, xc, w, 2.0]).base_width();
            assert!(close(got, want, 1e-6), "w = {w}, xc = {xc}: {got} instead of {want}");
        }
    }
    // Pulse with P = 1 is exp(-u / t2) - exp(-u / a), 1/a = 1/t1 + 1/t2: steepest at the start and at
    // 2 a t2 / (t2 - a) ln(t2 / a).
    for t1 in [2e-4f64, 2e-6] {
        let (t2, a) = (2.0f64, 1.0 / (1.0 / t1 + 0.5));
        let u = 2.0 * a * t2 / (t2 - a) * (t2 / a).ln();
        let (f, slope) = ((-u / t2).exp() - (-u / a).exp(), (-u / t2).exp() / t2 - (-u / a).exp() / a);
        let want = u + f / slope;
        let got = FittedPeak::new(PeakShape::Pulse, &[5.0, 3.0, t1, 1.0, t2]).base_width();
        assert!(close(got, want, 1e-6), "t1 = {t1}: {got} instead of {want}");
    }
    // GCAS is steepest at a corner here, where its slope jumps (the same script).
    let got = FittedPeak::new(PeakShape::Gcas, &[5.0, 3.0, 1.0, 0.1, 0.6]).base_width();
    assert!(close(got, 4.545967045298, 1e-4), "{got}");
    // A function of X itself at a large X has fewer digits.
    let p = [2.46e6, 0.8 / 2.46e6, 3.0];
    let got = FittedPeak::new(PeakShape::LogNormal, &p).base_width();
    assert!(close(got, 3.2, 1e-4), "{got}");
}

#[test]
fn preset_bounds_hold_the_peak_near_its_start() {
    let start = [PeakStart { center: 10.0, fwhm: 2.0, height: -4.0 }];
    let limits = |shape: PeakShape, b: PeakBounds| -> Vec<(String, Option<f64>, Option<f64>)> {
        let m = MultiPeak::new(&[shape], FitBaseline::Constant, &start, &[], Some(&b)).unwrap();
        m.func.params.iter().map(|p| (p.name.clone(), p.lower, p.upper)).collect()
    };
    let by = PeakBounds { center: Some((0.5, 1.0)), amplitude: Some((1.0, 2.0)), ..PeakBounds::default() };
    let l = limits(PeakShape::GaussAmp, by);
    assert_eq!(l[1], ("xc1".into(), Some(9.5), Some(11.0)));
    assert_eq!(l[3], ("A1".into(), Some(-5.0), Some(-2.0)));
    assert_eq!(l[2].2, None, "the width is free");
    // By percentage, of the size of the start; a width keeps its positive lower bound.
    let by = PeakBounds { percent: true, width: Some((200.0, 50.0)), amplitude: Some((25.0, 50.0)), center: None };
    let l = limits(PeakShape::GaussAmp, by);
    let w = 2.0 / (8.0 * std::f64::consts::LN_2).sqrt();
    assert!(l[2].1.unwrap() > 0.0 && (l[2].2.unwrap() - 1.5 * w).abs() < 1e-12, "{:?} {w}", l[2]);
    assert_eq!((l[3].1, l[3].2), (Some(-5.0), Some(-2.0)));
    // Data centred at 12: the fit stops at the bound.
    let x: Vec<f64> = (0..200).map(|i| f64::from(i) * 0.1).collect();
    let y: Vec<f64> = x.iter().map(|&x| PeakShape::Gauss.eval(&[12.0, 2.0, 5.0], x)).collect();
    let start = [PeakStart { center: 11.0, fwhm: 2.4, height: 1.9 }];
    let by = PeakBounds { center: Some((0.5, 0.5)), ..PeakBounds::default() };
    let m = MultiPeak::new(&[PeakShape::Gauss], FitBaseline::Constant, &start, &[], Some(&by)).unwrap();
    let r = fit(&m.func.with_initial("y0", 0.0), &x, &y, &FitOptions::default()).unwrap();
    assert!((r.param("xc1").unwrap().value - 11.5).abs() < 1e-9, "{}", r.param("xc1").unwrap().value);
}

#[test]
fn peaks_a_function_cannot_describe_are_refused() {
    let new = |shape: PeakShape, center: f64, height: f64, b: Option<&PeakBounds>| {
        MultiPeak::new(&[shape], FitBaseline::Constant, &[PeakStart { center, fwhm: 1.0, height }], &[], b).err()
    };
    assert!(new(PeakShape::PearsonVII, 5.0, -1.0, None).unwrap().contains("cannot be negative"));
    assert!(new(PeakShape::LogNormal, -5.0, 1.0, None).unwrap().contains("above 0"));
    assert!(new(PeakShape::GaussMod, -5.0, -1.0, None).is_none());
    let b = PeakBounds { center: Some((-1.0, 1.0)), ..PeakBounds::default() };
    assert!(new(PeakShape::Gauss, 5.0, 1.0, Some(&b)).unwrap().contains("0 or more"));
    let b = PeakBounds { width: Some((1.0, 1.0)), ..PeakBounds::default() };
    assert!(new(PeakShape::ConsGaussian, 5.0, 1.0, Some(&b)).unwrap().contains("share"));
}
