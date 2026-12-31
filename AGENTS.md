# Instructions for agents

Argos is an open-source desktop app for graphs and data analysis, written in Rust. This page is all you need to start; open the
other documents only at the places it names. Keep it short and true: when a merge changes how to build, test or merge,
change this page in the same merge.

## Start a task

1. Find your task without opening the list (700 rows): `grep '^| \[*T123' docs/tasks/README.md`. Then read its one brief, `docs/tasks/T123-*.md`.
   No task given? Then read `docs/tasks/PLAN.md`.
2. Look whether somebody else has it: the status in that row, and `git fetch && git log --remotes --oneline --since=1.month --grep T123`.
3. `python3 tools/worktree.py NAME` makes a branch and a worktree with the libraries already compiled; work in the folder it prints. Build there
   without `CARGO_TARGET_DIR` or other build settings in the environment. Two worktrees must never share a build folder: cargo compares only
   file times and can run the other one's program. When the task is merged: `git worktree remove FOLDER`.
   In a cloud session skip this step and work in the checkout you have.
4. Claim it: set the row's status to `claimed DATE`, commit as `docs: claim T123`, and `git push origin HEAD:refs/heads/claude/NAME` (in a cloud
   session your own branch). A push like this only shows your claim to the others; it merges nothing.

## Check your work

| When | Command |
|---|---|
| After an edit | `python3 tools/check.py` (formats, compiles the changed crates; their tests only if you changed a test: seconds) |
| Tests of what you changed | `python3 tools/check.py test NAME` (NAME is a part of the test's path; always give it while you work: only the programs that can hold that test are compiled; GitHub runs all tests later) |
| Once, when the task is finished | `python3 tools/check.py push`, then `python3 tools/check.py wait` in the background (see Merge) |

It prints one line for each step and only the errors. Do not run the same checks by hand as well, never run all tests here (GitHub does),
and do not read whole logs: `check.log` in the build folder has the rest. If Clippy differs from GitHub's: `rustup update stable`.
The first command in a new worktree compiles our own crates (and the libraries, if no other build folder had them): minutes, longer on Windows. Let it finish; later ones take seconds.
On Windows use Git Bash, and `python` where `python3` does not start.

A new integration test is a file in `crates/X/tests/it/` with a `mod NAME;` line in `main.rs` there. Only a test that changes
environment variables or the current folder goes into `crates/X/tests/` itself.

## Who does what

For a task given to subagents. A small change needs none: do it yourself, then step 2.

1. **One builder** (a small, quick model) writes the change and a test for it, and runs `check.py` and `check.py test NAME` itself. No separate
   tester: GitHub runs all tests before a merge.
2. **One reviewer** (a middle model) reads only the brief and the diff, and checks above all that the test fails without the change. Take the
   strongest model instead, not as well, for calculations and statistics, file formats and saving, undo, security, or a change across several crates.
3. Problems go back to the same builder as a short list. After two failed rounds the strongest model takes over.
4. The main agent commits, then `check.py push` and `check.py wait` (see Merge). Subagents never push.

## Read little

- Search first (`grep -n 'fn name'`), then read that range. Never open these whole: `crates/app/src/app.rs` and
  `crates/app/src/app/ui_tests.rs` (140,000 tokens each), `crates/core/src/analysis.rs`, anything in `tests/fixtures`, `docs/tasks/README.md`.
- `HANDOFF.md` holds decisions and history by subject: `grep -n -i 'WORD' HANDOFF.md docs/LESSONS.md` before you work on something new to you.
- A brief names the section of `docs/spec` you need. Do not read whole specifications.

## Where things are

| Crate | Holds |
|---|---|
| `expr`, `calc`, `fit`, `fft` | formulas; statistics and signal tools; curve fitting; Fourier transforms (numbers only) |
| `core` | the project: books, sheets, graphs, undo |
| `io`, `plot` | import and export of files; graphs as SVG, PNG, PDF |
| `ops` | what the command line and the MCP server do, as functions |
| `cli`, `mcp`, `app` | command line, server for AI assistants, desktop app. `argos-app plot ...` and `argos-app mcp ...` do the work of the first two |
| `features`, `launcher` | keeps the features of shared libraries equal (run `python3 tools/feature-sets.py` after a change in a `Cargo.toml`); starts and updates installed copies |

A change in `core` compiles everything above it again, a change in `app` only `app`: put code as high as it belongs. Leave the build
settings in `Cargo.toml` (`[profile]`, feature lists) alone unless speed is your task; the reasons are in `docs/perf/README.md`.

## Rules of the owner

- Unsure how something should look or behave? Copy what Origin does (`tools/origin-ref/README.md`), never its code, icons or texts.
- Every change of behaviour has a test. Never loosen, skip or delete a test to get it to pass.
- No `Co-Authored-By` and no "Generated with" line in commits; tell this to every subagent. Committed text says "Origin" without a version, and
  holds no personal names, accounts or private data.
- In new windows use `ui.push_button("OK")` (`crates/app/src/buttons.rs`). In new code of `calc` and `fit`, a sum of squares that is only
  rounding counts as 0: `util::spread`, `flat`, `rounding_at`, `rounding.rs`.
- Do not touch another session's branch, worktree, claim or running programs.

## Merge

The same on every computer and in every cloud session. Nobody merges into `main` or pushes it by hand.

1. In the task's last commit: the status in the task's row and brief; if a grey menu item now works, `docs/tasks/greyed-items.md` and
   `python3 tools/greyed-count.py --write`; parity rows in `docs/spec/feature-parity.md`.
2. `python3 tools/check.py push` merges `main` in, checks, tests what you changed, and pushes your branch. GitHub runs all tests and then
   moves `main` to exactly what it tested. Push only finished work: it goes to `main`.
3. `python3 tools/check.py wait` in the background (about 7 minutes). Do not look in between. It ends with `ok merged`, or with the errors:
   correct them, commit, and `push` again. A branch that changes `.github/workflows` is the one exception; the message says what to do.

Users get what is in `main` with the next release: every Monday GitHub publishes the newest tested commit if the app has changed
(`.github/workflows/packages.yml`). Publish one in between only when the owner asks:
`gh api -X POST repos/Electrochemistry-Undergrads/OriginRust/actions/workflows/packages.yml/dispatches -f ref=main -F 'inputs[weekly]=true'`.
