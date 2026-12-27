# Importing Axon ABF files (pCLAMP)

T663. Origin 2016 has a pCLAMP filter (`Filters/pCLAMP.oif`, X-Function `imppClamp`, `*.abf; *.dat; *.ab?`, "supports
pClamp 9 (ABF 1.8) and pClamp 10 (ABF 2.0)"; its Origin C in `OriginC/OriginLab/pCLAMPImport.h`, with the decoding in
Axon's DLL). Argos reads ABF 1.x and 2.x files through the ordinary import (`argos import FILE`, File > Import, whose
chooser lists `.abf`, drag and drop; `argos_io::abf`), recognised by `ABF ` or `ABF2` whatever the extension. The bytes
are read as Axon's published ABF layouts. The workbook is the one Origin 2016 gave its own samples
(`Samples/Import and Export/pClamp`: 2CHTAPE.DAT, 96322001.ABF, FIXED.DAT, DACFILE.DAT; 2026-12-08, hidden Origin
through `tools/origin-ref/run-labtalk-lines.ps1`, `imppClamp fname:=...`; probe scripts in `re-workspace/scratch/t663`,
not committed), and Argos's import of those four matched Origin's names, units and values (float32, to the last bit).

## 1. File

- **ABF 1.x** (`ABF `): version (float32 at 4), operation mode (8: 1 variable-length events, 2 fixed-length events,
  3 gap-free, 4 high-speed oscilloscope, 5 episodic), samples (10), sweeps (16), data block (40, ×512), synch array
  block and count (92, 96), number format (100: 0 int16, 1 float32), channels (120), sample interval in µs for all
  channels together (122), synch time unit (130; 0 = samples), samples per sweep (138), sweep start-to-start in s
  (178), ADC range and resolution (244, 252), sampling sequence (410), and per physical channel the name (442, 10
  bytes), units (602, 8 bytes), programmable gain (730), instrument scale and offset (922, 986), signal gain and
  offset (1050, 1114) and from 1.65 the telegraph switch and additional gain (4512, 4576).
- **ABF 2.x** (`ABF2`): version in bytes 4-7, sweeps (12), number format (30), and sections at 76 (block, entry size,
  entries): protocol (mode at 0, per-channel interval in µs at 2, synch time unit 14, samples per sweep 22,
  start-to-start 62, ADC range 110 and resolution 118), ADC (telegraph 2 and 6, programmable gain 28, instrument scale
  and offset 40 and 44, signal gain and offset 48 and 52, name and units string indexes 74 and 78), strings (NUL-separated
  after the creator's name, Clampex), data and synch array.
- **Values**: interleaved channels; int16 values scaled as raw × range / resolution / (scale × signal gain ×
  programmable gain × telegraph gain) + instrument offset − signal offset, in single precision.
- **Sweeps**: from the synch array (start and length; start in samples, or in the synch time unit), else equal sweeps
  one after the other (or a start-to-start time apart); a gap-free file is one sweep.

## 2. Workbook

| | Origin 2016 (measured on its samples) | Argos |
|---|---|---|
| Book | a new book, long name the file name (2CHTAPE.DAT), comments the path | long name the file name |
| Sheet | one, Sheet1 | the same |
| Gap-free | a column per channel: Ch0, Ch1; long name and comment the channel name (Triangle), units mmHg | the same |
| Episodic, events | a column per channel and sweep, channel by channel: Ep1, Ep2 ... (one channel) or Ch0Ep1 ...; long name "IN 0 #ep1" ("#ep1" unnamed), comment the name | the same |
| X | each column's sampling interval: the sweep start (FIXED.DAT 2.8, 25.8 ms; DACFILE.DAT 0, 25.6 ms) and the per-channel interval (0.5 ms), Time in ms | the same |
| Values | float32 (115.1611328125, -2.890625; -2.4915623664855957) | the same |
| Stimulus | DAC and digital stimulus columns for episodic files (DACFILE.DAT: 3 more columns) | not made |
| One channel | the default book's empty column B stays | no empty column |
| pCLAMP before ABF | read (93310C08.DAT: Ch0Ep1 "AI #14 #ep1") | refused with a message |

## 3. Not done

- Stimulus (DAC, digital) and math columns, tags, the protocol text, Origin's time column, sweep and channel choice
  and "Shift Time by Holding Period".
- pCLAMP files older than ABF (FETCHEX/CLAMPEX `.dat`).

## Tests

- `crates/io/src/abf/tests.rs`: a gap-free two-channel file as 2CHTAPE.DAT, fixed-length sweeps at the synch times,
  episodic sweeps of two channels, ABF 2 gap-free and episodic files, refusals.
- `crates/cli/tests/it/import_abf.rs`: `argos import` of an ABF file.
