//! All integration tests of this crate in one program: linking one is much faster than one for each file, and takes less
//! disk space. A new file needs a `mod` line here. A file whose tests change something the whole process shares (the
//! current folder, environment variables) belongs in `tests/` itself, where Cargo makes it a program of its own.

mod analyze_bridge;
mod append;
mod batch;
mod best_subsets;
mod box_form;
mod executor;
mod hardening;
mod kde2d;
mod multipage_pdf;
mod new_sheet;
mod normalize;
mod pie;
mod protocol_regressions;
mod session;
mod simulate;
mod simulate_surface;
mod stdio;
mod windrose;
