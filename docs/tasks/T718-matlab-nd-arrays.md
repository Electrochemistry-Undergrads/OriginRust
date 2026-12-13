# T718: MATLAB arrays of more than two dimensions

**Status:** done 2026-12-13 (Claude Windows "claude:work", `docs/spec/import-matlab.md` section 3). Docs only.
**Size:** XS.

## What it does

Measured Origin 2016's `impMatlab` on a level 5 file written by `scipy.io.savemat` with a 2 x 2 x 3 array `a`, a
3 x 1 x 2 array `b` and a 2 x 1 column `y` (`re-workspace/scratch/t717`): the plain import gives `y 1` alone and the
hierarchical import lists only `y`. Sheaf already left such arrays out, with a warning naming them and their shape; the
spec now says Origin does the same.
