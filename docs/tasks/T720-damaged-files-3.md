# T720: Damaged PDF, project and CHI text files

**Status:** done 2026-12-13 (Claude Windows "claude:work"). Follows T690, T693 and T694.
**Size:** XS.

## What it does

The T690 corruption sweep (every byte set to 0x00 and to 0xFF in turn, sampled to at most 20 000 positions per file)
over two PDF files (63 and 95 KB, `pdf_tables::read_pdf`), two CH Instruments text files (43 and 56 KB) and Sheaf's
own `.sheaf` project files. All gave an error or data on every damaged copy: no panic, hang or runaway allocation.
A first run reported a hang on a damaged project; it was the disk: writing each copy to a file took about 6.5 s here
(a scanner reading every new zip), while the load itself took under a millisecond and refused the file ("cannot be
decompressed: corrupt deflate stream"). The loader now reads from any reader (`load_from`; `load` still opens the
file), so the project sweep runs from memory and is kept as a test.

## Tests

- `crates/io/src/project_file.rs` (`damaged_bytes_give_errors_not_panics`, every byte of a saved sample project).
- The PDF and CHI sweeps are the scratch test `re-workspace/scratch/t686/sweep_tmp.rs` (lists `sweep-list11.txt`,
  `sweep-list12.txt`).
