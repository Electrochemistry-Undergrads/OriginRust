# T17: Stale spec paragraphs and parity counts

**Status:** items 1, 2, 5, 6 done on 2026-11-12 (gui-look 7 rewritten, parity row fixed, counts
unchanged at 41/109/80, ROADMAP milestone 6 reworded). Item 4 done by `text-numeric` (import-ascii.md "Text & Numeric
Columns"). Item 3 done on branch `axis-range2` with T20 (the `AutoRange` doc states the rule). **Size:** S. **Branch:** `docs-fix` (or commit on `main` directly if nothing else
merges at the time). **Model:** Haiku or Sonnet. Docs only; no code.

**Overview follow-up (2026-12-07):** HANDOFF's opening snapshot and the roadmap's execution
overview now describe local `main` at `a30d952d`, leaving historical integration reports and
milestone checks dated. The tagged inventory is 52 locations (45 menu, 7 context), including
9 not planned and 15 scripting; the parity recount remains 58 done, 198 partial and 5 missing
of 261. Removed the obsolete task-completion total rather than treating shipped slices as
complete features. The overview now points to the local board for claims and overriding
workflow rules, and reflects merged worksheet defaults/heights and layer Display controls.
Queued branches, remaining measurements and the Linux desktop acceptance step stay open.
This is a documentation reconciliation, with no new Native measurement or Rust change.
Validation: format check, tagged-inventory check, parity recount on a private copy, relative
links and `git diff --check` pass. The locked format and strict workspace/all-target Clippy
checks passed on 2026-12-08 at `a685c9e3`. A usage pause interrupted Nextest while compiling
test binaries; full Nextest and doc tests remain pending integration. The final historical
reference restoration changes only HANDOFF and this brief; Rust, tools, fixtures and Cargo
inputs match the checked commit. No changed-crate run applies to this docs-only slice.

1. `docs/spec/feature-parity.md` section 7 says peak results lack area percent and FWHM; both exist
   (`crates/core/src/analysis.rs`, search "FWHM"). Another line of the same section already says FWHM
   per peak. Fix the row.
2. `docs/spec/gui-look.md` section 7 predates the grid work: the grid now has Long Name, Units,
   Comments and F(x)= rows, group numbers in headers ("A(X1)") and 5-decimal display. Sparklines and
   Parameters label rows are still missing. Rewrite the "Argos today" part.
3. `crates/core/src/graph.rs` `AutoRange` doc says "with a small margin"; the code has none. Wait for
   `axis-range` to merge (it adds the margin), then make the doc state the rule it implements.
4. `docs/spec/import-ascii.md` section 15: record the Origin measurement that mixed text/number
   columns stay numeric with format 7 (Text & Numeric), text cells kept (95 % and 55 % numeric
   columns both; `cell(11,2)$ = four`; files `re-workspace/scratch/audit-2/mix2.*`). Coordinate with
   branch `text-numeric`, which may already do it.
5. Recount the parity table: `python tools/parity-count.py`, and update the counts in HANDOFF.md
   (2026-11-12 night: 41 done, 109 partial, 80 missing of 230; P0 31 / 70 / 0).
6. `docs/ROADMAP.md` Milestone 6 "To do" still lists area plots and the left/right axis control, both
   done; tick or reword.

Done when: each fixed; `git diff` reviewed; commit `docs: ...`.
