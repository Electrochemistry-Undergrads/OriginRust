//! The two-way repeated measures ANOVA with one between-subjects factor (the mixed design), and the means
//! comparisons of both two-way designs. See `docs/spec/statistics.md`, section 26.

use super::rmanova::{descriptive_block, flags_and_alphas, mauchly_block, multivariate_block, verdict};
use super::statistics::{Output, label_column, num, number_column};
use super::*;
use calc::{RmTerm, RmVaries};

/// What the reading of the four columns found, when one factor is not repeated.
pub(super) struct Design {
    /// Which of the two factors is the between-subjects one.
    pub between: RmTerm,
    pub names: Vec<String>,
    /// The levels of A and of B, in the order they appear.
    pub levels: Vec<Vec<String>>,
    pub subjects: Vec<String>,
    /// (subject, level of A, level of B, value) of every row that names a cell; the value may be missing.
    pub entries: Vec<(usize, usize, usize, f64)>,
    pub left_out: usize,
}

/// The comparisons of one method over one factor, or over one factor within the levels of the other.
pub(super) struct Block {
    method: MeansComparison,
    title: String,
    /// Label, position in its own list, degrees of freedom, pair, significance flag and alpha of every row.
    rows: Vec<(String, usize, f64, calc::Comparison, f64, f64)>,
}

impl Block {
    pub(super) fn new(
        method: MeansComparison,
        title: String,
        df: f64,
        list: Vec<calc::Comparison>,
        label: impl Fn(&calc::Comparison) -> String,
    ) -> Self {
        let mut block = Block { method, title, rows: Vec::new() };
        block.add(df, list, label);
        block
    }

    fn add(&mut self, df: f64, list: Vec<calc::Comparison>, label: impl Fn(&calc::Comparison) -> String) {
        let (flags, alphas) = flags_and_alphas(&list, self.method.is_holm());
        for (i, ((c, flag), alpha)) in list.into_iter().zip(flags).zip(alphas).enumerate() {
            self.rows.push((label(&c), i, df, c, flag, alpha));
        }
    }
}

/// The blocks of the comparisons of one factor within each level of the other, as the spec asks. `compare` takes
/// which factor's levels vary and the level held, in the sense of the columns: (factor that varies, level of the
/// other factor, method) and gives degrees of freedom and pairs.
pub(super) fn cell_blocks(
    spec: &RmAnovaSpec,
    names: &[String],
    levels: &[Vec<String>],
    compare: impl Fn(RmTerm, usize, MeansComparison) -> (f64, Vec<calc::Comparison>),
) -> Vec<Block> {
    let directions: &[(usize, usize)] = match spec.cell_comparison {
        RmCellComparison::BWithinA => &[(1, 0)],
        RmCellComparison::AWithinB => &[(0, 1)],
        RmCellComparison::Both => &[(1, 0), (0, 1)],
    };
    let mut blocks = Vec::new();
    for &(varies, held) in directions {
        let term = if varies == 0 { RmTerm::A } else { RmTerm::B };
        for &method in &spec.comparisons {
            let title = format!("{} within {}", names[varies], names[held]);
            let mut block = Block { method, title, rows: Vec::new() };
            for (at, level) in levels[held].iter().enumerate() {
                let (df, list) = compare(term, at, method);
                block.add(df, list, |c| {
                    format!("{} = {level}: {} - {}", names[held], levels[varies][c.i], levels[varies][c.j])
                });
            }
            blocks.push(block);
        }
    }
    blocks
}

