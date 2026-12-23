//! Data-driven comparisons with Origin: every fixture in `tests/data/origin/` is run here.
//!
//! The fixtures are made from the case files in `tools/origin-ref/cases/` by `tools/origin-ref/origin_cases.py`
//! (see `tools/origin-ref/README.md`, "Data-driven comparisons"). Each case names a tool, its arguments, the book
//! of input columns, what Origin returned and a tolerance per output. [`run_tool`] maps the tool name to the Argos
//! function and returns its outputs under the same names; adding a case for an existing tool needs no Rust code.
//!
//! All mismatches of all cases are collected and reported together. A mismatch listed under the case's `known`
//! key (with the reason) is reported but does not fail the test; a `known` entry that now matches is reported too,
//! so it can be removed.

use std::collections::BTreeMap;

use argos_calc::*;
use serde_json::Value;

type Outputs = BTreeMap<String, Vec<f64>>;

/// Input columns of one book, by letter. Missing values are NaN.
struct Book(BTreeMap<String, Vec<f64>>);

impl Book {
    fn col(&self, args: &Value, key: &str) -> Result<Vec<f64>, String> {
        let letter = args[key].as_str().ok_or_else(|| format!("argument {key} is not a column letter"))?;
        self.0.get(letter).cloned().ok_or_else(|| format!("the book has no column {letter}"))
    }
    /// A column with the missing values left out, as Origin's tests take it.
    fn present(&self, args: &Value, key: &str) -> Result<Vec<f64>, String> {
        Ok(self.col(args, key)?.into_iter().filter(|v| !v.is_nan()).collect())
    }
    /// A column of factor levels numbered from 1, as indices from 0.
    fn levels(&self, args: &Value, key: &str) -> Result<Vec<usize>, String> {
        self.col(args, key)?
            .iter()
            .map(|&v| if v >= 1.0 { Ok(v as usize - 1) } else { Err(format!("level {v}")) })
            .collect()
    }
}

fn arg_f64(args: &Value, key: &str) -> Result<f64, String> {
    args[key].as_f64().ok_or_else(|| format!("argument {key} is missing or not a number"))
}

fn arg_bool(args: &Value, key: &str) -> Result<bool, String> {
    args[key].as_bool().ok_or_else(|| format!("argument {key} is missing or not true/false"))
}

fn tail(args: &Value) -> Result<Tail, String> {
    match args["tail"].as_str() {
        Some("two") => Ok(Tail::Two),
        Some("upper") => Ok(Tail::Upper),
        Some("lower") => Ok(Tail::Lower),
        other => Err(format!("tail {other:?}")),
    }
}

fn ttest_outputs(r: Option<TTest>) -> Result<Outputs, String> {
    let r = r.ok_or("Argos returned no result")?;
    Ok(BTreeMap::from([
        ("t".into(), vec![r.t]),
        ("df".into(), vec![r.df]),
        ("p".into(), vec![r.p]),
        ("lcl".into(), vec![r.lcl]),
        ("ucl".into(), vec![r.ucl]),
    ]))
}

/// Origin's two-way ANOVA library numbers its means comparisons 1 Tukey, 2 Bonferroni, 3 Sidak, 4 Fisher LSD,
/// 5 Scheffe (measured; see `stats2-ref.c`).
fn origin_method(code: i64) -> Result<MeansComparison, String> {
    use MeansComparison::*;
    [Tukey, Bonferroni, Sidak, FisherLsd, Scheffe].get((code - 1) as usize).copied().ok_or(format!("method {code}"))
}

fn comparison_outputs(out: &mut Outputs, prefix: &str, list: &[Comparison]) {
    let col = |f: &dyn Fn(&Comparison) -> f64| list.iter().map(f).collect::<Vec<_>>();
    out.insert(format!("{prefix}.diff"), col(&|c| c.diff));
    out.insert(format!("{prefix}.se"), col(&|c| c.se));
    out.insert(format!("{prefix}.stat"), col(&|c| c.stat));
    out.insert(format!("{prefix}.p"), col(&|c| c.p));
    out.insert(format!("{prefix}.sig"), col(&|c| f64::from(u8::from(c.significant))));
    out.insert(format!("{prefix}.lcl"), col(&|c| c.lcl));
    out.insert(format!("{prefix}.ucl"), col(&|c| c.ucl));
}

