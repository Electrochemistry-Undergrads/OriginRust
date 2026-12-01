# T584: Western blot quantification (Origin 2027 Pro assay apps, "analyze Western blot experiments")

**Status:** done 2026-11-30 (Claude Windows "claude:3", statistics 54). Statistics > Quantitative Assays > Western Blot Quantification... /
`sheaf analyze western --y GROUP,TARGET_BAND,LOADING_BAND` take band intensities one lane per row: each lane's target
band over its loading-control band (after an optional background), the fold change against the control group's mean
ratio, and per group the mean, SD, SEM, t interval and Welch test against the control, with a bar graph (SEM error
bars, the lanes as points). Not measured in Origin (Origin 2016 has no assay apps).
**Size:** S. **Spec:** statistics 54. **Source:** origin-2026-2027-gaps.md, "Assay analysis": "not done: Western
blot"; T397 Left.

## Left

- Band detection and densitometry on a blot image (lanes, rolling-ball background), several loading controls or
  total-protein normalization, one-way ANOVA with post hoc tests across groups.

## Tests

- `crates/calc/src/western.rs`: three groups and ten lanes against numpy/scipy (`tools/western-ref.py`), refusals and
  skipped lanes.
- `crates/core/src/analysis/western.rs`: groups, fold change, the bar graph with SEM error bars and the lanes.
- `crates/cli/tests/analyze.rs`: `western_blot_runs_from_the_command_line`.
- `crates/app/src/app/ui_tests.rs`: `the_statistics_menu_quantifies_a_western_blot`.
