//! Command line of Hydor.

mod app;
mod args;
mod ui;

use std::env;
use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use etcetera::{BaseStrategy, choose_base_strategy};
use hydor_core::diagnostic::Code;
use hydor_core::trust::TrustRequest;
use serde::Serialize;
use tracing::level_filters::LevelFilter;

use crate::app::{Outcome, Place};
use crate::args::{Cli, Command, Parsed};

/// The command line has a mistake.
pub const USAGE: Code = Code::new("cli.usage");
/// `--force` names something that is not a destination of the project.
pub const UNKNOWN_DESTINATION: Code = Code::new("cli.unknown_destination");
/// `--approve` names something that is not a resource of the project.
pub const UNKNOWN_RESOURCE: Code = Code::new("cli.unknown_resource");
/// A repository is added without saying which version.
pub const MISSING_REFERENCE: Code = Code::new("cli.missing_reference");
/// A pack cannot have the name of its folder or repository.
pub const INVALID_NAME: Code = Code::new("cli.invalid_name");
/// There is no folder for the data of the user.
pub const INVALID_DATA_FOLDER: Code = Code::new("cli.invalid_data_folder");

/// Every code of this crate.
pub const CODES: &[Code] = &[
    USAGE,
    UNKNOWN_DESTINATION,
    UNKNOWN_RESOURCE,
    MISSING_REFERENCE,
    INVALID_NAME,
    INVALID_DATA_FOLDER,
];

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
    let has_person = !cli.json && io::stdin().is_terminal() && io::stderr().is_terminal();
    let usual = choose_base_strategy().ok();
    let place = &Place {
        root: cli.project.clone(),
        data: own_folder("HYDOR_DATA_DIR", usual.as_ref().map(BaseStrategy::data_dir)),
        cache: own_folder(
            "HYDOR_CACHE_DIR",
            usual.as_ref().map(BaseStrategy::cache_dir),
        ),
        config: own_folder(
            "HYDOR_CONFIG_DIR",
            usual.as_ref().map(BaseStrategy::config_dir),
        ),
        has_person,
        profile: cli.profile.clone(),
    };
    match &cli.command {
        Command::Init => {
            let outcome = app::init::run(place);
            shown.print(&outcome, |()| ui::json::init(), |(), _| ui::text::init())
        }
        Command::Add(options) => {
            let outcome = app::add::run(place, &options.request());
            shown.print(&outcome, ui::json::add, ui::text::add)
        }
        Command::Plan(options) => {
            let outcome = app::plan::run(place, options.check, options.diff);
            shown.print(&outcome, ui::json::plan, ui::text::plan)
        }
        Command::Sync(options) => {
            let color = shown.color(io::stderr().is_terminal());
            let mut ask = |request: &TrustRequest| {
                let answer =
                    ui::trust::ask(request, &mut io::stdin().lock(), &mut io::stderr(), color);
                answer.unwrap_or(false)
            };
            let outcome = app::sync::run(
                place,
                app::sync::Options {
                    expected_plan: options.expect_plan.as_deref(),
                    force: &options.force(),
                    approve: &options.approve,
                    approve_all: options.yes,
                    ask: has_person.then_some(&mut ask),
                },
            );
            shown.print(&outcome, ui::json::sync, ui::text::sync)
        }
        Command::Update(options) => {
            let outcome = app::update::run(place, options.pack.as_deref());
            shown.print(&outcome, ui::json::update, ui::text::update)
        }
        Command::Status(options) => {
            let outcome = app::status::run(place, options.check_updates);
            shown.print(&outcome, ui::json::status, ui::text::status)
        }
        Command::Clean(options) => {
            let outcome = app::clean::run(place, options.force);
            shown.print(&outcome, ui::json::clean, ui::text::clean)
        }
    }
}

/// Folder of the user for Hydor: the one of a variable, or the usual one of the system.
fn own_folder(variable: &str, usual: Option<PathBuf>) -> Option<PathBuf> {
    let own = env::var_os(variable).filter(|value| !value.is_empty());
    own.map(PathBuf::from)
        .or_else(|| usual.map(|usual| usual.join("hydor")))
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
