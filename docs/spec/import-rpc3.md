# Importing MTS RPC III time-history files

T517. Origin 2026 lists RPC3 among the connectors released with its Reliability and Survival Analysis app; Origin
2016 has none, so this reader is Argos's own and not measured in Origin (no real RPC III files were available; the
tests use files written to the layout below). Argos reads RPC III binary files of any extension (`.rsp`, `.drv`,
`.tim` ...), recognised by a first record named `FORMAT` whose value starts with `BINARY`, through the ordinary import
(`argos import FILE`, File > Import, drag and drop; `argos_io::rpc3`).

## 1. Layout read

- **Header**: blocks of 512 bytes, each of four 128-byte records, a keyword in the first 32 bytes and its value in the
  other 96 (ASCII, padded with NUL or spaces). The first three records are `FORMAT`, `NUM_HEADER_BLOCKS` and
  `NUM_PARAMS`; the next `NUM_PARAMS - 3` records are the other parameters. `FORMAT` `BINARY_IEEE_BIG_END` reads the
  data big-endian, `BINARY_IEEE_LITTLE_END` and `BINARY` little-endian.
- **Required**: `CHANNELS`, `PTS_PER_FRAME`, `PTS_PER_GROUP`, `FRAMES` (whole numbers, the first three above 0).
  Optional: `DELTA_T` (time step, 1), `DATA_TYPE` (`SHORT_INTEGER`, the default, or `FLOATING_POINT`; others are
  refused), `HALF_FRAMES` (1 adds half a frame), `SCALE.CHAN_n` (1), `DESC.CHAN_n`, `UNITS.CHAN_n`, `UNITS.TIME` (s).
- **Data**: from byte `512 NUM_HEADER_BLOCKS`, in groups: `PTS_PER_GROUP` values of channel 1, then of channel 2, ...,
  then the next group. Each channel has `FRAMES PTS_PER_FRAME` points (the last group padded). 16-bit integers or
  32-bit floats, each multiplied by its channel's scale. A file that stops early keeps its complete groups, with a
  warning.

## 2. What it makes

One workbook (long name: the file name) with a sheet `Data`: column A `Time` (X, `i DELTA_T`, units `UNITS.TIME` or
s), then one Y column per channel named by `DESC.CHAN_n` (or "Channel n"), with `UNITS.CHAN_n` as units and the
channel number and scale in the comments. The import summary gives the number of channels. More than 50 million points
per channel are refused.

## 3. Not read

Other data types (double, 32-bit integer), time types other than a constant step, the limits and bypass-filter
records, writing RPC III files; the DMD connector of the same release (Ivium is done:
`docs/spec/import-ivium.md`, T741).

## 4. Tests

- `crates/io/src/rpc3.rs`: two scaled integer channels across two groups; big-endian floats; a short file; refusals.
- `crates/cli/tests/it/import_rpc3.rs`: `argos import` of an `.rsp` saved and loaded back.
