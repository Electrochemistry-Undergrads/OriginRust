# T639: A mirror's values are stored once in the project file

**Status:** done 2026-12-03 (Claude Windows "claude:3", workbook-model 13g-1). Left item of T435, T586 and T615
("a single stored copy"); Sheaf's own design (Origin 2026b not run).
**Size:** S.

## What it does

Saving writes a live mirror column whose source is in the same file with no data (as T534's kept-out books), so its
values are stored once, in the source. Reading a file (`project_file::load`, and again after kept-out books are read
in `open_project`) fills every live mirror from its source (`Project::refill_mirrors`), also through a mirror of a
mirror. A mirror that stopped mirroring, or whose source is not in the file (a window file saved alone), keeps its
own values.

## Left

- One copy in memory (each mirror still holds its values while the project is open).

## Tests

- `crates/io/src/project_file.rs`: `a_mirror_is_stored_once_and_filled_again_on_open`.
- `crates/core/src/copy_columns.rs`: `refill_mirrors_copies_the_source_values_back`.
