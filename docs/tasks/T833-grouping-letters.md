# T833: Grouping Letters Table of the one-way and two-way ANOVA

**Status:** done 2026-12-26 (cloud session, `claude/sleepy-brown-d0b0im`): calc, core, CLI, MCP and window built with tests; the rule is Argos's choice, not measured in Origin (`statistics.md` 2.5).

## Goal

With a means comparison, the ANOVA report can add a "Grouping Letters Table": the groups sorted by mean, each with letters.
Two groups that share a letter do not differ significantly; two groups with no common letter do. Off by default.
In the one-way ANOVA (also Welch with Games-Howell) and the two-way ANOVA (factor A, factor B, cells).

## Origin facts

Nothing here was run in Origin. There is no measured case of this table in the repository.

- The one-way and two-way windows have a box "Grouping Letters Table" among the Means Comparison settings.
  Source: docs.originlab.com/origin-help/onewayanova-dialog and /twowayanova-dialog.
- The help's whole description: "Showed difference of mean value with letters. Same letter means no significant difference,
  while different letter mean significant difference between two groups." (same two pages).
- The help does NOT say: the algorithm, the order of the rows, upper or lower case, the columns of the table, the default of
  the box, or what happens with Dunnett. All of these below are **Argos's choice**.

Argos's choice (from the literature: Piepho 2004, "An algorithm for a letter-based representation of all-pairwise
comparisons", J. Comput. Graph. Stat. 13, 456-466, "insert and absorb"):

1. Order the groups by mean, largest first; equal means keep their input order. Groups without a finite mean are left out.
2. Start with one column (a set) holding all groups.
3. For each significant pair (i, j): each column that holds both i and j is replaced by two copies, one without i and one
   without j. After each insert, delete every column that is a subset of another column (of equal columns keep one).
4. Sort the columns by their members' positions in the order of step 1 (compare the lists of positions lexicographically).
   The first column is "A", the next "B", and so on. After "Z" use "a" to "z"; after that "(53)", "(54)", ...
5. A group's letters are the names of the columns that hold it, written together in order ("AB").

No "sweeping" (removing letters that are redundant) is done. The result is then exactly the maximal sets of groups with no
significant pair among them, which gives an independent check. If there are ever more than 200 columns, give up and write a
note instead of the table. A pair counts as significant when the comparison's own `significant` flag is true (so the Holm
methods use their step-down verdict).

Dunnett compares only with the control, so letters would be wrong: make no table, add the note
"Grouping letters need all pairs of means; Dunnett compares with the control only."
Letters asked with comparison "none": no table, no error.

## Where

- `crates/calc/src/anova.rs` (next to `Comparison`, `compare_means`): new pure function, export it in `crates/calc/src/lib.rs`
  the way `compare_means`/`Comparison` are exported.
  `pub fn grouping_letters(means: &[f64], pairs: &[Comparison]) -> Option<Vec<(usize, String)>>`
  returns (group index, letters) in the order of step 1; `None` above 200 columns.
- `crates/core/src/analysis/anova_extras.rs`: add `pub letters: bool` to `AnovaExtras` (default false) and a helper
  `add_letters(title, names, means, units, pairs, on_sheet, notes)`.
- Block on the report sheet, three columns:
  - `label_column(title, names in sorted order)` (this starts a block), title "Grouping Letters" in the one-way ANOVA,
    "Grouping Letters: <factor name>" for each set in the two-way ANOVA (the cells set uses the name "A*B" as built there);
  - `number_column("Mean", units, means)`;
  - a TEXT column "Letters" with `Designation::Y` (not Label, or it starts a new block); see `text_column` in
    `crates/core/src/analysis/forest.rs`.
  - Notes: one heading line "<title> (<method label>, <alpha> level):" then "  <name>: mean <m>, <letters>" per group.
    Welch's method label is "Games-Howell".
