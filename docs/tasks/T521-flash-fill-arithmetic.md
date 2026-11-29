# T521: Flash Fill arithmetic from number examples

**Status:** done 2026-11-29 (Claude Windows "claude:gmail", workbook-model 13r). The gaps row "Flash Fill and Smart
Formula" (Origin 2026) left arithmetic: Column > Flash Fill... now infers the sum, difference, product, ratio or mean
of two number columns from one example, or `a * x + b` of one column from two, rounded to the typed decimals when that
is what the examples show, and Keep Formula writes it as a number formula. Sheaf's own rules, not measured.
**Size:** S. **Spec:** workbook-model 13r.

## Left

- Arithmetic on dates, of three or more columns, or mixed with text pieces; suggestions while typing.

## Tests

- `crates/core/src/flash_fill.rs`: `number_examples_follow_arithmetic`, `a_column_of_sums_fills_and_keeps_its_formula`.
- `crates/app/src/app/ui_tests/function_graph.rs`: `flash_fill_finds_arithmetic_from_a_number_example`.
