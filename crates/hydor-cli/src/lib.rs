//! Command line of Hydor.

mod app;
mod args;
mod ui;

use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

use hydor_core::diagnostic::Code;

use crate::args::{Command, Parsed};

/// The command line has a mistake.
pub const USAGE: Code = Code::new("cli.usage");
/// A resource runs commands or widens permissions, and this version cannot ask for approval.
pub const NEEDS_TRUST: Code = Code::new("target.claude.needs_trust");

/// Every code of this crate.
pub const CODES: &[Code] = &[USAGE, NEEDS_TRUST];

/// Runs the command line and returns the exit code of the process.
pub fn run(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let args: Vec<OsString> = args.into_iter().collect();
    let (printed, code) = match args::parse(&args) {
        Parsed::Information(text) => (print(&text, ""), 0),
        Parsed::Mistake {
            json,
            command,
            error,
        } => {
            let outcome = app::Outcome::<app::plan::Report>::failed(error.into());
            let code = outcome.exit.code();
            (show(command, &outcome, json, false), code)
        }
        Parsed::Run(cli) => match cli.command {
            Command::Plan(options) => {
                let outcome = app::plan::run(&cli.project, options.check);
                let code = outcome.exit.code();
                (show(Some("plan"), &outcome, cli.json, cli.no_color), code)
            }
        },
    };
    printed.map_or(ExitCode::FAILURE, |()| ExitCode::from(code))
}

fn show(
    command: Option<&str>,
    outcome: &app::Outcome<app::plan::Report>,
    json: bool,
    no_color: bool,
) -> io::Result<()> {
    if json {
        return print(&ui::json::plan(command, outcome)?, "");
    }
    let color = |is_terminal| !no_color && is_terminal && ui::style::is_supported();
    let report = outcome.data.as_ref();
    let text = report.map(|report| ui::text::plan(report, color(io::stdout().is_terminal())));
    let errors = ui::diagnostics::render(outcome, color(io::stderr().is_terminal()));
    print(&text.unwrap_or_default(), &errors)
}

fn print(output: &str, errors: &str) -> io::Result<()> {
    io::stdout().write_all(output.as_bytes())?;
    io::stderr().write_all(errors.as_bytes())
}
