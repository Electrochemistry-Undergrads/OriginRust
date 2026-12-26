# Unfinished work on speed and size (2026-12-26)

Patches and plans that are not in the code yet. Nothing here is built. Apply with `git apply docs/perf/wip/NAME.patch`; `plan-NAME.md` says what
to do and how to prove it (`$S` is a scratch folder). Delete this folder when all is taken or dropped.

| Work | State | Measured |
|---|---|---|
| bridge | done, tested by the builder; independent test and review open | `analyze_bridge` 112-139 s -> 1.3 s, replies identical |
| slowtests | done and tested; review open. `text_code` numbers texts in order of arrival, now on threads: compare texts exactly | core `origin_cases` 35 s -> 3.3 s, `rounding_limits` 12 s -> 3.9 s |
| clap | builds; benchmark, comparison of help and error texts, tests open | 41 % of the code of argos-ops is never called |
| fft | written; proof of equal bits, benchmark, tests open | 39 % of the code of argos-calc is the FFT library |
| profile | list of optimised libraries; comparison open (settings in `measure.sh.txt`, `profile-E.toml.txt`) | app from nothing 498 -> 339 s, one run |
| single-app | one program is window, command line and MCP server; first build and test open | |
| updater | needs single-app first; half written | |
| licenses | only the plan | |
| json2, sorts | only the plans | 44 % of argos-io is JSON code |
| merge | one test program per crate; old base, does not apply as it is | 263 programs -> about 10 |
| warm | build folder for a new task; proof open | |
| uitests | font files read once: only the plan; the patch has the shortcuts made once | |
| expr, save, tiny-skia | drafts; measure again (expr was measured with a wrong program) | long lines 6.5 times quicker |
| affected | dropped, replaced by `tools/check.py` | |

Order: review bridge and slowtests, then profile, clap, fft, merge, json2, single-app, licenses, updater, packages.
The owner has said yes to: one finished app to download, open source, no care for old installations, merging into `main` without asking when
the checks pass. A first public release still needs their yes.
