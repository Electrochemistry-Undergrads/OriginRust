# T690: Damaged import files give errors, never crashes

**Status:** done 2026-12-12 (Claude Windows "claude:work"). Review follow-up of T686.
**Size:** S.

## What it does

A corruption sweep set every byte of sample files to 0x00 and to 0xFF in turn and ran the importer on each copy
(two NetCDF-4 files the netCDF library wrote, and 33 files of the MATLAB, mzXML, OPUS, FAMOS, MDF, ABF, HEKA, SIE,
SAS, SigmaPlot and KaleidaGraph importers). It found ways a damaged file crashed Sheaf; all are now errors:

- Allocations sized from damaged counts (100 GB in HDF5, 13.6 GB in ABF; the same pattern in HEKA, SAS and SigmaPlot)
  aborted the process: dataset and chunk sizes are checked (overflow, 1 GiB per HDF5 dataset, 4M chunks) and
  capacities come from the bytes present.
- An SIE decoder loop whose damaged read left a pass reading nothing sampled forever (36 GB): an open loop stops on a
  pass that reads nothing.
- Panics: HDF5 attribute, filter pipeline, data layout and continuation (`OCHK`) messages too short; overflowing
  dimension products; a SigmaPlot sheet name cut inside a character.

Also: compound-file names compare with the simple one-to-one upper-casing of UTF-16 units (`[MS-CFB]`).

## Tests

- `crates/io/src/hdf5/tests.rs`: `corrupt_bytes_give_errors_not_panics` (the sweep over the two library-written
  NetCDF-4 fixtures), `a_continuation_block_too_short_for_its_checksum_is_refused`.
- `crates/io/src/sie/tests.rs`: `a_loop_that_reads_nothing_stops`; `crates/io/src/jnb/tests.rs`:
  `a_summary_with_a_latin_1_byte_before_worksheet`; `crates/io/src/cfb.rs` (upper-casing).
- The sweep over the other importers' sample files is a scratch test, `re-workspace/scratch/t686/sweep_tmp.rs`.