fn two_way_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (a, b, y) = (book.levels(args, "factor_a")?, book.levels(args, "factor_b")?, book.col(args, "y")?);
    let interaction = arg_bool(args, "interaction")?;
    let r = anova_two_way(&a, &b, &y, interaction).map_err(|e| format!("{e:?}"))?;
    let row = |r: &TwoWayRow| vec![r.df, r.sum_sq, r.mean_sq, r.f, r.p];
    let desc = |s: &[SampleStats]| s.iter().flat_map(|s| [s.n as f64, s.mean, s.sd, s.sem]).collect::<Vec<_>>();
    let mut out = BTreeMap::from([
        ("a".into(), row(&r.factor_a)),
        ("b".into(), row(&r.factor_b)),
        ("model".into(), row(&r.model)),
        ("error".into(), row(&r.error)),
        ("total".into(), vec![r.total.df, r.total.sum_sq]),
        ("desc_a".into(), desc(&r.levels_a)),
        ("desc_b".into(), desc(&r.levels_b)),
        ("desc_all".into(), desc(std::slice::from_ref(&r.overall))),
    ]);
    if let Some(ab) = &r.interaction_row {
        out.insert("ab".into(), row(ab));
    }
    let code = args["method"].as_i64().unwrap_or(0);
    if code > 0 {
        let (m, alpha) = (origin_method(code)?, arg_f64(args, "alpha")?);
        comparison_outputs(&mut out, "comp_a", &r.compare_a(m, alpha));
        comparison_outputs(&mut out, "comp_b", &r.compare_b(m, alpha));
        if interaction {
            comparison_outputs(&mut out, "comp_cells", &r.compare_cells(m, alpha));
        }
    }
    Ok(out)
}

/// Every column of the book, in order (the groups of a Kruskal-Wallis test, the variables of a correlation).
fn all_columns(book: &Book) -> Vec<Vec<f64>> {
    book.0.values().cloned().collect()
}

fn mann_whitney_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (x, y) = (book.0.get("A").ok_or("column A")?, book.0.get("B").ok_or("column B")?);
    let exact = arg_bool(args, "exact")?;
    let r = mann_whitney(x, y, tail(args)?, exact).ok_or("Argos returned no result")?;
    // Origin's report: the exact p (or the asymptotic one without the exact test), then with the exact test the
    // asymptotic p in the next cell.
    let (p, p2) = if exact { (r.p_exact.unwrap_or(f64::NAN), r.p_asymptotic) } else { (r.p_asymptotic, f64::NAN) };
    Ok(BTreeMap::from([
        ("sums".into(), vec![r.rank_sum1, r.rank_sum2]),
        ("u".into(), vec![r.u]),
        ("z".into(), vec![r.z]),
        ("p".into(), vec![p]),
        ("p2".into(), vec![p2]),
    ]))
}

/// The four cells of Origin's signed rank report after the counts: T, z, then the exact and the asymptotic p;
/// above 80 differences only the asymptotic p (one cell); with nothing to rank, T, an empty z and one p.
fn signed_rank_outputs(r: &SignedRank) -> Outputs {
    let report = match (r.p_exact, r.z.is_nan()) {
        (pe, true) => vec![r.t_plus, f64::NAN, pe.unwrap_or(r.p_asymptotic), f64::NAN],
        (Some(pe), false) => vec![r.t_plus, r.z, pe, r.p_asymptotic],
        (None, false) => vec![r.t_plus, r.z, r.p_asymptotic, f64::NAN],
    };
    BTreeMap::from([("report".into(), report)])
}

fn kruskal_wallis_outputs(book: &Book) -> Result<Outputs, String> {
    let cols = all_columns(book);
    let groups: Vec<&[f64]> = cols.iter().map(Vec::as_slice).collect();
    let r = kruskal_wallis(&groups).map_err(|e| e.to_string())?;
    Ok(BTreeMap::from([
        ("n".into(), r.groups.iter().map(|g| g.n as f64).collect()),
        ("mean_rank".into(), r.groups.iter().map(|g| g.mean_rank).collect()),
        ("rank_sum".into(), r.groups.iter().map(|g| g.rank_sum).collect()),
        ("chi2".into(), vec![r.chi_square]),
        ("df".into(), vec![r.df]),
        ("p".into(), vec![r.p]),
    ]))
}

fn correlation_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let cols = all_columns(book);
    let cols: Vec<&[f64]> = cols.iter().map(Vec::as_slice).collect();
    let listwise = match args["missing"].as_str() {
        Some("listwise") => true,
        Some("pairwise") | None => false,
        Some(other) => return Err(format!("missing {other:?}")),
    };
    let k = cols.len();
    let mut out = BTreeMap::new();
    for (kind, name) in CorrKind::ALL.into_iter().zip(["pearson", "spearman", "kendall"]) {
        let m = correlation_matrix(&cols, kind, listwise);
        let cells: Vec<Corr> = (0..k * k).map(|ij| m.get(ij / k, ij % k)).collect();
        out.insert(format!("r_{name}"), cells.iter().map(|c| c.r).collect());
        out.insert(format!("p_{name}"), cells.iter().map(|c| c.p).collect());
    }
    Ok(out)
}

