//! All integration tests of this crate in one program: linking one is much faster than one for each file, and takes less
//! disk space. A new file needs a `mod` line here. A file whose tests change something the whole process shares (the
//! current folder, environment variables) belongs in `tests/` itself, where Cargo makes it a program of its own.

mod column_functions;
mod cross_sheet;
mod density_functions;
mod dist_functions;
mod dist_reference;
mod format_defaults;
mod maths_functions;
mod maths_reference;
mod origin_cases;
mod parameter_labels;
mod string_substitution;
mod text_date_functions;
mod worksheet_substitution;
