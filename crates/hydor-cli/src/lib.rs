//! Command line of Hydor.

mod app;
mod args;
mod ui;

use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

use hydor_core::diagnostic::Code;
use serde::Serialize;
use tracing::level_filters::LevelFilter;

use crate::app::Outcome;
use crate::args::{Cli, Command, Parsed};

/// The command line has a mistake.
pub const USAGE: Code = Code::new("cli.usage");
/// `--force` names something that is not a destination of the project.
pub const UNKNOWN_DESTINATION: Code = Code::new("cli.unknown_destination");
/// A resource runs commands or widens permissions, and this version cannot ask for approval.
pub const NEEDS_TRUST: Code = Code::new("target.claude.needs_trust");

/// Every code of this crate.
pub const CODES: &[Code] = &[USAGE, UNKNOWN_DESTINATION, NEEDS_TRUST];

/// Runs the command line and returns the exit code of the process.
pub fn run(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let args: Vec<OsString> = args.into_iter().collect();
    let done = match args::parse(&args) {
        Parsed::Information(text) => print(&text, "").map(|()| 0),
        Parsed::Mistake {
            json,
            command,
            error,
        } => {
            let shown = Shown {
                command,
                json,
                no_color: args.iter().any(|arg| arg == "--no-color"),
            };
            shown.print::<(), ()>(
                &Outcome::failed(error.into()),
                |()| (),
                |(), _| String::new(),
            )
        }
        Parsed::Run(cli) => run_command(&cli),
    };
    done.map_or(ExitCode::FAILURE, ExitCode::from)
}

fn run_command(cli: &Cli) -> io::Result<u8> {
    start_log(cli.verbose);
    let shown = Shown {
        command: Some(cli.command.name()),
        json: cli.json,
        no_color: cli.no_color,
    };
    let root = &cli.project;
    match &cli.command {
        Command::Plan(options) => {
            let outcome = app::plan::run(root, options.check, options.diff);
            shown.print(&outcome, ui::json::plan, ui::text::plan)
        }
        Command::Sync(options) => {
            let outcome = app::sync::run(root, options.expect_plan.as_deref(), &options.force());
            shown.print(&outcome, ui::json::sync, ui::text::sync)
        }
        Command::Status => {
            let outcome = app::status::run(root);
            shown.print(&outcome, ui::json::status, ui::text::status)
        }
        Command::Clean(options) => {
            let outcome = app::clean::run(root, options.force);
            shown.print(&outcome, ui::json::clean, ui::text::clean)
        }
    }
}

fn start_log(verbose: u8) {
    let level = match verbose {
        0 => return,
        1 => LevelFilter::INFO,
        _ => LevelFilter::DEBUG,
    };
    tracing_subscriber::fmt()
        .with_max_level(level)
        .with_writer(io::stderr)
        .with_ansi(false)
        .without_time()
        .with_target(false)
        .init();
}

/// How the result of a command is shown.
struct Shown {
    command: Option<&'static str>,
    json: bool,
    no_color: bool,
}

impl Shown {
    fn print<T, V: Serialize>(
        &self,
        outcome: &Outcome<T>,
        view: impl Fn(&T) -> V,
        text: impl Fn(&T, bool) -> String,
    ) -> io::Result<u8> {
        let data = outcome.data.as_ref();
        if self.json {
            let data = data.map(view);
            print(&ui::json::envelope(self.command, outcome, data)?, "")?;
        } else {
            let output = data.map(|data| text(data, self.color(io::stdout().is_terminal())));
            let color = self.color(io::stderr().is_terminal());
            let errors = ui::diagnostics::render(outcome, color);
            print(&output.unwrap_or_default(), &errors)?;
        }
        Ok(outcome.exit.code())
    }

    fn color(&self, is_terminal: bool) -> bool {
        ui::style::is_enabled(is_terminal, self.no_color, ui::style::is_set)
    }
}

fn print(output: &str, errors: &str) -> io::Result<()> {
    io::stdout().write_all(output.as_bytes())?;
    io::stderr().write_all(errors.as_bytes())
}