/// Origin's sign test report: the counts (first smaller, second smaller, ties), the statistic, Z and p. Without a
/// result (fewer than two pairs) Argos has nothing to show: the three numbers are missing and the counts absent.
fn sign_test_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (a, b) = (book.0.get("A").ok_or("column A")?, book.0.get("B").ok_or("column B")?);
    Ok(match sign_test(a, b, tail(args)?) {
        Some(r) => BTreeMap::from([
            ("counts".into(), vec![r.first_smaller as f64, r.second_smaller as f64, r.ties as f64]),
            ("stat".into(), vec![r.statistic]),
            ("z".into(), vec![r.z.unwrap_or(f64::NAN)]),
            ("p".into(), vec![r.p]),
        ]),
        None => BTreeMap::from([
            ("stat".into(), vec![f64::NAN]),
            ("z".into(), vec![f64::NAN]),
            ("p".into(), vec![f64::NAN]),
        ]),
    })
}

fn ks_two_sample_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let (a, b) = (book.0.get("A").ok_or("column A")?, book.0.get("B").ok_or("column B")?);
    Ok(match ks_two_sample(a, b, tail(args)?) {
        Some(r) => BTreeMap::from([
            ("n".into(), vec![r.n1 as f64, r.n2 as f64]),
            ("d".into(), vec![r.d]),
            ("z".into(), vec![r.z]),
            ("p".into(), vec![r.p]),
        ]),
        None => {
            BTreeMap::from([("d".into(), vec![f64::NAN]), ("z".into(), vec![f64::NAN]), ("p".into(), vec![f64::NAN])])
        }
    })
}

fn median_test_outputs(book: &Book) -> Result<Outputs, String> {
    let cols = all_columns(book);
    let groups: Vec<&[f64]> = cols.iter().map(Vec::as_slice).collect();
    let r = median_test(&groups).ok_or("Argos returned no result")?;
    Ok(BTreeMap::from([
        ("median".into(), vec![r.median]),
        ("chi2".into(), vec![r.chi_square]),
        ("df".into(), vec![r.df]),
        ("p".into(), vec![r.p]),
    ]))
}

fn friedman_outputs(book: &Book) -> Result<Outputs, String> {
    let cols = all_columns(book);
    let groups: Vec<&[f64]> = cols.iter().map(Vec::as_slice).collect();
    let r = friedman(&groups).map_err(|e| format!("{e:?}"))?;
    Ok(BTreeMap::from([
        ("mean_rank".into(), r.groups.iter().map(|g| g.mean_rank).collect()),
        ("rank_sum".into(), r.groups.iter().map(|g| g.rank_sum).collect()),
        ("chi2".into(), vec![r.chi_square]),
        ("df".into(), vec![r.df]),
        ("p".into(), vec![r.p]),
    ]))
}

fn grubbs_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let r = grubbs(book.0.get("A").ok_or("column A")?, arg_f64(args, "alpha")?).map_err(|e| e.to_string())?;
    Ok(BTreeMap::from([
        ("value".into(), vec![r.value]),
        ("index".into(), vec![r.index as f64]),
        ("g".into(), vec![r.g]),
        ("critical".into(), vec![r.critical]),
        ("p".into(), vec![r.p]),
        ("significant".into(), vec![f64::from(u8::from(r.significant))]),
    ]))
}

fn dixon_q_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let r = dixon_q(book.0.get("A").ok_or("column A")?, arg_f64(args, "alpha")?).map_err(|e| e.to_string())?;
    Ok(BTreeMap::from([
        ("value".into(), vec![r.value]),
        ("index".into(), vec![r.index as f64]),
        ("q".into(), vec![r.q]),
        ("critical".into(), vec![r.critical]),
        ("significant".into(), vec![f64::from(u8::from(r.significant))]),
    ]))
}

/// Origin's row statistics columns, row by row: mean, SD, SEM, minimum, maximum, N, sum.
fn row_stats_outputs(book: &Book) -> Result<Outputs, String> {
    let cols = all_columns(book);
    let rows = cols.first().map_or(0, Vec::len);
    let mut flat = Vec::new();
    for r in 0..rows {
        let values: Vec<f64> = cols.iter().map(|c| c[r]).collect();
        let s = row_stats(&values);
        flat.extend([s.mean, s.sd, s.sem, s.min, s.max, s.n, s.sum]);
    }
    Ok(BTreeMap::from([("rows".into(), flat)]))
}