/// The comparison blocks, in the columns of the printed tables of Origin.
pub(super) fn write_comparisons(
    spec: &RmAnovaSpec,
    blocks: Vec<Block>,
    on_sheet: &mut Vec<SheetColumn>,
    notes: &mut Vec<String>,
) {
    let pct = num(100.0 * (1.0 - spec.comparison_alpha));
    for block in blocks {
        if block.rows.is_empty() {
            continue;
        }
        let method = block.method;
        let col = |f: &dyn Fn(&(String, usize, f64, calc::Comparison, f64, f64)) -> f64| {
            block.rows.iter().map(f).collect::<Vec<f64>>()
        };
        on_sheet.push(label_column(
            &format!("{} comparison: {}", method.label(), block.title),
            block.rows.iter().map(|r| r.0.clone()).collect(),
        ));
        on_sheet.push(number_column("Index", "", col(&|r| r.1 as f64)));
        on_sheet.push(number_column("Mean Difference", "", col(&|r| r.3.diff)));
        on_sheet.push(number_column("Std. Error", "", col(&|r| r.3.se)));
        on_sheet.push(number_column("DF", "", col(&|r| r.2)));
        let stat = if method == MeansComparison::Tukey { "q Value" } else { "|t| Value" };
        on_sheet.push(number_column(stat, "", col(&|r| r.3.stat)));
        on_sheet.push(number_column("Prob", "", col(&|r| r.3.p)));
        on_sheet.push(number_column("Alpha", "", col(&|r| r.5)));
        on_sheet.push(number_column("Sig Flag", "", col(&|r| r.4)));
        if !method.is_holm() {
            on_sheet.push(number_column(&format!("{pct}% LCL"), "", col(&|r| r.3.lcl)));
            on_sheet.push(number_column(&format!("{pct}% UCL"), "", col(&|r| r.3.ucl)));
        }
        notes.push(format!(
            "{} means comparison, {}, at the {} level: {} of {} pairs significant.",
            method.label(),
            block.title,
            num(spec.comparison_alpha),
            block.rows.iter().filter(|r| r.3.significant).count(),
            block.rows.len()
        ));
    }
}

