//! `argos`: the command line alone, without the desktop app.

fn main() -> std::process::ExitCode {
    argos_cli::run(std::env::args_os())
}
