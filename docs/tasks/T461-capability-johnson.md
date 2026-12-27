# T461: Process capability with a Johnson transformation

**Status:** done 2026-11-28 (Claude Windows "claude:gmail", statistics 36). T365's "Left" (Origin 2027 Quality apps,
nonnormal capability): Statistics > Statistical Process Control > Process Capability... ("Johnson") and `argos analyze
capability --model johnson` choose a Johnson SB, SL or SU transformation by Slifker and Shapiro's percentile fit over a
grid of z, keeping the one that makes the values most normal by Anderson-Darling, and compute the normal indices on
that scale. Not measured in Origin.
**Size:** S. **Spec:** statistics 36.

## Left

- Maximum-likelihood Johnson fits, a user-chosen z, a minimum p-value below which no transformation is accepted.

## Tests

- `crates/calc/tests/capability_johnson_reference.rs`: three samples against numpy/scipy (`tools/capability-johnson-ref.py`).
- `crates/calc/src/capability.rs`: lognormal, bounded and heavy-tailed samples become normal and keep their order; SU
  and SB chosen; a limit beyond SB's range is left out; too few values are refused.
- `crates/core/src/analysis/capability.rs` (`johnson_capability_names_the_family_and_draws_the_curve`),
  `crates/cli/tests/analyze.rs`.
