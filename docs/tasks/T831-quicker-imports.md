# T831: Quicker imports

**Status:** done 2026-12-26. Speed and damaged files only; nothing here is measured in Origin, and no measured
import rule changed. A text file imports 1.6 to 3.6 times as fast with the same result. Sort Columns of a wide
striped Excel import takes about a second instead of 23 s. One cell style that names a missing font or fill no
longer loses the formats of all cells, and an `.xlsx` whose zip entry names use backslashes gets its formats.
**Size:** S. **Source:** issue 13 of [docs/perf](../perf/README.md); the last three points of Left in T826.
**Spec:** `docs/spec/import-ascii.md` 11; `docs/spec/import-excel.md` 7b.

**Argos's choice:** all of it. The style with a missing font or fill is read with an empty one and the warning
counts such styles.

**Checked for the same result** (a temporary program, not committed, run on the build before and after):
workbook, detected layout, warnings and preview of 300,000 random small files and options, and of the seven
large files of the timing, were equal.

**Sort Columns** (dev profile, 20,000 rows by 50 columns, every second row formatted): 23 s before (T826's
measurement), 0.86 s after, 0.18 s without formats.

**Left:**
- Text import: the file is still read and decoded as a whole, and the analysis keeps a list of fields per line.
- Quoted fields gain the least (0.78 s to 0.49 s).
