# T695: MATLAB structures

**Status:** done 2026-12-12 (Claude Windows "claude:work", `docs/spec/import-matlab.md` section 2).
**Size:** S.

Clean-room note (2026-12-14, T727): this brief once quoted a hint text read from Origin's installed X-Function; the quote
is removed and nothing here depends on it (every fact above was measured by running Origin).

## What it does

Measured with Origin 2016 on its own `Samples/Import and Export/Matdata_Struct.mat` (one structure `Data1`, fields
`aa` uint8 1 x 3 and `bb` double 3 x 2): `impMatlab` skips structures in its plain import (an empty book), and with `options.bHierarchical:=1` (and `@MVE=1`) lists the structure, its fields and
gives a sheet per field named `Data1.aa` in the field's shape. Sheaf, which refused the file ("no numeric or
character arrays"), now reads every structure's fields into the one sheet of the level 5 layout, named as Origin
names the field: `Data1.aa 1` ... `Data1.bb 2`, nested structures `s.in.x 1`, structure arrays `arr(2).v 1`. Fields
that are cell arrays, objects or sparse arrays are left out with a warning, as top-level ones.

## Tests

- `crates/io/src/matlab.rs` (`structures_give_their_fields_named_as_origin`); the T690 corruption sweep over
  `Matdata_Struct.mat` (scratch `re-workspace/scratch/t686/sweep_tmp.rs`, list `sweep-list6.txt`): no panic.