pub(super) fn mixed(spec: &RmAnovaSpec, design: Design) -> Result<Output, AnalysisError> {
    let Design { between, names, levels, subjects, entries, left_out } = design;
    // `g` is the between factor and `w` the repeated one, as indexes into `names` and `levels`.
    let (g, w) = if between == RmTerm::A { (0, 1) } else { (1, 0) };
    let within_count = levels[w].len();
    let mut group: Vec<Option<usize>> = vec![None; subjects.len()];
    let mut grid: Vec<Vec<Option<f64>>> = vec![vec![None; within_count]; subjects.len()];
    for &(s, a, b, v) in &entries {
        let at = [a, b];
        if group[s].is_some_and(|old| old != at[g]) {
            return Err(AnalysisError::BadOption(format!(
                "subject {} has rows in two levels of {}, which is not repeated; give every subject its own name",
                subjects[s], names[g]
            )));
        }
        group[s] = Some(at[g]);
        if grid[s][at[w]].replace(v).is_some() {
            return Err(AnalysisError::BadOption(format!(
                "subject {} has more than one row in the same cell; a repeated measures ANOVA needs exactly one",
                subjects[s]
            )));
        }
    }
    let kept: Vec<usize> =
        (0..subjects.len()).filter(|&s| grid[s].iter().all(|v| v.is_some_and(|v| !v.is_nan()))).collect();
    let dropped = subjects.len() - kept.len();
    // The groups that still have a subject.
    let groups: Vec<usize> = (0..levels[g].len()).filter(|&l| kept.iter().any(|&s| group[s] == Some(l))).collect();
    if groups.len() < 2 {
        return Err(AnalysisError::BadOption(format!(
            "fewer than two levels of {} have a subject with a number in every level of {}",
            names[g], names[w]
        )));
    }
    let data: Vec<Vec<f64>> = kept.iter().map(|&s| grid[s].iter().map(|v| v.unwrap_or(f64::NAN)).collect()).collect();
    let of: Vec<usize> = kept.iter().map(|&s| groups.iter().position(|&l| group[s] == Some(l)).unwrap_or(0)).collect();
    let r = calc::rm_anova_mixed(&data, &of, spec.interaction).map_err(|e| {
        AnalysisError::BadOption(match e {
            calc::RmError::TooFewSubjects => {
                format!("a level of {} needs at least two subjects, or there is no error to test against", names[g])
            }
            e => e.to_string(),
        })
    })?;
    // The levels as the report numbers them: all of the repeated factor, those of the other one that have subjects.
    let mut levels = levels;
    let lost = levels[g].len() - groups.len();
    levels[g] = groups.iter().map(|&l| levels[g][l].clone()).collect();

    let ab = format!("{}*{}", names[0], names[1]);
    let effect_name = |t: RmTerm| if t == RmTerm::B { names[w].clone() } else { ab.clone() };
    let effects: Vec<(String, &calc::RmEffect)> = r.effects.iter().map(|e| (effect_name(e.term), e)).collect();
    let mut on_sheet = multivariate_block(&effects);
    // Sphericity is that of the one within-subjects error.
    on_sheet.extend(mauchly_block(&effects[..1]));

    let mut table = ResultTable::new(&["DF", "Sum of Squares", "Mean Square", "F Value", "Prob>F"]);
    let values = |b: &calc::RmBetween| vec![b.df, b.ss, b.mean_sq, b.f, b.p];
    let between_rows =
        [("Intercept".to_string(), &r.intercept), (names[g].clone(), &r.factor), ("Error".to_string(), &r.error)];
    for (name, row) in &between_rows {
        table.push_row(name.clone(), values(row), vec![String::new(); 5]);
    }
    let error_name = format!("Error({})", names[w]);
    let (mut source, mut cols): (Vec<String>, [Vec<f64>; 5]) = Default::default();
    let mut push = |name: String, v: [f64; 5]| {
        source.push(name);
        for (c, x) in cols.iter_mut().zip(v) {
            c.push(x);
        }
    };
    for (name, e) in &effects {
        for row in &e.rows {
            let way = row.correction.label();
            push(format!("{name} ({way})"), [row.df, e.ss, row.mean_sq, row.f, row.p]);
        }
        let a = &e.rows[0];
        table.push_row(name.clone(), vec![a.df, e.ss, a.mean_sq, a.f, a.p], vec![String::new(); 5]);
    }
    let first = effects[0].1;
    for row in &first.rows {
        let way = row.correction.label();
        push(format!("{error_name} ({way})"), [row.df_error, first.ss_error, row.mean_sq_error, f64::NAN, f64::NAN]);
    }
    let a = &first.rows[0];
    table.push_row(
        error_name.clone(),
        vec![a.df_error, first.ss_error, a.mean_sq_error, f64::NAN, f64::NAN],
        vec![String::new(); 5],
    );
    let titles = ["DF", "Sum of Squares", "Mean Square", "F Value", "Prob>F"];
    on_sheet.push(label_column("Within Subjects", source));
    for (name, c) in titles.into_iter().zip(cols) {
        on_sheet.push(number_column(name, "", c));
    }
    on_sheet.push(label_column("Between Subjects", between_rows.iter().map(|r| r.0.clone()).collect()));
    for (i, name) in titles.into_iter().enumerate() {
        on_sheet.push(number_column(name, "", between_rows.iter().map(|r| values(r.1)[i]).collect()));
    }

    // Calc numbers the cells by group, then by level of the repeated factor; the report by A, then by B.
    let calc_term = |factor: usize| if factor == g { RmTerm::A } else { RmTerm::B };
    let cell = |i: usize, j: usize| {
        let at = [i, j];
        at[g] * within_count + at[w]
    };
    let mut listed = Vec::new();
    for (factor, t) in [(0, RmTerm::A), (1, RmTerm::B)] {
        if !spec.descriptive.contains(&t) {
            continue;
        }
        for (i, l) in r.level_stats(calc_term(factor), spec.alpha).into_iter().enumerate() {
            let n = if factor == g { r.sizes[i] } else { r.n };
            listed.push((format!("{}: {}", names[factor], levels[factor][i]), n, l));
        }
    }
    if spec.interaction && spec.descriptive.contains(&RmTerm::Ab) {
        let stats = r.level_stats(RmTerm::Ab, spec.alpha);
        for (i, a) in levels[0].iter().enumerate() {
            for (j, b) in levels[1].iter().enumerate() {
                let n = r.sizes[[i, j][g]];
                listed.push((format!("{ab}: {a} / {b}"), n, stats[cell(i, j)]));
            }
        }
    }
    on_sheet.extend(descriptive_block(&listed, spec.alpha));

    let mut notes = vec![format!(
        "Two-way mixed-design ANOVA of {} subjects ({} between subjects: {}; {} repeated: {} levels), at the {} level:",
        r.n,
        names[g],
        levels[g].iter().zip(&r.sizes).map(|(l, n)| format!("{l}: {n}")).collect::<Vec<_>>().join(", "),
        names[w],
        within_count,
        num(spec.alpha)
    )];
    let f = &r.factor;
    if r.error.ss == 0.0 {
        notes.push(format!(
            "The subjects' means do not differ within the levels of {0}: there is no between-subjects error, so neither the intercept nor {0} has an F.",
            names[g]
        ));
    } else {
        notes.push(format!(
            "{}: F({}, {}) = {}, p = {} ({}, between subjects)",
            names[g],
            num(f.df),
            num(r.error.df),
            num(f.f),
            num(f.p),
            if f.p < spec.alpha { "significant" } else { "not significant" }
        ));
    }
    for (name, e) in &effects {
        notes.push(verdict(name, e, spec.alpha));
    }
    if !spec.interaction {
        notes.push(
            "The interaction is not in the model (Origin's default): it is part of the within-subjects error (Argos's reading of the model, not measured in Origin)."
                .to_string(),
        );
    }
    if left_out > 0 {
        notes.push(format!("{left_out} rows with a missing level, subject or number were left out."));
    }
    if dropped > 0 {
        notes.push(format!(
            "{dropped} subjects without a number in every level of {} were left out (Argos's own rule: Origin's treatment of missing values was not measured).",
            names[w]
        ));
    }
    if lost > 0 {
        notes.push(format!("{lost} levels of {} are left without a subject and are not in the analysis.", names[g]));
    }

    if !spec.comparisons.is_empty() {
        let mut blocks = Vec::new();
        for factor in [0, 1] {
            for &method in &spec.comparisons {
                let (df, list) = r.compare_factor(calc_term(factor), method, spec.comparison_alpha);
                let l = &levels[factor];
                let label = |c: &calc::Comparison| format!("{} - {}", l[c.i], l[c.j]);
                blocks.push(Block::new(method, names[factor].clone(), df, list, label));
            }
        }
        if spec.interaction {
            blocks.extend(cell_blocks(spec, &names, &levels, |term, at, method| {
                let factor = if term == RmTerm::A { 0 } else { 1 };
                let varies = if factor == g { RmVaries::Between } else { RmVaries::Within };
                r.compare_cells(varies, at, method, spec.comparison_alpha)
            }));
        }
        write_comparisons(spec, blocks, &mut on_sheet, &mut notes);
        notes.push(format!(
            "Levels of {} are compared with the within-subjects error alone and groups of {} with the between-subjects error.{}",
            names[w],
            names[g],
            if spec.interaction {
                " The cell comparisons are Argos's own (Origin prints none for a mixed design): within a group the within-subjects error, at one level the variance of that level pooled within the groups."
            } else {
                ""
            }
        ));
    }
    Ok(Output {
        table: Some(table),
        on_sheet,
        notes,
        plots: Vec::new(),
        comparison_pairs: Vec::new(),
        graphs: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Six subjects in two groups with three times each, as indexed rows (time, group, score, subject).
    fn project() -> (Project, Vec<ColumnId>) {
        let scores = [
            [1.0, 2.0, 4.0],
            [2.0, 2.5, 5.5],
            [1.5, 3.5, 4.0],
            [3.0, 3.0, 6.0],
            [2.5, 4.5, 5.0],
            [3.5, 5.0, 8.0],
            [4.0, 6.5, 7.5],
        ];
        let mut p = Project::new();
        let book = p.add_workbook("rm");
        let (mut time, mut group, mut y, mut who) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (s, row) in scores.iter().enumerate() {
            for (t, v) in row.iter().enumerate() {
                time.push(format!("t{t}"));
                group.push(if s < 3 { "control" } else { "treated" }.to_string());
                y.push(*v);
                who.push(format!("s{s}"));
            }
        }
        let ids = vec![
            p.add_column(book, 0, Designation::Y, ColumnData::text(time)).unwrap(),
            p.add_column(book, 0, Designation::Y, ColumnData::text(group)).unwrap(),
            p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap(),
            p.add_column(book, 0, Designation::Y, ColumnData::text(who)).unwrap(),
        ];
        (p, ids)
    }

    fn spec() -> RmAnovaSpec {
        let mut spec = RmAnovaSpec::new(true);
        spec.between = Some(RmTerm::B);
        spec.interaction = true;
        spec.descriptive = vec![RmTerm::A, RmTerm::B, RmTerm::Ab];
        spec.comparisons = vec![MeansComparison::Bonferroni];
        spec
    }

    fn run(p: &mut Project, ids: &[ColumnId], spec: RmAnovaSpec) -> Result<Report, AnalysisError> {
        p.analyze(&Request { columns: ids.to_vec(), rows: RowRange::All, tool: Tool::RmAnova(spec) })
    }

    fn column(p: &Project, r: &Report, name: &str) -> Column {
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        ws.columns.iter().find(|c| c.long_name == name).unwrap_or_else(|| panic!("{name}")).clone()
    }

    fn texts(c: &Column) -> Vec<String> {
        (0..c.data.len()).map(|r| c.cell_text(r)).filter(|t| !t.is_empty()).collect()
    }

    #[test]
    fn either_factor_may_be_the_between_one() {
        let (mut p, ids) = project();
        let r = run(&mut p, &ids, spec()).unwrap();
        let names: Vec<String> = r.table.clone().unwrap().rows.iter().map(|(n, _)| n.clone()).collect();
        let col = |i: usize| p.workbook(r.book).unwrap().sheets[0].column(ids[i]).unwrap().display_name().to_string();
        let (a, b) = (col(0), col(1));
        assert_eq!(
            names,
            ["Intercept".to_string(), b.clone(), "Error".into(), a.clone(), format!("{a}*{b}"), format!("Error({a})")]
        );
        // The same data with the columns the other way round, the between factor now being A.
        let swapped = [ids[1], ids[0], ids[2], ids[3]];
        let mut other = spec();
        other.between = Some(RmTerm::A);
        let s = run(&mut p, &swapped, other).unwrap();
        let rows = |r: &Report| r.table.clone().unwrap().rows.iter().map(|(_, v)| v[1]).collect::<Vec<_>>();
        let (x, y) = (rows(&r), rows(&s));
        assert!(x.iter().zip(&y).all(|(a, b)| (a - b).abs() < 1e-9), "{x:?} {y:?}");
        // Cells are listed by A then B, so the two reports hold the same means in another order.
        let block = column(&p, &r, &format!("Bonferroni comparison: {a} within {b}"));
        assert_eq!(texts(&block).len(), 6);
        assert!(texts(&block)[0].contains("= control: t0 - t1"), "{:?}", texts(&block));
        let block = column(&p, &s, &format!("Bonferroni comparison: {a} within {b}"));
        assert!(texts(&block)[0].contains("= control: t0 - t1"), "{:?}", texts(&block));
        let mean = |r: &Report| {
            let labels = texts(&column(&p, r, "Descriptive Statistics"));
            let means = column(&p, r, "Mean").numeric().unwrap().to_vec();
            move |l: &str| means[labels.iter().position(|x| x.ends_with(l)).unwrap()]
        };
        assert_eq!(mean(&r)("t2 / treated"), mean(&s)("treated / t2"));
    }

    #[test]
    fn the_cell_comparison_type_picks_the_blocks() {
        let (mut p, ids) = project();
        let mut s = spec();
        s.cell_comparison = RmCellComparison::AWithinB;
        let r = run(&mut p, &ids, s).unwrap();
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let blocks: Vec<&str> = ws
            .columns
            .iter()
            .map(|c| c.long_name.as_str())
            .filter(|n| n.starts_with("Bonferroni comparison:"))
            .collect();
        assert_eq!(blocks.len(), 3, "{blocks:?}");
        assert!(blocks[2].contains(" within "), "{blocks:?}");
    }

    #[test]
    fn a_subject_in_two_groups_or_missing_a_level_is_reported() {
        let (mut p, ids) = project();
        // Repeated factor A: a subject in two groups is refused.
        let mut both = p.clone();
        let group = both.column_mut(ids[1]).unwrap();
        group.set_cell_text(0, "treated");
        let e = run(&mut both, &ids, spec()).unwrap_err();
        assert!(e.to_string().contains("two levels"), "{e}");
        // A missing number leaves the subject out.
        p.column_mut(ids[2]).unwrap().numeric_mut().unwrap()[0] = f64::NAN;
        let r = run(&mut p, &ids, spec()).unwrap();
        assert!(r.notes.iter().any(|n| n.contains("1 subjects without a number")), "{:?}", r.notes);
        assert!(r.notes[0].contains("6 subjects"), "{:?}", r.notes);
        let mut one = RmAnovaSpec::new(false);
        one.between = Some(RmTerm::A);
        assert!(run(&mut p, &ids[..3], one).is_err());
    }
}
