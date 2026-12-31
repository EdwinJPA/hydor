//! Arguments of the command line, with help and mistakes in Spanish.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{ArgAction, Args, Parser, Subcommand};
use hydor_core::diagnostic::Diagnostic;

use crate::USAGE;

const HELP: &str = "{about}\n\nUso: {usage}\n\n{all-args}\n";

#[derive(Debug, Parser)]
#[command(
    name = "hydor",
    version,
    about = "Ambienta proyectos para agentes de IA desde hydor.toml",
    help_template = HELP,
    override_usage = "hydor [OPCIONES] <COMANDO>",
    subcommand_help_heading = "Comandos",
    next_help_heading = "Opciones",
    disable_help_flag = true,
    disable_version_flag = true,
    disable_help_subcommand = true
)]
pub(crate) struct Cli {
    /// Raíz del proyecto; por defecto, el directorio actual
    #[arg(
        long,
        global = true,
        value_name = "RUTA",
        default_value = ".",
        hide_default_value = true
    )]
    pub(crate) project: PathBuf,
    /// Salida para otras herramientas
    #[arg(long, global = true)]
    pub(crate) json: bool,
    /// Sin colores
    #[arg(long, global = true)]
    pub(crate) no_color: bool,
    /// Muestra esta ayuda
    #[arg(short, long, global = true, action = ArgAction::Help)]
    help: Option<bool>,
    /// Muestra la versión
    #[arg(short = 'V', long, action = ArgAction::Version)]
    version: Option<bool>,
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Muestra qué cambiaría, sin escribir nada
    #[command(help_template = HELP, override_usage = "hydor plan [OPCIONES]", next_help_heading = "Opciones")]
    Plan(PlanArgs),
}

#[derive(Debug, Args)]
pub(crate) struct PlanArgs {
    /// Sale con código 2 si hay cambios y con 3 si hay conflictos
    #[arg(long)]
    pub(crate) check: bool,
}

/// What the user asked for.
pub(crate) enum Parsed {
    /// Help or version.
    Information(String),
    /// Something that the command line does not accept.
    Mistake {
        json: bool,
        command: Option<&'static str>,
        error: Diagnostic,
    },
    /// A command.
    Run(Cli),
}

/// Reads the arguments, without the name of the program.
pub(crate) fn parse(args: &[OsString]) -> Parsed {
    let program = OsString::from("hydor");
    let error = match Cli::try_parse_from(std::iter::once(&program).chain(args)) {
        Ok(cli) => return Parsed::Run(cli),
        Err(error) => error,
    };
    match error.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
            Parsed::Information(error.to_string())
        }
        kind => Parsed::Mistake {
            json: args.iter().any(|arg| arg == "--json"),
            command: args.iter().any(|arg| arg == "plan").then_some("plan"),
            error: Diagnostic::error(
                USAGE,
                explain(kind, &error),
                "ejecuta `hydor --help` para ver los comandos y las opciones",
            ),
        },
    }
}

fn explain(kind: ErrorKind, error: &clap::Error) -> String {
    let context = |kind| match error.get(kind) {
        Some(ContextValue::String(text)) => text.clone(),
        Some(ContextValue::Strings(texts)) => texts.join(", "),
        _ => String::new(),
    };
    match kind {
        ErrorKind::MissingSubcommand | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            "falta el comando".to_owned()
        }
        ErrorKind::InvalidSubcommand => {
            let name = context(ContextKind::InvalidSubcommand);
            format!("el comando `{name}` no existe")
        }
        ErrorKind::UnknownArgument => {
            let name = context(ContextKind::InvalidArg);
            format!("la opción o el argumento `{name}` no existe")
        }
        ErrorKind::MissingRequiredArgument => {
            format!("falta {}", context(ContextKind::InvalidArg))
        }
        ErrorKind::ArgumentConflict => {
            let name = context(ContextKind::InvalidArg);
            format!("`{name}` no se puede repetir ni combinar así")
        }
        _ => {
            let name = context(ContextKind::InvalidArg);
            format!("el valor de `{name}` falta o no es válido")
        }
    }
}