/// One-way ANOVA of the columns of the book (missing values left out): the descriptive statistics (N, mean, SD, SEM
/// per group), the table rows (DF, SS, MS), F, p, R squared, COV, root MSE, grand mean, and with `method` > 0 the
/// pairs in Origin's order (1,2), (1,3), (2,3), (1,4), ... with the means comparison of that method (the library's
/// numbering, see [`origin_method`]).
fn one_way_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let cols: Vec<Vec<f64>> = book.0.values().map(|c| c.iter().copied().filter(|v| !v.is_nan()).collect()).collect();
    let groups: Vec<&[f64]> = cols.iter().map(Vec::as_slice).collect();
    let r = anova_one_way(&groups).map_err(|e| format!("{e:?}"))?;
    let row = |r: &AnovaRow| vec![r.df, r.sum_sq, r.mean_sq];
    let mut out = BTreeMap::from([
        ("groups".into(), r.groups.iter().flat_map(|s| [s.n as f64, s.mean, s.sd, s.sem]).collect()),
        ("model".into(), row(&r.model)),
        ("error".into(), row(&r.error)),
        ("total".into(), vec![r.total.df, r.total.sum_sq]),
        ("f".into(), vec![r.f]),
        ("p".into(), vec![r.p]),
        ("r_squared".into(), vec![r.r_squared]),
        ("cov".into(), vec![r.cov]),
        ("root_mse".into(), vec![r.root_mse]),
        ("grand_mean".into(), vec![r.grand_mean]),
    ]);
    let code = args["method"].as_i64().unwrap_or(0);
    if code > 0 {
        let rows = r.compare(origin_method(code)?, arg_f64(args, "alpha")?);
        let col = |f: &dyn Fn(&Comparison) -> f64| rows.iter().map(f).collect::<Vec<_>>();
        out.insert("pair".into(), col(&|c| (c.j * (c.j - 1) / 2 + c.i) as f64));
        out.insert("diff".into(), col(&|c| c.diff));
        out.insert("se".into(), col(&|c| c.se));
        out.insert("stat".into(), col(&|c| c.stat));
        out.insert("cp".into(), col(&|c| c.p));
        out.insert("sig".into(), col(&|c| f64::from(u8::from(c.significant))));
        out.insert("lcl".into(), col(&|c| c.lcl));
        out.insert("ucl".into(), col(&|c| c.ucl));
    }
    Ok(out)
}

/// Origin's partial correlation report: for each variable `i` the rows r, p, df of its entries in the order of the
/// variables (`r`, `p`, `df` give the matrix row by row). The diagonal has no p in Origin (NaN here).
fn partial_correlation_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let letters = |key: &str| -> Result<Vec<Vec<f64>>, String> {
        args[key]
            .as_array()
            .ok_or(format!("argument {key}"))?
            .iter()
            .map(|l| book.0.get(l.as_str().unwrap_or("")).cloned().ok_or(format!("column {l}")))
            .collect()
    };
    let (vars, controls) = (letters("vars")?, letters("controls")?);
    let vars: Vec<&[f64]> = vars.iter().map(Vec::as_slice).collect();
    let controls: Vec<&[f64]> = controls.iter().map(Vec::as_slice).collect();
    let listwise = args["missing"].as_str() == Some("listwise");
    let one_tailed = args["tail"].as_str() == Some("one");
    let r = partial_correlation(&vars, &controls, listwise, one_tailed).map_err(|e| format!("{e:?}"))?;
    let m = vars.len();
    let all = |f: &dyn Fn(usize, usize) -> f64| (0..m * m).map(|ij| f(ij / m, ij % m)).collect::<Vec<_>>();
    Ok(BTreeMap::from([
        ("r".into(), all(&|i, j| r.r(i, j))),
        ("p".into(), all(&|i, j| r.p(i, j))),
        ("df".into(), all(&|i, j| r.df(i, j) as f64)),
    ]))
}

/// Origin's report of the Holm means comparisons: one row per pair in the order of ascending p. `pair` is Origin's
/// pair number, counting (1,2), (1,3), (2,3), (1,4), ... from 0.
fn holm_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let cols = all_columns(book);
    let groups: Vec<&[f64]> = cols.iter().map(Vec::as_slice).collect();
    let method = match args["method"].as_i64() {
        Some(7) => MeansComparison::HolmBonferroni,
        Some(8) => MeansComparison::HolmSidak,
        other => return Err(format!("Holm method {other:?}")),
    };
    let a = anova_one_way(&groups).map_err(|e| format!("{e:?}"))?;
    let rows = a.compare(method, arg_f64(args, "alpha")?);
    let col = |f: &dyn Fn(&Comparison) -> f64| rows.iter().map(f).collect::<Vec<_>>();
    Ok(BTreeMap::from([
        ("rc".into(), vec![0.0]),
        ("pair".into(), col(&|c| (c.j * (c.j - 1) / 2 + c.i) as f64)),
        ("diff".into(), col(&|c| c.diff)),
        ("se".into(), col(&|c| c.se)),
        ("stat".into(), col(&|c| c.stat)),
        ("p".into(), col(&|c| c.p)),
        ("alpha".into(), col(&|c| c.alpha)),
        ("sig".into(), col(&|c| f64::from(u8::from(c.significant)))),
    ]))
}

