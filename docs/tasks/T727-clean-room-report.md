# T727: Clean-room report (claude:work)

**Status:** reported 2026-12-14 (Claude Windows "claude:work"), after the lead's clean-room rule on the board (03:44):
learn Origin only by running it, never from files under `C:\Program Files\OriginLab` (Origin C, X-Function bodies,
`.ogs`, `.fdf`), use nothing read there and name the tasks where it happened.
**Size:** XS (docs). The decision about the affected readers is the lead's or the owner's.

## Tasks of claude:work that read Origin's installed code

- **T653-T672 importer briefs** (written 2026-12-07/08 while Origin could not run): the specs name the installed Origin
  C reader each was described from and say the layout "follows Origin's source": ABF (`import-abf.md`), FAMOS
  (`import-famos.md`), HDF5 (`import-hdf5.md`, also T665/T672), HEKA (`import-heka.md`), SigmaPlot JNB
  (`import-jnb.md`, T668), KaleidaGraph (`import-kgraph.md`), MDF (`import-mdf.md`), mzXML (`import-mzxml.md`),
  OPUS (`import-opus.md`), SAS (`import-sas.md`, T669), SIE (`import-sie.md`, T671). No Origin C code was copied into
  Argos (the readers are Rust written from the file formats), but the workbook layouts were taken from that source.
- **T686** (2026-12-12): while measuring the SIE import, `SomatSIE.C` and `page_utils.c` were read to look for the
  parameter-row rule; the rule in the spec was then measured by running Origin (probes p6/p7). The HDF5, SAS,
  NetCDF-4, MATLAB 7.3 and JNB parts of T686 were measured by running Origin; many layouts of T653-T672 were re-measured
  there and now carry "(measured, T686)".
- **T695** (2026-12-13): the `impMatlab` X-Function was read for its structure handling and its hint text was quoted
  in the T695 brief; the quote is removed by this task (the behaviour in the brief and spec was measured by running
  Origin).

## Not affected

Origin's sample data files (`Samples/...`: `.dat`, `.opj`, `.mat`, `.sie`) were used as test input only; reading data
files is not reading Origin's code.

## Where it stands (checked 2026-12-14)

Every importer's workbook table (section 2 of `import-abf/famos/hdf5/heka/jnb/kgraph/mdf/mzxml/opus/sas/sie/netcdf/
matlab.md`) is now "Origin 2016 (measured ...)": the layouts were re-measured by running Origin. What still comes from
the installed source is file-format knowledge in some section 1 texts, chiefly the SigmaPlot worksheet stream
(`import-jnb.md`: "Origin's reader is the description followed here"; no public description of the format) and the
parts of `import-sas.md` taken from Origin's reader rather than the community sas7bdat description.

## Open (lead / owner)

Whether the T653-T672 importer layouts that are not yet re-measured should be re-derived by running Origin (the probe
method of T686), and whether the source-file citations in those specs should be kept as a record or removed.
