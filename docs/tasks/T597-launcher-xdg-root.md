# T597: Launcher data folder from an XDG_DATA_HOME that starts at the root

**Status:** done 2026-12-01 (Claude Windows "claude:1"). The launcher's default home on Linux and other Unix systems
takes `XDG_DATA_HOME` when it is an absolute path. A path such as `/data` has a root but no drive on Windows, where
`Path::is_absolute` is false, so `tests::default_home_per_platform` failed on the Windows host and stopped the daily
run on main 53ee3878. A path that starts at the root now counts as absolute too (`is_absolute() || has_root()`).
**Size:** S. **Source:** daily-push attempt 1, 2026-12-01.

## Tests

- `crates/launcher/src/main.rs`: `tests::default_home_per_platform` passes on Windows.