/// Power and sample size as Origin's library reports them: `rc` is its return code (0, -151 invalid input,
/// -186 a wanted power below that of the smallest sample, -187 no effect, -204 a wanted power outside (0, 1)),
/// `power` or `size` the values for the numbers in column A, `lowest` the power of the smallest sample (-1 when
/// there is none).
fn power_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let inputs = book.0.get("A").ok_or("column A")?;
    let kind = args["kind"].as_u64().ok_or("kind")?;
    let (a, b, sd, alpha) = (arg_f64(args, "a")?, arg_f64(args, "b")?, arg_f64(args, "sd")?, arg_f64(args, "alpha")?);
    let two_sided = args["tail"].as_u64() == Some(0);
    let test = match kind {
        1 => PowerTest::OneSample,
        2 => PowerTest::TwoSample,
        3 => PowerTest::Paired,
        _ => PowerTest::OneSample,
    };
    let code = |e: &PowerError| match e {
        PowerError::BadInput => -151.0,
        PowerError::NoEffect => -187.0,
        PowerError::BelowLowest { .. } => -186.0,
        PowerError::BadPower => -204.0,
        PowerError::WrongSide | PowerError::TooLarge { .. } => unreachable!("not for the t tests and the ANOVA"),
    };
    let rc_only = |e: PowerError| BTreeMap::from([("rc".into(), vec![code(&e)])]);
    if args["mode"].as_u64() == Some(0) {
        let got = if kind == 4 {
            anova_powers(inputs, a, b, sd, alpha)
        } else {
            t_powers(test, inputs, b - a, sd, alpha, two_sided)
        };
        return Ok(match got {
            Ok(p) => BTreeMap::from([("rc".into(), vec![0.0]), ("power".into(), p)]),
            Err(e) => rc_only(e),
        });
    }
    let got = if kind == 4 {
        anova_sample_sizes(inputs, a, b, sd, alpha)
    } else {
        t_sample_sizes(test, inputs, b - a, sd, alpha, two_sided)
    };
    Ok(match got {
        Ok(s) => BTreeMap::from([
            ("rc".into(), vec![if s.below_lowest.iter().any(|&b| b) { -186.0 } else { 0.0 }]),
            ("size".into(), s.sizes),
            ("lowest".into(), vec![s.lowest.unwrap_or(-1.0)]),
        ]),
        Err(e) => rc_only(e),
    })
}

/// One axis of `twoDBinning` from its option string (`x.min:=0 x.inc:=2 ...`). A number of intervals counts only
/// with `stepby:=1`; `bin:=0` puts the first edge at the centre of a bin.
fn bin_axis(opts: &BTreeMap<&str, &str>, a: char) -> Result<AxisBins, String> {
    let get = |k: &str| opts.get(format!("{a}.{k}").as_str()).copied();
    let num = |k: &str| get(k).map(|v| v.parse::<f64>().map_err(|e| format!("{a}.{k}: {e}"))).transpose();
    let by_count = get("stepby") == Some("1");
    let size = match (num("inc")?, num("intervals")?) {
        (_, Some(n)) if by_count => BinSize::Count(n as usize),
        (Some(w), _) if !by_count => BinSize::Width(w),
        _ => BinSize::Auto,
    };
    Ok(AxisBins {
        min: num("min")?,
        max: num("max")?,
        size,
        centers: get("bin") == Some("0"),
        below: get("border.outleft") == Some("1"),
        above: get("border.outright") == Some("1"),
    })
}

/// Origin's worksheet form of the 2D binning: the X bin ends (read one row past `nx`, so an extra bin shows), the
/// cells of the first `nx` rows and `ny` columns, and the number of columns of the sheet (one more than the Y bins).
fn bin2d_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let opts: BTreeMap<&str, &str> =
        args["opts"].as_str().ok_or("opts")?.split_whitespace().filter_map(|w| w.split_once(":=")).collect();
    let (x, y) = (book.0.get("A").ok_or("column A")?, book.col(args, "ycol")?);
    let stat = opts.get("stats").copied().unwrap_or("count");
    let stat = Bin2dStat::from_code(stat).ok_or(format!("stat {stat}"))?;
    let o = Bin2dOptions { x: bin_axis(&opts, 'x')?, y: bin_axis(&opts, 'y')?, stat };
    let r = bin2d(x, &y, &o).ok_or("Argos returned no result")?;
    let dim = |k: &str| args[k].as_u64().map(|v| v as usize).ok_or(format!("argument {k}"));
    let (nx, ny) = (dim("nx")?, dim("ny")?);
    let labels = (0..=nx).map(|i| if i < r.x.bins.len() { r.x.label(i) } else { f64::NAN }).collect();
    let cells = (0..nx)
        .flat_map(|i| (0..ny).map(move |j| (i, j)))
        .map(|(i, j)| r.cells.get(i).and_then(|row| row.get(j)).copied().unwrap_or(f64::NAN))
        .collect();
    Ok(BTreeMap::from([
        ("ncols".into(), vec![(r.y.bins.len() + 1) as f64]),
        ("labels".into(), labels),
        ("cells".into(), cells),
    ]))
}

