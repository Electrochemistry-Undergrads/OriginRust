# T672: HDF5 compound datasets

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-hdf5.md`). Follows T665 (left: compound
types).
**Size:** S.

## What it does

HDF5 datasets of compound (record) type, as pandas/PyTables tables and many instrument logs write, give one column per
member: numbers or text, named after the member, nested records flattened as "parent->member" (Origin's naming), with
the dataset's `Member of "/path"` comment. Compound datatype messages of versions 1 to 3 are read.

## Left

- Members that are arrays; reference and array datatypes. (Enum members are read as `value:name` since T665.)

## Tests

- `crates/io/src/hdf5/tests.rs` (`compound_datasets_give_a_column_per_member`).
