//! All integration tests of this crate in one program: linking one is much faster than one for each file, and takes less
//! disk space. A new file needs a `mod` line here. A file whose tests change something the whole process shares (the
//! current folder, environment variables) belongs in `tests/` itself, where Cargo makes it a program of its own.

mod cross_sheet_formulas;
mod cwt_outputs;
mod data_on_top;
mod fill_sidelines;
mod graph_summary_save;
mod label_frames;
mod label_whiteout;
mod multi_y_legends;
mod offset_multipliers;
mod parameter_labels;
mod sampling_interval;
mod save_speed;
mod season_boxes_save;
mod skip_points;
mod string_substitution;
mod symbol_line_gaps;
mod symbol_line_order;
mod trendlines;
mod worksheet_substitution;
mod xlsx_formats;