static TEXTS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Text outputs (the labels of a frequency table) are compared as numbers: each distinct text gets a code, in
/// Origin's fixture and on Argos's side alike. An output with `"text": true` in its tolerance is shown as text.
fn text_code(s: &str) -> f64 {
    let mut t = TEXTS.lock().unwrap();
    let at = t.iter().position(|x| x == s).unwrap_or_else(|| {
        t.push(s.to_string());
        t.len() - 1
    });
    (at as f64 + 1.0) * 1024.0
}

/// The text behind a code (for the report only).
fn text_of(code: f64) -> String {
    let t = TEXTS.lock().unwrap();
    let at = (code / 1024.0) as usize;
    if at >= 1 && at <= t.len() && at as f64 * 1024.0 == code { format!("{:?}", t[at - 1]) } else { format!("{code}") }
}

/// Origin's discrete frequency sheet: the labels as shown (a number as `{x}`, a missing number `--`), the counts
/// in Origin's order, then by label (Origin's order among equal counts follows no rule we found), the relative
/// frequencies by label and the cumulative frequency where it does not depend on that order: on every row for the
/// value sorts, else at the end of each run of equal counts. `ncols` is the number of columns of the sheet. The
/// data are `args.data` (text, numbers, null) or column A of the book.
fn discfreq_outputs(book: &Book, args: &Value) -> Result<Outputs, String> {
    let values: Vec<Category> = match args["data"].as_array() {
        Some(list) => list
            .iter()
            .map(|v| match v {
                Value::String(s) => Category::Text(s.clone()),
                Value::Null => Category::Missing,
                n => Category::Number(n.as_f64().unwrap_or(f64::NAN)),
            })
            .collect(),
        None => book
            .0
            .get("A")
            .ok_or("column A")?
            .iter()
            .map(|&x| if x.is_nan() { Category::Missing } else { Category::Number(x) })
            .collect(),
    };
    // `cat` (Origin's order of first appearance) is not an Argos sort; as before it is taken as the default, descending counts.
    let sort = DiscSort::from_code(args["sort"].as_str().unwrap_or("cdesc")).unwrap_or(DiscSort::CountDesc);
    let sensitive = args["sensitive"].as_bool().unwrap_or(false);
    let f = discrete_frequency(&values, sensitive, sort);
    let label = |c: &Category| match c {
        Category::Missing => "--".to_string(),
        Category::Number(x) => format!("{x}"),
        Category::Text(s) => s.clone(),
    };
    let scale = if args["percent"].as_bool().unwrap_or(false) { 100.0 } else { 1.0 };
    let (want_count, want_rel, want_cum) = (
        args["freq"].as_bool().unwrap_or(true),
        args["perc"].as_bool().unwrap_or(false),
        args["cumul"].as_bool().unwrap_or(false),
    );
    let labels: Vec<String> = f.rows.iter().map(|r| label(&r.value)).collect();
    let counts: Vec<f64> = f.rows.iter().map(|r| r.count as f64).collect();
    let rel: Vec<f64> = f.relative().iter().map(|x| x * scale).collect();
    let cum: Vec<f64> = f.cumulative().iter().map(|x| x * scale).collect();
    let mut by_label: Vec<usize> = (0..labels.len()).collect();
    by_label.sort_by(|&a, &b| labels[a].cmp(&labels[b]));
    let by_value = matches!(sort, DiscSort::ValueAsc | DiscSort::ValueDesc);
    let mut out = BTreeMap::from([
        ("ncols".into(), vec![(1 + usize::from(want_count) + usize::from(want_rel) + usize::from(want_cum)) as f64]),
        ("label_sorted".into(), by_label.iter().map(|&i| text_code(&labels[i])).collect()),
        ("rel_by_label".into(), by_label.iter().map(|&i| rel[i]).collect()),
    ]);
    if want_count {
        out.insert("count".into(), counts.clone());
        out.insert("count_by_label".into(), by_label.iter().map(|&i| counts[i]).collect());
    }
    if by_value {
        out.insert("label".into(), labels.iter().map(|l| text_code(l)).collect());
    }
    if want_cum {
        let ends = (0..counts.len()).filter(|&i| by_value || i + 1 == counts.len() || counts[i + 1] != counts[i]);
        out.insert("cum".into(), ends.map(|i| cum[i]).collect());
    }
    Ok(out)
}

