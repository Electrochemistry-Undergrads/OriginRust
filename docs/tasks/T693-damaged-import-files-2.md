# T693: Damaged files of the other binary importers

**Status:** done 2026-12-12 (Claude Windows "claude:work"). Follows T690.
**Size:** XS.

## What it does

The T690 corruption sweep (every byte set to 0x00 and to 0xFF in turn, with a 20-second watchdog per case) over 34
sample files of the SPE, TDMS, SPSS, CDF, classic NetCDF, EDF, ISF, JCAMP, Igor (IBW, PXP), SPC, WAV and CHI binary
importers. Only TDMS failed: a damaged raw data count wrapped the chunk size and the value loops ran for ever. Chunk
sizes are now computed with checked arithmetic (string offsets must fit their byte count, otherwise an error) and the
value loops stop when the data run out. The other importers already gave errors or data on every damaged copy.

## Tests

- `crates/io/src/tdms.rs` (`damaged_bytes_give_errors_not_hangs_or_panics`, fixture `tests/fixtures/tdms_probe_c.tdms`).
- The sweep itself is a scratch test, `re-workspace/scratch/t686/sweep_tmp.rs`, run over files in
  `re-workspace/scratch` (lists `t686/sweep-list*.txt`).
