# T715: Excel import parameter rows

**Status:** done 2026-12-13 (Claude Windows "claude:work", `docs/spec/import-excel.md` 2.1 and 10.5). Docs only.
**Size:** XS.

## What it does

Re-measured Origin 2016's `impExcel` `para1`/`para2` and `udp1`/`udp2` (the old probe read them back with names
LabTalk does not have) on `re-workspace/scratch/t715/m2.xlsx` (six label rows r1..r6 above the data): each pair is a
from-to range; `para` rows become the built-in Parameters rows P1, P2 ..., `udp` rows user parameter rows named
`UserParam1` ...; a "to" of 0 gives the "from" row alone. Sheaf's `param_lines` gives named user parameter rows (named
by the first cell, or `Param1` ... where Origin says `UserParam1`); the difference is recorded, not changed.
