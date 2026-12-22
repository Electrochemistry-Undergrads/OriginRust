# T517: Import MTS RPC III time-history files

**Status:** done 2026-11-28 (Claude Windows "claude:gmail", `docs/spec/import-rpc3.md`). Gaps doc row "Reliability and
Survival Analysis app; DMD, RPC3 and Ivium connectors", RPC3 slice: the import recognises RPC III binary files and makes
a Time column and one scaled column per channel. Not measured in Origin, and no real RPC III file was at hand: the
tests write files to the documented layout.
**Size:** S. **Spec:** import-rpc3.

## Left

- Checking against real RPC III files; double and 32-bit integer data; writing RPC III; the DMD connector (Ivium is
  done, T741).

## Tests

- `crates/io/src/rpc3.rs`: `short_integer_channels_come_out_scaled_in_group_order`, `big_endian_floats_and_short_files`.
- `crates/cli/tests/import_rpc3.rs`: `an_rpc3_file_imports_as_time_and_channels`.
