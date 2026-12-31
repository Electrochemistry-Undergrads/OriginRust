# T525: One-sided lower confidence bounds of the capability indices

**Status:** done 2026-11-29 (Claude Windows "claude:gmail", statistics 36). T523's "Left" (Origin 2027 Quality apps):
Statistics > Statistical Process Control > Process Capability... ("Lower bounds only") and `argos analyze capability
--one-sided` give one-sided lower confidence bounds of Pp, Ppk, Cp, Cpk and Cpm instead of two-sided intervals. Not
measured in Origin.
**Size:** S. **Spec:** statistics 36.

## Left

- Subgroups given by a column instead of a size are T587.

## Tests

- `crates/calc/tests/capability_one_sided_reference.rs`: five cases against numpy/scipy
  (`tools/capability-one-sided-ref.py`) and the refusal of a level of 50 % or less.
- `crates/core/src/analysis/capability.rs`: the bound above the two-sided end, empty upper columns, the note.
- `crates/cli/tests/analyze.rs`: `process_capability_runs_from_the_command_line` (`--one-sided`).
