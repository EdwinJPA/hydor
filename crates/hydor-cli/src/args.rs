//! Arguments of the command line, with help and mistakes in Spanish.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{ArgAction, ArgGroup, Args, Parser, Subcommand};
use hydor_core::diagnostic::Diagnostic;

use crate::USAGE;
use crate::app::add::Request;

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
        display_order = 100,
        long,
        global = true,
        value_name = "RUTA",
        default_value = ".",
        hide_default_value = true
    )]
    pub(crate) project: PathBuf,
    /// Usa este perfil en lugar del que dice hydor.toml
    #[arg(display_order = 101, long, global = true, value_name = "NOMBRE")]
    pub(crate) profile: Option<String>,
    /// Salida para otras herramientas
    #[arg(display_order = 102, long, global = true)]
    pub(crate) json: bool,
    /// Sin colores
    #[arg(display_order = 103, long, global = true)]
    pub(crate) no_color: bool,
    /// Muestra las etapas; con -vv, también cada operación
    #[arg(display_order = 104, short, long, global = true, action = ArgAction::Count)]
    pub(crate) verbose: u8,
    /// Muestra esta ayuda
    #[arg(display_order = 105, short, long, global = true, action = ArgAction::Help)]
    help: Option<bool>,
    /// Muestra la versión
    #[arg(display_order = 106, short = 'V', long, action = ArgAction::Version)]
    version: Option<bool>,
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Crea un hydor.toml mínimo
    #[command(help_template = HELP, override_usage = "hydor init [OPCIONES]", next_help_heading = "Opciones")]
    Init,
    /// Comprueba un pack y lo añade a hydor.toml
    #[command(help_template = HELP, override_usage = "hydor add [OPCIONES] <FUENTE>", next_help_heading = "Opciones")]
    Add(AddArgs),
    /// Muestra qué cambiaría, sin escribir nada
    #[command(help_template = HELP, override_usage = "hydor plan [OPCIONES]", next_help_heading = "Opciones")]
    Plan(PlanArgs),
    /// Aplica los cambios y registra lo que genera
    #[command(help_template = HELP, override_usage = "hydor sync [OPCIONES]", next_help_heading = "Opciones")]
    Sync(SyncArgs),
    /// Muestra los packs y cómo está cada recurso
    #[command(help_template = HELP, override_usage = "hydor status [OPCIONES]", next_help_heading = "Opciones")]
    Status(StatusArgs),
    /// Busca la versión actual de los packs y cambia solo hydor.lock
    #[command(help_template = HELP, override_usage = "hydor update [OPCIONES] [PACK]", next_help_heading = "Opciones")]
    Update(UpdateArgs),
    /// Borra lo que generó Hydor
    #[command(help_template = HELP, override_usage = "hydor clean [OPCIONES]", next_help_heading = "Opciones")]
    Clean(CleanArgs),
}

const COMMANDS: &[&str] = &["init", "add", "plan", "sync", "status", "update", "clean"];

impl Command {
    /// Name as the user writes it.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Init => "init",
            Self::Add(_) => "add",
            Self::Plan(_) => "plan",
            Self::Sync(_) => "sync",
            Self::Status(_) => "status",
            Self::Update(_) => "update",
            Self::Clean(_) => "clean",
        }
    }
}

#[derive(Debug, Args)]
#[command(group = ArgGroup::new("version").multiple(false))]
pub(crate) struct AddArgs {
    /// Carpeta del pack, o dirección de su repositorio git
    #[arg(value_name = "FUENTE", help_heading = "Argumentos")]
    source: String,
    /// Nombre del pack en este proyecto; por defecto, el de la carpeta o el repositorio
    #[arg(long, value_name = "NOMBRE")]
    name: Option<String>,
    /// Tag del repositorio
    #[arg(long, value_name = "TAG", group = "version")]
    tag: Option<String>,
    /// Commit del repositorio
    #[arg(long, value_name = "COMMIT", group = "version")]
    rev: Option<String>,
    /// Rama del repositorio
    #[arg(long, value_name = "RAMA", group = "version")]
    branch: Option<String>,
    /// Carpeta del pack dentro del repositorio
    #[arg(long, value_name = "CARPETA")]
    subdir: Option<String>,
}

impl AddArgs {
    /// Pack that the user wants.
    pub(crate) fn request(&self) -> Request {
        let versions = [
            ("tag", &self.tag),
            ("rev", &self.rev),
            ("branch", &self.branch),
        ];
        let mut versions = versions.into_iter();
        Request {
            source: self.source.clone(),
            name: self.name.clone(),
            reference: versions.find_map(|(key, value)| Some((key, value.clone()?))),
            subdir: self.subdir.clone(),
        }
    }
}

#[derive(Debug, Args)]
pub(crate) struct PlanArgs {
    /// Sale con código 2 si hay cambios y con 3 si hay conflictos
    #[arg(long)]
    pub(crate) check: bool,
    /// Muestra las líneas que cambian
    #[arg(long)]
    pub(crate) diff: bool,
}

#[derive(Debug, Args)]
pub(crate) struct StatusArgs {
    /// Pregunta a los repositorios si hay versiones nuevas
    #[arg(long)]
    pub(crate) check_updates: bool,
}

#[derive(Debug, Args)]
pub(crate) struct UpdateArgs {
    /// Pack que se actualiza; sin él, todos
    #[arg(value_name = "PACK", help_heading = "Argumentos")]
    pub(crate) pack: Option<String>,
}

#[derive(Debug, Args)]
pub(crate) struct CleanArgs {
    /// Borra también lo adoptado y lo editado a mano
    #[arg(long)]
    pub(crate) force: bool,
}

#[derive(Debug, Args)]
pub(crate) struct SyncArgs {
    /// Aprueba todo lo que ejecuta comandos o amplía permisos, sin preguntar
    #[arg(long)]
    pub(crate) yes: bool,
    /// Aprueba este recurso, por ejemplo harness:skill/review; se puede repetir
    #[arg(long, value_name = "ID", action = ArgAction::Append)]
    pub(crate) approve: Vec<String>,
    /// Falla si el plan actual no tiene este hash
    #[arg(long, value_name = "HASH")]
    pub(crate) expect_plan: Option<String>,
    /// Sobrescribe lo gestionado que se editó a mano; con =DESTINO, solo ese destino, sea de quien sea
    #[arg(long, value_name = "DESTINO", num_args = 0..=1, require_equals = true, action = ArgAction::Append, default_missing_value = MANAGED)]
    force: Vec<String>,
}

/// What `clap` stores for `--force` without a destination. A path cannot contain it.
const MANAGED: &str = "\0";

impl SyncArgs {
    /// Values of `--force`; one without a destination is `None`.
    pub(crate) fn force(&self) -> Vec<Option<String>> {
        let values = self.force.iter();
        let values = values.map(|value| Some(value.clone()).filter(|value| value != MANAGED));
        values.collect()
    }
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
            command: COMMANDS
                .iter()
                .copied()
                .find(|command| args.iter().any(|arg| arg == command)),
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
