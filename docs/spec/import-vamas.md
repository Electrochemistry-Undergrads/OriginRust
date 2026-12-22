# Importing VAMAS XPS spectra

Argos reads VAMAS surface chemical analysis transfer files (`.vms`, `.vamas`), including XPS spectra,
through the ordinary data import: File > Import with Detect selected, opening or dropping a data file,
`argos import sample.vms -o xps.argos`, and the shared library/API import path. No instrument software
or additional runtime is needed.

A VAMAS identification line also selects this reader when the file has another extension. Extensions
are case insensitive. A named `.vms` or `.vamas` file that is malformed reports a VAMAS import error
instead of being interpreted as a delimited table. Explicitly selecting Delimited text continues to
use that reader.

## Data and workbook layout

- Every data block becomes a separate worksheet. Each spectrum has its own X column followed by
  one Y column for each corresponding variable, so files containing survey and high-resolution
  spectra keep all of them.
- Regular scans reconstruct X from the file's start and increment, including descending binding
  energy scales. Irregular scans retain their explicit X values.
- Axis labels and units are retained. Signal and transmission variables remain separate columns.
  Numeric data are imported as stored: counts are not divided by dwell time or scan count, and
  kinetic energy is not converted to binding energy.
- Block and sample identities, comments and acquisition metadata are retained in the import's
  header facts and column comments. The workbook records the original file as a `vamas` source.
- Re-Import Directly reads the source again. Existing project persistence and undo behavior apply
  to the imported worksheets.
- The import preview has a sheet selector and column checkboxes, all checked initially. Unchecking
  keeps the preview's columns in their original positions. Only the final table omits those columns
  and shifts the remaining ones left. Each spectrum and file keeps its own choices; re-import retains
  the saved subset.
  When importing multiple files, **Apply the same column selection to all files** shares the displayed
  column positions across all files and spectra, including those not previewed. It is off initially;
  missing positions in narrower spectra are ignored.

## Supported layouts and limits

The reader accepts the NORM, SDP, MAP and MAPDP experiment modes, regular and irregular scans,
and the XPS, UPS, AES dir, AES diff, XRF, EDX and ELS techniques. Header block inclusion/exclusion
lists are interpreted using the first block as the baseline for inherited fields. Unsupported
experiment modes, scan modes or techniques fail with an explanation rather than shifting the
remaining fields and producing incorrect spectra.

The implementation follows the VAMAS Surface Chemical Analysis Standard Data Transfer Format
(ISO 14976); this is an independent format implementation. The synthetic test fixture was written
for Argos and contains no research measurements or instrument exports. No comparison with an
installed Origin importer is claimed.

Format observations were checked against the annotated VAMAS examples in the
[CasaXPS user guide, Appendix 1](https://mmrc.caltech.edu/XPS%20software/CASA/Books/CasaXPS%20User%20Guide.pdf),
[FAIRmat's VAMAS documentation](https://fairmat-nfdi.github.io/pynxtools-xps/reference/vms.html),
and the parameter-group definitions in [xylib's format reader](https://github.com/wojdyr/xylib/blob/master/xylib/vamas.cpp).
These were references for field order and semantics; their source code and instrument data were not
copied into Argos. The importer retains blank text fields and handles counted comments, manual-item
IDs, and future-upgrade entries. It accepts UTF-8, UTF-16 with a BOM and Windows-1252 as the other text
readers do. A file is limited to 50 million stored ordinate values; inconsistent counts, truncated data,
non-finite numbers and unexpected trailing content produce errors.

## Validation

The synthetic `crates/io/tests/fixtures/vamas/xps.vms` contains Survey and C1s blocks, two signal
variables on the survey, and both ascending kinetic energy and descending binding energy axes.
Parser tests cover supported field layouts and malformed data. CLI tests exercise ordinary import,
project round-trip, case-insensitive extensions, signature detection, re-import and explicit text
reader selection. A focused desktop regression exercises import, re-import and undo.
