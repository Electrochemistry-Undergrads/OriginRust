# Unfinished branches, saved 2026-12-26 07:25 UTC

The owner paused the work here. These branches exist only on the machine that made them, so `branches.bundle` keeps a
copy (a git bundle; it needs the history of `claude/admiring-cray-k6hgak`). To get them back, where they are missing:

```sh
git fetch docs/tasks/unfinished/branches.bundle 'refs/heads/*:refs/heads/*'
```

| Task | Branch, commit | State | Next |
|---|---|---|---|
| T821 rows and cells | `t821-rows-and-cells` f605eb837 | built, reviewed twice, fixed; full tests of its crates green (5037 passed, 0 failed) | last independent check of the third fixes, then merge |
| T827 redraw only changed graphs | `t827-redraw-only-changed` 1601fd7be | review findings fixed (a deleted or moved graph sheet showed the wrong graph) | full tests, independent check, merge |
| T830 stalled Cox fits | `t830-cox-stalled` b4a106f34 | built and documented, no full test run | full tests, independent review |
| T831 quicker imports | `t831-quicker-imports` 9e73cf6ff | built and documented, no full test run | full tests, independent review |
| T828 wide worksheets | `t828-wide-worksheets` 1975f84f1 | draft, stopped: `claude/funny-euler-qava36` has it | only its two leftovers of T825 are still wanted (Left in T825) |
| T829 quicker builds | `t829-faster-builds` 803ae2a79 | stopped: `claude/funny-euler-qava36` has it | nothing |

T821's last check was stopped before it ended (2026-12-26, 10:01 UTC), so it is not merged. Until then it had found one
fault, older than the branch and also in `main`: appending a project (`Project::append_into`,
`crates/core/src/project.rs`) renumbers the columns but not `Column::mirror_of`, so an appended mirror follows another
column or loses its source. It needs a fix and a test, in T821 or by itself.

Delete this folder when the branches are merged.
