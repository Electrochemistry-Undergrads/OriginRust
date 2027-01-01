# T398: EC50 marks on dose-response fit graphs

**Status:** done 2026-11-23 (Claude Windows "claude:gmail", fitting "EC50 marks"). HANDOFF C (Origin 2027 Pro "mark
IC50/EC50 on dose-response fits"): an opt-in dashed crosshair at the EC50 (on the plot's X scale) and the half response
on the graph of a DoseResp, Logistic or Logistic5 fit: a Fit-window checkbox, `argos fit --plot ... --mark-ec50` and
`Project::mark_ec50`. Origin 2016's fit graphs stay as measured (no marks by default). Not measured in Origin.
**Size:** S. **Spec:** fitting "EC50 marks".

## Left

- EC20/EC80 levels.

The label shows the EC50 itself (`EC50 = 0.1`) since the T398 follow-up; the marks of older projects keep their log label.

## Tests

- `crates/core/src/fit_marks.rs`: the marks of a DoseResp fit at LOGx0 and the half response; a straight line refused.
- `crates/cli/tests/fit.rs`: `a_dose_response_fit_marks_its_ec50_on_the_figure`.
- `crates/app/src/app/ui_tests.rs`: `the_fit_window_marks_the_ec50_of_a_dose_response_fit`.
- Multiple and global fits (T398): `crates/core/src/fit_marks.rs`: `several_fits_on_one_graph_each_get_their_marks_in_their_own_colour`;
  `crates/app/src/app/ui_tests.rs`: `the_fit_window_marks_the_ec50_of_each_of_several_dose_response_fits`.
- Label of the EC50 (T398 follow-up): `crates/core/src/straight_line.rs` (JSON of plain lines unchanged);
  `crates/plot/src/straight_line_tests.rs`: `a_label_number_and_name_make_the_ec50_text`;
  `crates/core/src/fit_marks.rs`: the rule of the mark and `a_logistic_fit_is_marked_with_its_ec50_as_the_value`;
  `crates/app/src/app/ui_tests/straight_line.rs`: `an_ec50_style_line_keeps_its_label_number_and_name_through_ok`.
- `crates/cli/tests/it/fit.rs`: `several_fits_mark_only_the_curves_on_the_figure` (a curve on another graph is not marked).