- `crates/core/src/analysis/statistics.rs`: `pooled_anova` (inside `if let Some(method) = spec.comparison`, after the
  comparison columns; means are `r.groups[i].mean`, names `inputs[i].name`); `two_way_anova` (after the columns "Prob" ..
  "Significant", once per set: levels of A, levels of B, cells; means from `r.levels_a`, `r.levels_b`, `r.cells`; take each
  set's pairs from the comparison lists before they are moved into `all`). Skip a set with an empty comparison list
  (more than 64 cells) and, without interaction, there is no cells set.
- `crates/core/src/analysis/anova_extras.rs`, function `welch`: same block, using `pairs.iter().map(|g| g.pair)`.
- The Multiple Comparisons Plot reads the report by column names (`crates/core/src/compplot.rs`, `read_pairs_of`). Do not
  name any new column "Prob", "Significant" or "... comparison", and put the letters after the comparison block.
- `crates/ops/src/args.rs`, `AnovaExtraArgs`: `#[arg(long)] pub letters: bool`, help text "Grouping letters table of the means
  comparison (needs all pairs, so not Dunnett)."; `crates/ops/src/cli_analyze.rs`, `anova_extras()`: copy it.
  `AnovaExtraArgs` is used by both `anova` and `anova2`, and the MCP `analyze` tool passes options through to these.
  Check `crates/mcp/src/schemas.rs` for a list of option names and add `letters` if `effect_size` is listed there.
- `crates/app/src/dialogs/anova_options.rs`: field `letters: bool`, put it into `extras()`; a method like `effect_size_box`.
  `crates/app/src/dialogs/analysis.rs`: call it in the `AnalysisKind::Anova` and `AnalysisKind::Anova2` arms, right after the
  means comparison rows. Label "Grouping Letters Table". Disable it when the comparison is none or Dunnett (in Welch mode the
  comparison is Games-Howell: enabled unless none). Open these files only at the named places.
- Saving: the report is an ordinary sheet, so `.argos` needs nothing new. No new menu item.

## Steps

1. The calc function and its unit tests.
2. The core field, helper and the three call sites; core tests.
3. CLI flag, MCP test, window box, window test.
4. `python3 tools/check.py` after edits; `python3 tools/check.py test anova` (and `test grouping`).
5. Docs: statistics.md new section 2.5 (the rule above, marked "Argos's choice, not measured in Origin"), remove "grouping
   letters" from its "Not built" line and add the CLI flag; `docs/spec/feature-parity.md` ANOVA row (remove "no grouping
   letters" for one-way and two-way, keep it for three-way and repeated measures); task row and brief.

## Tests and reference numbers

Numbers from scipy 's studentized range and t, and statsmodels type III for the two-way; the letters were computed by brute
force (all maximal sets with no significant pair), not by insert and absorb. All alpha 0.05.

**1. Calc, pure flags** (means descending 5,4,3,2,1; every pair significant except the listed ones):
- not significant (0,1),(1,2),(2,3),(3,4): A, AB, BC, CD, D
- 4 groups, means 4,3,2,1, not significant (0,1),(0,2),(0,3): ABC, A, B, C
- all pairs not significant: all "A"; all significant: A, B, C, ...; means given unsorted are returned sorted.

**2. One-way, Tukey.** Columns P = 10,11,12,13; Q = 12,13,14,15; R = 14,15,16,17.5. MSE 1.854166667, error df 9.
p(Q-P) 0.1497449954, p(R-P) 0.005191565264, p(R-Q) 0.123278484.
Table in this order: R 15.625 "A"; Q 13.5 "AB"; P 11.5 "B".

**3. One-way, five groups.** a = 20.1,21.4,19.8,20.6; b = 23.0,22.1,24.2,23.5; c = 21.9,22.6,21.0,22.3;
d = 26.8,27.5,25.9,27.0; e = 24.9,24.1,25.6,24.4. MSE 0.5258333333, df 15.
Tukey: p(c-a) 0.07374938288, p(c-b) 0.1585002959, p(e-b) 0.0564135929 are not significant, the other seven are.
Table: d 26.8 "A"; e 24.75 "B"; b 23.2 "BC"; c 21.95 "CD"; a 20.475 "D".
Fisher LSD on the same data: every pair is significant: d A, e B, b C, c D, a E.

**4. Two-way, Tukey, with interaction.** Indexed: A = x (9 rows) then y (9 rows); B = p,p,p,q,q,q,r,r,r in each;
data = 10,11,12, 12,13,14, 15,16,17, 11,12,13.5, 13,15,16, 20,21,22.5. MSE 1.416666667, error df 12.
- A: y 16 "A"; x 13.33333333 "B" (p 0.0004699394777)
- B: r 18.58333333 "A"; q 13.83333333 "B"; p 11.58333333 "C"
- cells: y / r 21.16666667 "A"; x / r 16 "B"; y / q 14.66666667 "BC"; x / q 13 "BCD"; y / p 12.16666667 "CD"; x / p 11 "D"

**Other tests:** Dunnett gives the note and no "Grouping Letters" column; letters off leaves the sheet exactly as before;
Welch (`equal_variance: false`) with data 2 has a block and its letters agree with the "Sig" column of that run; the
comparison plot can still be made from a two-way report with letters.
Places: core tests in `crates/core/tests/it/anova_extras.rs`; MCP/CLI equality in `crates/mcp/tests/it/analyze_bridge.rs`
(see the case with `"effect_size": true`, add `"letters": true` / `--letters` as a case of its own); window test in
`crates/app/src/app/ui_tests/anova_extras.rs` (helpers `open`, `of`).

## Done when

The box and `--letters` make the table with the numbers above in the window, CLI and MCP; `python3 tools/check.py push`
passes and the merge is confirmed.

## Don't

- Do not say or write that Origin uses this algorithm, order or table layout.
- Do not change existing columns, their order or names, or any existing test.
- Do not add the box to the three-way or repeated measures ANOVA.
- Do not use any code, text or icons from Origin.

## Left out

- One-way and two-way repeated measures and three-way ANOVA: Origin's help lists the box there too, but they have their own
  windows, settings and several methods at once; a follow-up can reuse `grouping_letters` and `add_letters`.
- Means Plot (SD or SE as error), a line and symbol graph in the Plots tab of Origin's one-way window: still missing, and a
  separate graph task. The Multiple Comparisons Plot already draws bars with SD or SEM error bars.
- Letters drawn on a graph; the summary, diagnostic and residual graphs.

## Not measured

All of this table: column titles, order of rows, case of the letters, algorithm, default of the box, place in the report,
and Origin's behaviour with Dunnett or with many groups.