/// The tool-name table: one entry per Origin function that cases may name.
fn run_tool(tool: &str, book: &Book, args: &Value) -> Result<Outputs, String> {
    match tool {
        "ttest_one" => ttest_outputs(ttest_one(
            &book.present(args, "x")?,
            arg_f64(args, "mean")?,
            tail(args)?,
            arg_f64(args, "alpha")?,
        )),
        "ttest_two" => ttest_outputs(ttest_two(
            &book.present(args, "x")?,
            &book.present(args, "y")?,
            arg_f64(args, "mdiff")?,
            tail(args)?,
            arg_f64(args, "alpha")?,
            arg_bool(args, "equal")?,
        )),
        "ttest_paired" => ttest_outputs(ttest_paired(
            &book.col(args, "x")?,
            &book.col(args, "y")?,
            arg_f64(args, "mdiff")?,
            tail(args)?,
            arg_f64(args, "alpha")?,
        )),
        "anova2" => {
            // The case files keep the two factors and the data in columns A, B, C.
            let mut args = args.clone();
            for (k, v) in [("factor_a", "A"), ("factor_b", "B"), ("y", "C")] {
                args[k] = Value::from(v);
            }
            two_way_outputs(book, &args)
        }
        "mann_whitney" => mann_whitney_outputs(book, args),
        "signrank1" => {
            Ok(signed_rank_outputs(&signed_rank_one(&book.col(args, "x")?, arg_f64(args, "median")?, tail(args)?)))
        }
        "signrank2" => {
            Ok(signed_rank_outputs(&signed_rank_paired(&book.col(args, "x")?, &book.col(args, "y")?, tail(args)?)))
        }
        "kruskal_wallis" => kruskal_wallis_outputs(book),
        "corrcoef" => correlation_outputs(book, args),
        "sign_test" => sign_test_outputs(book, args),
        "ks_two_sample" => ks_two_sample_outputs(book, args),
        "median_test" => median_test_outputs(book),
        "friedman" => friedman_outputs(book),
        "grubbs" => grubbs_outputs(book, args),
        "dixon_q" => dixon_q_outputs(book, args),
        "row_stats" => row_stats_outputs(book),
        "holm" => holm_outputs(book, args),
        "oneway" => one_way_outputs(book, args),
        "pcorr" => partial_correlation_outputs(book, args),
        "power" => power_outputs(book, args),
        "bin2d" => bin2d_outputs(book, args),
        "discfreq" => discfreq_outputs(book, args),
        _ => Err(format!("no entry for tool {tool:?} in run_tool")),
    }
}

/// `|got - want| <= abs + rel * |want|`; NaN only matches NaN (Origin showed nothing).
fn within(got: f64, want: f64, tol: &Value) -> bool {
    if want.is_nan() || got.is_nan() {
        return want.is_nan() && got.is_nan();
    }
    let rel = tol["rel"].as_f64().unwrap_or(0.0);
    let abs = tol["abs"].as_f64().unwrap_or(0.0);
    (got - want).abs() <= abs + rel * want.abs()
}

/// The tolerance of element `i` of an output: an object, or a list used in turn (one per field of a record).
fn tol_for<'a>(tols: &'a Value, name: &str, i: usize) -> &'a Value {
    static DEFAULT: std::sync::LazyLock<Value> =
        std::sync::LazyLock::new(|| serde_json::json!({ "rel": 1e-9, "abs": 1e-12 }));
    let t = tols.get(name).or_else(|| tols.get("*"));
    match t {
        Some(Value::Array(list)) if !list.is_empty() => &list[i % list.len()],
        Some(t @ Value::Object(_)) => t,
        _ => &DEFAULT,
    }
}

fn origin_value(x: &Value) -> f64 {
    match x {
        Value::String(s) => text_code(s),
        other => other.as_f64().unwrap_or(f64::NAN),
    }
}

fn origin_values(v: &Value) -> Vec<f64> {
    match v {
        Value::Array(a) => a.iter().map(origin_value).collect(),
        other => vec![origin_value(other)],
    }
}

#[derive(Default)]
struct Report {
    lines: Vec<String>,
    failures: usize,
    known: usize,
    passed: usize,
}

