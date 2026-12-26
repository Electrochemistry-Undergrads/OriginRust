//! All integration tests of this crate in one program: linking one is much faster than one for each file, and takes less
//! disk space. A new file needs a `mod` line here. A file whose tests change something the whole process shares (the
//! current folder, environment variables) belongs in `tests/` itself, where Cargo makes it a program of its own.

mod cross_sheet;
mod format_defaults;
mod origin_cases;
mod parameter_labels;
mod string_substitution;
mod worksheet_substitution;
