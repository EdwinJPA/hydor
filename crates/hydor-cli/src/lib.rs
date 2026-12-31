//! Command line of Hydor.

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

/// Runs the command line and returns the exit code of the process.
pub fn run(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let args: Vec<OsString> = args.into_iter().collect();
    let (written, code) = if args == ["--version"] {
        let version = env!("CARGO_PKG_VERSION");
        (writeln!(io::stdout(), "hydor {version}"), ExitCode::SUCCESS)
    } else {
        (
            writeln!(io::stderr(), "uso: hydor --version"),
            ExitCode::FAILURE,
        )
    };
    written.map_or(ExitCode::FAILURE, |()| code)
}