/// Compares one case; returns the problems (empty = pass) and the known disagreements seen.
fn check_case(case: &Value, books: &BTreeMap<String, Book>) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut bad = Vec::new();
    let mut known_seen = Vec::new();
    let mut notes = Vec::new();
    let origin = &case["origin"];
    let status = origin["status"].as_str().unwrap_or("?");
    let origin_errs = case["origin_expect"].as_str() == Some("error");
    // A case may record that Origin refuses it (`origin_expect: "error"`); then only Argos's `expect` is checked.
    if status != "ok" && !(origin_errs && status == "error") {
        bad.push(format!("Origin status {status}: {}", origin["messages"]));
        return (bad, known_seen, notes);
    }
    if status == "ok" && origin_errs {
        bad.push("Origin was expected to refuse this case but answered".into());
    }
    let Some(book) = case["book"].as_str().and_then(|b| books.get(b)) else {
        bad.push("unknown book".into());
        return (bad, known_seen, notes);
    };
    let tool = case["tool"].as_str().unwrap_or("");
    let got = run_tool(tool, book, &case["args"]);
    if case["expect"].as_str() == Some("error") {
        if let Ok(out) = got {
            bad.push(format!("Argos was expected to refuse this case but returned {} outputs", out.len()));
        } else if status == "ok" {
            notes.push(format!(
                "Origin answers this case and Argos refuses it: {}",
                case["note"].as_str().unwrap_or("(no note)")
            ));
        }
        return (bad, known_seen, notes);
    }
    if status != "ok" {
        return (bad, known_seen, notes);
    }
    let got = match got {
        Ok(g) => g,
        Err(e) => {
            bad.push(format!("Argos: {e}"));
            return (bad, known_seen, notes);
        }
    };
    let known = &case["known"];
    let origin_only: Vec<&str> =
        case["origin_only"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let empty = serde_json::Map::new();
    for (name, want) in origin["outputs"].as_object().unwrap_or(&empty) {
        if origin_only.contains(&name.as_str()) {
            continue;
        }
        let want = origin_values(want);
        let mut problems = Vec::new();
        match got.get(name) {
            None => problems.push(format!("{name}: Origin gave {want:?}, Argos has no such output")),
            // Origin lists the entries with nothing in them where Argos lists none (for example the pairs of a
            // comparison with no error degrees of freedom).
            Some(g) if g.is_empty() && want.iter().all(|w| w.is_nan()) => {}
            Some(g) if g.len() != want.len() => {
                problems.push(format!("{name}: Origin gave {} values, Argos {}", want.len(), g.len()));
            }
            Some(g) => {
                for (i, (&g, &w)) in g.iter().zip(&want).enumerate() {
                    let tol = tol_for(&case["tol"], name, i);
                    if !within(g, w, tol) {
                        let idx = if want.len() > 1 { format!("[{i}]") } else { String::new() };
                        let rel = (g - w).abs() / w.abs().max(f64::MIN_POSITIVE);
                        problems.push(if tol["text"].as_bool() == Some(true) {
                            format!("{name}{idx}: Argos {}, Origin {}", text_of(g), text_of(w))
                        } else {
                            format!(
                                "{name}{idx}: Argos {g:?}, Origin {w:?} (relative difference {rel:.1e}, tolerance {tol})"
                            )
                        });
                    }
                }
            }
        }
        match (known.get(name).and_then(Value::as_str), problems.is_empty()) {
            (Some(why), false) => {
                let more =
                    if problems.len() > 1 { format!(" (and {} more)", problems.len() - 1) } else { String::new() };
                known_seen.push(format!("{}{more}", problems[0]));
                let reason = format!("known: {why}");
                if !notes.contains(&reason) {
                    notes.push(reason);
                }
            }
            (Some(_), true) => notes.push(format!("{name} is listed as a known disagreement but now matches")),
            (None, false) => bad.extend(problems),
            (None, true) => {}
        }
    }
    (bad, known_seen, notes)
}

fn load_books(v: &Value) -> BTreeMap<String, Book> {
    let empty = serde_json::Map::new();
    v.as_object()
        .unwrap_or(&empty)
        .iter()
        .map(|(name, cols)| {
            let cols = cols.as_object().unwrap_or(&empty).iter().map(|(k, v)| (k.clone(), origin_values(v))).collect();
            (name.clone(), Book(cols))
        })
        .collect()
}

#[test]
fn every_origin_case_matches() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/origin");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("tests/data/origin")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no fixtures in {}", dir.display());
    let mut rep = Report::default();
    for path in &files {
        let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let suite = fixture["suite"].as_str().unwrap_or("?");
        let books = load_books(&fixture["books"]);
        for case in fixture["cases"].as_array().into_iter().flatten() {
            let id = format!("{suite}/{}", case["id"].as_str().unwrap_or("?"));
            let (bad, known, notes) = check_case(case, &books);
            let verdict = if !bad.is_empty() {
                rep.failures += 1;
                "FAIL"
            } else if !known.is_empty() {
                rep.known += 1;
                "KNOWN"
            } else {
                rep.passed += 1;
                "PASS"
            };
            rep.lines.push(format!("{verdict:5} {id}"));
            rep.lines.extend(bad.iter().chain(&known).chain(&notes).map(|l| format!("        {l}")));
        }
    }
    let summary = format!("{} passed, {} known disagreements, {} failed", rep.passed, rep.known, rep.failures);
    println!("{}\n{summary}", rep.lines.join("\n"));
    assert!(
        rep.failures == 0,
        "{summary}\n{}",
        rep.lines.iter().filter(|l| !l.starts_with("PASS")).cloned().collect::<Vec<_>>().join("\n")
    );
}
