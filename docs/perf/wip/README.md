# Unfinished work on speed and size (2026-12-26)

Patches and plans that are not in the code yet. Nothing here is built. Apply with `git apply docs/perf/wip/NAME.patch`; `plan-NAME.md` says what
to do and how to prove it (`$S` is a scratch folder). Delete this folder when all is taken or dropped.

| Work | State | Measured |
|---|---|---|
| profile | list of optimised libraries; comparison open (settings in `measure.sh.txt`, `profile-E.toml.txt`) | app from nothing 498 -> 339 s, one run |
| updater | needs single-app first; half written | |
| licenses | only the plan | |
| json2, sorts | only the plans | 44 % of argos-io is JSON code |
| uitests | font files read once: only the plan; the patch has the shortcuts made once | |
| expr, save, tiny-skia | drafts; measure again (expr was measured with a wrong program) | long lines 6.5 times quicker |

Order: profile, json2, licenses, updater, packages. The single app is in `main`; the four old programs are still built and installed.
The owner has said yes to: one finished app to download, open source, no care for old installations, merging into `main` without asking when
the checks pass. A first public release still needs their yes.
