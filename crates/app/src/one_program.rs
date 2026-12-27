//! One program for everything: `argos-app plot ...` is the command line, `argos-app mcp ...` the MCP server, and anything
//! else opens the window. The command names cannot be mistaken for files unless a file has no extension and the name of
//! a command; `./plot` opens such a file.

use std::ffi::OsString;
use std::process::ExitCode;

#[derive(Debug, PartialEq)]
enum Mode {
    Window,
    Commands,
    Mcp,
}

fn mode(first: Option<&OsString>) -> Mode {
    match first {
        Some(a) if a == "mcp" => Mode::Mcp,
        Some(a) if argos_cli::is_command(a) => Mode::Commands,
        _ => Mode::Window,
    }
}

/// Runs the command line or the MCP server when the arguments ask for it; `None` means: open the window.
pub fn without_window() -> Option<ExitCode> {
    let mut args = std::env::args_os().skip(1).peekable();
    match mode(args.peek()) {
        Mode::Window => None,
        Mode::Commands => {
            use_the_terminal();
            Some(argos_cli::run(std::iter::once(OsString::from("argos")).chain(args)))
        }
        Mode::Mcp => {
            use_the_terminal(); // for `mcp --help`; an assistant gives it pipes, which stay
            Some(argos_mcp::stdio::run(args.skip(1).map(|a| a.to_string_lossy().into_owned())))
        }
    }
}

/// A program with a window has no terminal on Windows, so its output would go nowhere: use the terminal it was started
/// from. Output that goes to a file or a pipe stays there.
fn use_the_terminal() {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        if std::io::stdout().as_raw_handle().is_null() {
            // SAFETY: no pointers; it fails without harm when there is no terminal.
            unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_argument_decides() {
        let of = |a: &str| mode(Some(&OsString::from(a)));
        assert_eq!(mode(None), Mode::Window);
        for window in ["lab.argos", "run1.txt", "--mcp", "--show", "--screenshot", "mcp.csv"] {
            assert_eq!(of(window), Mode::Window, "{window}");
        }
        for command in ["plot", "import", "info", "help", "--version"] {
            assert_eq!(of(command), Mode::Commands, "{command}");
        }
        assert_eq!(of("mcp"), Mode::Mcp);
    }
}
