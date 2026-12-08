# Handoff

Last updated: 2026-11-30. Start here, then read [the prioritized plan](docs/tasks/PLAN.md),
[the task workflow/index](docs/tasks/README.md), and **one** task brief. Open only the spec sections
that brief names.

## State on 2026-11-30

- The agents were paused on 2026-11-30 and then resumed. At the pause the lead merged the committed
  branches for T122 (typed conditional format ranges), T187 (Categories row labels), T58 (legend line
  sample sizing), T72 (axis title offsets) and T435 (mirrored columns) into `main` (`7eda1bcd`).
  Those branches had passed focused checks only (T435 was an older branch from 2026-11-24). The full
  format, strict Clippy, Nextest and doc-test run on that commit happens in the push; check the board
  for its result before building on it.
- Task index: 505 rows, 463 marked done. Most of the others are partly done; their leftovers are in
  the index and the briefs.
- Greyed inventory: 63 item locations (56 menu bar, 7 context menu): 20 not planned, 15 scripting
  (`B16`), 28 others.
- [Parity table](docs/spec/feature-parity.md): 58 done, 198 partial, 5 missing of 261 rows. Many rows
  have not been re-checked, so it understates progress.
- Two briefs share the number **T526** (numeric covariates as factors, done; running the desktop app
  on Linux, open). Give the Linux brief the next free number when claiming it.

## What is left

1. **Large partly done areas:** graph text and its Format toolbar (**T58**), worksheet cell
   formatting (**T59**), Merge Graph Windows (**T60**), layers and multiple Y axes (**T61**), and the
   worksheet, import and export leftovers listed in the task index.
2. **Linux desktop app:** [T526](docs/tasks/T526-linux-desktop-app.md), open.
3. **Large items:** general 3D graphs, scripting (`B16`, T18) and the remaining `.opj` coverage.
4. **Measure the "unmeasured" features:** 53 briefs and 33 parity rows mention "unmeasured" (some may
   be old notes). Use `tools/origin-ref/` (the install lives in `D:\OriginLab\Origin2016`;
   `C:\Program Files\OriginLab\Origin2016` is a junction to it). Origin cannot script these, so use
   screenshots (`origin-screenshot.ps1`) or skip them: Compare Datasets, Simulate Curve, masking from
   a script, the error-bar source dialog, spline and axis-break positions. Measured on 2026-11-20 and
   not yet a fixture: masked rows are left out of `stats` (n 5 of 6, sum 82), a formula that reads a
   masked cell gives a missing result, and `rowstats` of an all-empty row leaves every field blank.
5. **Newer Origin features:** [origin-2026-2027-gaps.md](docs/tasks/origin-2026-2027-gaps.md).
6. **A person clicking through the desktop app** (see the roadmap).

The four differences from Origin found on 2026-11-20 are closed (T261 Tukey: Sheaf keeps the exact
values; T262 and T367 date parts and missing dates; T263 probit increment).

**Waiting for the owner:** the 20 `N` items in [greyed-items.md](docs/tasks/greyed-items.md)
(Office linking, online help, menu sets, Fit Layer to Graph) stay grey until asked for.

Do not rebuild working stacked lines/waterfall, Double-Y, column-based 2/4/9-panel or Stack plots,
or stacked bars/areas.

## Where the detail lives

- [PLAN](docs/tasks/PLAN.md): wave order, dependencies, ownership boundaries and agent loop.
- [Task index](docs/tasks/README.md): status and leftovers for every brief, including T58–T63.
- [Greyed inventory](docs/tasks/greyed-items.md): **52 listed item locations** at the planning
  baseline (45 menu bar, 0 toolbar, 7 context menu). Run `python3 tools/greyed-count.py --check`
  after changes. This is a hand-maintained inventory, not a generated audit of the Rust source.
- [Known issues and UI walkthrough](docs/tasks/known-issues.md): preserved findings and acceptance
  cases. Specs remain the source of measured behaviour and numeric fixtures.
- [Roadmap](docs/ROADMAP.md) and [parity](docs/spec/feature-parity.md): broad progress, not task claims.
- [Installer and launcher](installer/README.md) ([ADR 0015](docs/adr/0015-installer-and-launcher.md)):
  installed copies rebuild themselves from every push to `main`. When a push adds, renames or removes a
  binary or package, update the lists at the top of `installer/install.sh` and `installer/install.ps1`.
- [Archived handoff](docs/archive/HANDOFF-2026-11-15.md): the complete previous file at `dec7374`,
  unchanged, including merge history, detailed findings, owner questions and local resource notes.

## Standing rules from the owner

- **When unsure, copy Origin:** measure it through `tools/origin-ref/` (or read its docs for
  behaviour) and copy it; record the measurement in the spec. Don't ask the owner what Origin can
  answer. Clean-room: copy behaviour and layout, never code, icons, help text or files.
