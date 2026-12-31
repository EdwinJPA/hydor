//! Entry point of the `hydor` binary.

use std::process::ExitCode;

fn main() -> ExitCode {
    hydor_cli::run(std::env::args_os().skip(1))
}
