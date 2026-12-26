//! `argos`: import data, make figures and export them without opening a window.
//!
//! Examples:
//!
//! ```text
//! argos info run1.txt
//! argos plot run1.txt -o cv.png --dpi 300
//! argos plot run1.txt run2.txt -o overlay.png      (several files in one figure)
//! argos plot data.csv -o fig.pdf --template line --y B,C
//! argos fit peak.csv --model Gauss --x-range 0.4:0.9 --plot fit.png
//! argos fit --list
//! argos import run1.txt run2.txt -o lab.opj
//! argos export lab.argos --graph Graph1 -o fig.svg
//! argos merge-graphs lab.argos --graph Graph1 --graph Graph2 --graph Graph3 --rows 3 --cols 1 --share-x -o stack.png
//! argos batch run*.csv -t assay.argosbooktemplate --summary Data --summary-csv summary.csv -o runs.argos
//! ```

mod analyze;
mod batch;
mod commands;
mod fit;
mod fit_datasets;
mod fit_residuals;
mod matrix;
mod merge;
mod simulate;
mod simulate_surface;

// Only its Cargo features matter, see crates/features.
use argos_features as _;
use argos_ops::args;
use clap::{ArgMatches, CommandFactory, FromArgMatches, parser::ValueSource};
use std::ffi::{OsStr, OsString};
use std::process::ExitCode;

/// Runs one command line; the first argument is the name of the program. The desktop app calls this too, so that one
/// program is enough.
pub fn run(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let matches = args::Cli::command().get_matches_from(args);
    let cli = args::Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    let mut given = std::collections::HashSet::new();
    given_options(&matches, &mut given);
    commands::set_explicit(given);
    match commands::run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {}", error_text(&e));
            ExitCode::FAILURE
        }
    }
}

/// Whether the first argument asks for the command line: the name of a command, or help or the version.
pub fn is_command(first: &OsStr) -> bool {
    let Some(first) = first.to_str() else { return false };
    matches!(first, "help" | "--help" | "-h" | "--version" | "-V")
        || args::Cli::command()
            .get_subcommands()
            .any(|c| c.get_name() == first || c.get_all_aliases().any(|a| a == first))
}

/// The ids of the options typed on the command line, at every level of subcommands. An option that
/// only has its default does not count (a saved theme gives way to typed options only).
fn given_options(matches: &ArgMatches, out: &mut std::collections::HashSet<String>) {
    for id in matches.ids() {
        if matches.value_source(id.as_str()) == Some(ValueSource::CommandLine) {
            out.insert(id.to_string());
        }
    }
    if let Some((_, sub)) = matches.subcommand() {
        given_options(sub, out);
    }
}

/// The error and its causes joined with ": ". A cause whose text is already part of the message
/// is left out: many errors (file errors, for one) include their cause's text in their own
/// message, and printing it again only doubles the line.
fn error_text(e: &anyhow::Error) -> String {
    let mut text = String::new();
    for cause in e.chain() {
        let c = cause.to_string();
        if !text.contains(&c) {
            if !text.is_empty() {
                text.push_str(": ");
            }
            text.push_str(&c);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_told_from_files() {
        for word in ["info", "plot", "import", "help", "--help", "-V"] {
            assert!(is_command(OsStr::new(word)), "{word}");
        }
        for word in ["lab.argos", "plot.csv", "./plot", "--mcp", "--show", "", "Plot"] {
            assert!(!is_command(OsStr::new(word)), "{word}");
        }
    }

    #[test]
    fn causes_already_in_the_message_are_not_repeated() {
        let os = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        #[derive(Debug)]
        struct Wrapped(std::io::Error);
        impl std::fmt::Display for Wrapped {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "cannot read 'a.csv': {}", self.0)
            }
        }
        impl std::error::Error for Wrapped {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                Some(&self.0)
            }
        }
        let e = anyhow::Error::new(Wrapped(os)).context("could not import 'a.csv'");
        assert_eq!(error_text(&e), "could not import 'a.csv': cannot read 'a.csv': file not found");
        let plain = anyhow::anyhow!("inner").context("outer");
        assert_eq!(error_text(&plain), "outer: inner");
    }
}
