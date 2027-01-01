//! The work behind `argos` (the command line) and `argos-mcp`: import, plot, export, analyze and
//! fit as functions that take a request and return data. Nothing here prints; the callers say
//! what to show.

pub mod analyze;
pub mod args;
pub mod cli_analyze;
pub mod cli_fit;
pub mod cli_plot;
pub mod cli_simulate;
pub mod fit;
pub mod fit_datasets;
pub mod fit_residuals;
pub mod import;
pub mod info;
pub mod peak_options;
pub mod pick;
pub mod plot;
mod plot_box;
mod plot_hist;
pub mod plot_kde2d;
mod plot_violin;
pub mod plot_windrose;
pub mod read;
pub mod render;
pub mod report;
pub mod session;
pub mod simulate;
pub mod simulate_surface;
pub mod tabular;
pub mod themes;

pub use read::{DataFormat, NoFlagOptions, ReadSettings, SharedOptions, ThousandsSetting};
pub use session::{Loaded, SaveReport};