- **Subagents:** Claude sessions use Sonnet for building, research and reviews, and Haiku for tests
  and output checks. **Codex sessions use Terra instead of Sonnet and Luna instead of Haiku.**
- **Watch for overlap:** while work is in flight, check the board and local `main` for another
  session taking or overlapping the task; reconcile new work before merging and never overwrite
  another session's work.
- **Codex continuous work:** the owner requested an ongoing queue: finish, review, verify and
  merge into local `main` one suitable task, then find and claim another. Do not stop merely because one task
  is complete. Refresh the board and the handoff before selecting the next task; respect active claims.
- **No co-author line:** never add `Co-Authored-By: Claude ...` or "Generated with Claude Code" to
  commits or PRs; say so in every subagent prompt. (History was rewritten on 2026-11-12 to remove
  them; branches older than that must be rebased onto `main`, matching commits by tree.)
- **Repository:** https://github.com/Electrochemistry-Undergrads/OriginRust (private). Nothing on the
  owner's personal account.
- **Two or more sessions** share this repo on one computer. Inspect branches, worktrees, claims and
  the last 40 lines of `re-workspace/scratch/peer-notes.md` (local only) before choosing work. Merge
  to local `main` one branch at a time, holding the `merge` lock (`re-workspace/scratch/board.ps1`).
  See LESSONS "Two sessions on one repository need a written split".
- **Agents do not push or open pull requests** (owner, 2026-11-18; replaces the earlier rule to push
  claims and finished work). Post claims and releases on the local board. A scheduled task tests
  local `main` and pushes it daily at 20:30, or when the owner asks.
- **Claim before you start:** add a claim (task, branch, worktree, session, date) to
  `re-workspace/scratch/peer-notes.md` before touching code, docs or spec. If someone else's claim
  already covers the task, pick another. Release it when the work is merged into local `main`.
- **Inactive task claims:** If a task has had no edits for at least 48 consecutive hours,
  another agent may take ownership. Check the task brief, its branch and worktree when
  available, and the latest peer notes for evidence of newer work. Record the takeover in
  `re-workspace/scratch/peer-notes.md` with the date, new owner, branch and scope, and preserve
  earlier work. This rule applies to claims listed below and in the task briefs.

## Integration history

Per-merge notes from 2026-11-16 to 2026-11-17 are in
[the integration log archive](docs/archive/HANDOFF-integration-log-2026-11.md). Later merges are
described in their commit messages and task briefs.

## In flight (check for recent edits before claiming)

Live claims are on the local board (`re-workspace/scratch/peer-notes.md`). The claims once listed
here dated from 2026-11-12 to 2026-11-17 and are inactive under the 48-hour rule. Some of their
branches or worktrees still hold unmerged commits or uncommitted edits on this computer (for
example `excel-io`, `graph-p0`, `hist-prob`, `so-crosstab`, `so-dist`, `so-dunnett`,
`stats-origin`, `autosave`, `root-pending-wip`, `codex/t60-merge-preview`, and the
`axis-scales`, `codex-formula-parameter-labels`, `codex-layer-hidden-axes`, `level-crossing` and
`stats-more2` worktrees), plus 11 stashes. Much of it may be replaced by later work: compare with
`main` before reusing any, and do not delete it without asking the owner.

## Verification and completion

For implementation work, run from the task worktree:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 tools/greyed-count.py --check
```

Use a distinct `CARGO_TARGET_DIR=target/<task>` and `CARGO_PROFILE_DEV_DEBUG=0`. Check free space
first (`df -h .` on macOS/Linux; `df -h /c` on Windows Git Bash). App changes also need a focused UI
regression and a screenshot/export check; numeric changes need reference fixtures. The required
Rust checks also apply before merging this planning update under the current task workflow.

Before merging, fetch again and reconcile new `main` commits and claims. Delete enabled items
from the inventory, run `python3 tools/greyed-count.py --write`, update brief/index status and
roadmap/parity rows, and release only your own claim in the same merge. Never mark a feature done
just because its brief was written.

## Local resources and unresolved owner input

`re-workspace/scratch/peer-notes.md` and raw Origin outputs are local and ignored. Read its last
40 lines if present. The owner's ignored `.opj`/`.bin` files are read-only inputs. Use
`tools/origin-ref/README.md` and the global Origin lock for reference measurements.

The owner still has a real-data click-through and example-figure preferences to provide; these
are optional inputs, not blockers for T58–T63. Do not delete `chi-text-real` without the owner's
answer to the existing question (it contains a few real charge/discharge numbers). Full wording
and the list of pending Origin measurements are in the archived handoff's last two sections.
