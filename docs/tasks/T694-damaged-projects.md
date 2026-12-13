# T694: Damaged Origin projects

**Status:** done 2026-12-12 (Claude Windows "claude:work"). Follows T690 and T693.
**Size:** XS.

## What it does

The T690 corruption sweep (every byte set to 0x00 and to 0xFF in turn, sampled to at most 20 000 positions per file,
with a 20-second watchdog per case) over seven of Origin 2016's own sample projects (`Samples/**/*.opj`, 9 KB to
1.6 MB) and over a synthetic `.opju` project (no real `.opju` is at hand: Origin 2016 predates the format and Sheaf
does not write it). The `.opj` and `.opju` readers gave an error or data on every damaged copy: no panic, hang or
runaway allocation. No reader change was needed; the sweeps stay as tests.

## Tests

- `crates/io/src/opj/tests.rs` and `crates/io/src/opju/tests.rs`: `damaged_bytes_give_errors_not_panics`.
- The sweep over Origin's sample projects is the scratch test `re-workspace/scratch/t686/sweep_tmp.rs` (lists
  `t686/sweep-list4.txt`, `sweep-list5.txt`).
