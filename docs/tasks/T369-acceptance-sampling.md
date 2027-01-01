# T369: Acceptance sampling by attributes

**Status:** done 2026-11-22 (Claude Windows "claude:1", statistics 39). HANDOFF C (Origin 2026b Pro app
"Acceptance Sampling"): Statistics > Statistical Process Control > Acceptance Sampling... and `argos analyze
acceptance` design the single sampling plan with the smallest sample meeting the producer's and consumer's risks at the
AQL and LTPD, or evaluate a plan given by hand, with the binomial OC curve and, with a lot size, AOQ, AOQL and ATI; a
new workbook and an OC graph. Checked against scipy, not measured in Origin.
**Size:** S. **Spec:** statistics 39.

## Tests

- `crates/calc/tests/acceptance_reference.rs`: five designs (brute force), OC/AOQ/ATI at seven fractions for four
  plans, four AOQLs, against `tools/acceptance-ref.py`.
- `crates/calc/src/acceptance.rs`: refusals, one item less fails the consumer's risk, AOQ is largest at the AOQL.
- `crates/core/src/analysis/acceptance.rs`: the book, sheets and graph; a plan by hand; a too small lot.
- `crates/cli/tests/analyze.rs`: `acceptance_sampling_designs_and_evaluates_plans_without_a_data_file`.
- `crates/app/src/app/ui_tests.rs`: `acceptance_sampling_designs_a_plan_into_a_new_book_with_its_oc_graph`.

## Exact curve for a finite lot (T369 design 084)

- `crates/calc/src/acceptance.rs`: `accept_probability_lot` against exact fractions (five cases to 1e-9), a hand count
  (10 items, 4 defective, n 3, c 1 = 2/3), N = 1 000 000 close to the binomial, a sample as large as the lot,
  `design_lot` meets both risks and is no larger than `design`, `aoql_lot` equals a brute-force maximum (N 200),
  `curve_defectives` whole and bounded, the AOQ and ATI formulas at one point, `aoql_lot` against the brute-force
  maximum at N 5000, and the refusal above the lot and sample bounds (with the accuracy at the lot bound).
- `crates/core/src/analysis/acceptance.rs`: `an_exact_curve_is_hypergeometric_for_a_finite_lot` (also the Plan rows
  "Defective items at AQL/LTPD" and the AOQ and ATI columns of every row), and
  `the_exact_curve_refuses_an_aql_or_ltpd_outside_0_to_1`.
- `crates/cli/tests/it/analyze.rs`: `acceptance_sampling_exact_for_a_finite_lot_needs_the_lot`, and
  `acceptance_sampling_without_exact_prints_the_plan_table_only` (no exact note without `--exact`).

## Left

- Double, multiple, sequential and variables plans; ISO 2859 / MIL-STD-105E tables; Origin's own layout.
- `tools/acceptance-ref.py` has no scipy hypergeometric list yet (scipy is not installed here). (MCP: `analyze` with tool `acceptance` puts the book and graph in the session project.)
