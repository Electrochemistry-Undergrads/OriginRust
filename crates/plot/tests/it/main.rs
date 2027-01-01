//! All integration tests of this crate in one program: linking one is much faster than one for each file, and takes less
//! disk space. A new file needs a `mod` line here. A file whose tests change something the whole process shares (the
//! current folder, environment variables) belongs in `tests/` itself, where Cargo makes it a program of its own.

mod constant_axes;
mod cwt_heat_map;
mod drawn_from;
mod gage_graphs;
mod graph_summary;
mod hairline_pixels;
mod label_links;
mod means_comparison;
mod origin_cases;
mod picture;
mod reciprocal_autorange;
mod season_boxes;
