//! Document model of the application.
//!
//! This crate has no GUI and no file-format code. It defines what a project
//! *is*: a set of workbooks (tables of columns) and graphs (figure
//! descriptions that refer to columns), plus an undo history.
//!
//! Lengths in the graph model are in points (1 pt = 1/72 inch) unless a field
//! name says otherwise.

pub mod across;
pub mod analysis;
pub mod analysis_link;
pub mod audit;
pub mod auto_refresh;
pub mod autorange;
pub mod batch_plot;
pub mod book_template;
pub mod browser;
pub mod cell_formula;
pub mod cell_links;
pub mod cellformat;
pub mod clipboard;
pub mod color;
pub mod column;
pub mod column_select;
pub mod compplot;
pub mod condformat;
pub mod copy_columns;
pub mod data_markers;
pub mod data_range;
pub mod datetime;
pub mod dependents;
pub mod distribution_look;
pub mod explorer;
pub mod extract;
pub mod fill_pattern;
pub mod fishbone;
pub mod fit_marks;
pub mod fit_page;
pub mod fitting;
pub mod flash_fill;
pub mod format;
pub mod format_clip;
pub mod formula;
pub mod function_graph;
pub mod graph;
pub mod graph_data;
pub mod graph_maker;
pub mod graph_style;
pub mod grouped_hist;
pub mod history;
pub mod ids;
#[cfg(test)]
mod imported_tests;
pub mod indexed;
pub mod kde2d;
pub mod label_links;
pub mod layer_manage;
pub mod layer_scale;
pub mod layers;
pub mod layout_page;
pub mod line_series;
pub mod localtime;
pub mod marginal;
pub mod matrix;
pub mod matrix_convert;
pub mod matrix_image;
pub mod matrix_project;
pub mod merge;
pub mod multi_y;
pub mod named;
pub mod notes;
pub mod notes_window;
pub mod operations;
mod opposite_axis;
pub mod page_setup;
pub mod panels;
pub mod piper;
pub mod pivot;
pub mod point_style;
pub mod project;
pub mod project_browser;
pub mod qc;
pub mod reimport;
pub mod report;
pub mod reshape;
pub mod row_moves;
pub mod rowfilter;
pub mod runchart;
pub mod samples;
pub mod sampling;
pub mod scales;
pub mod scatter_matrix;
pub mod shape;
pub mod sheet_fonts;
pub mod sheet_print;
pub mod sheet_tab;
pub mod sheet_view;
pub mod sheetops;
pub mod slicer;
pub mod stack;
#[cfg(test)]
mod stacked_hist_tests;
pub mod sticky;
pub mod stock;
pub mod straight_line;
pub mod structured;
pub mod template;
pub mod user_template;
pub mod vector;
pub mod windrose;
pub mod without_data;
pub mod worksheet;
pub mod worksheet_row_sizes;
pub mod zoom;

pub use book_template::{BatchBook, BatchRun, BatchSummaryRequest, BookTemplate};
pub use clipboard::{CopyOptions, PasteReport};
pub use color::Color;
pub use column::{Column, ColumnData, Designation, FormulaState, RecalcMode};
pub use extract::WindowExtract;
pub use graph::{Axis, Graph, Layer, Plot};
pub use graph_data::{DataCell, DataEditError, DataEditReport};
pub use history::Document;
pub use ids::{ColumnId, WindowId};
pub use matrix::{MatrixBook, MatrixSheet};
pub use project::{Project, Window};
pub use user_template::{UserTemplate, UserTemplateError};
pub use worksheet::{CellArrow, CellGraph, CellImage, CellSparkline, Frozen, MAX_FROZEN, Workbook, Worksheet};
