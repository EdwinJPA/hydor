//! Use cases: one per command. They neither print nor ask.

pub(crate) mod add;
pub(crate) mod clean;
pub(crate) mod init;
pub(crate) mod plan;
pub(crate) mod project;
pub(crate) mod status;
pub(crate) mod sync;
pub(crate) mod update;

use std::collections::BTreeMap;
use std::path::PathBuf;

use hydor_core::diagnostic::{Code, Diagnostic, Diagnostics};
use hydor_core::reconcile::PLAN_CHANGED;

/// Folders that a command works with.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    /// Root of the project.
    pub(crate) root: PathBuf,
    /// Where Hydor keeps data of the user, if there is such a folder.
    pub(crate) data: Option<PathBuf>,
    /// Where Hydor keeps what it downloads, if there is such a folder.
    pub(crate) cache: Option<PathBuf>,
    /// Where the user keeps what they change in every project, if there is such a folder.
    pub(crate) config: Option<PathBuf>,
    /// Whether git can ask the user for a password.
    pub(crate) has_person: bool,
    /// Profile to use instead of the one of the manifest.
    pub(crate) profile: Option<String>,
}

/// Result of a command.
#[derive(Debug)]
pub(crate) struct Outcome<T> {
    /// What it produced, if it got that far.
    pub(crate) data: Option<T>,
    /// Errors, warnings and notes.
    pub(crate) diagnostics: Vec<Diagnostic>,
    /// Text of the files that the diagnostics point to.
    pub(crate) sources: BTreeMap<String, String>,
    /// How the process ends.
    pub(crate) exit: Exit,
}

/// How the process ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Exit {
    Success,
    Failure,
    Changes,
    Blocked,
}

impl Exit {
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::Failure => 1,
            Self::Changes => 2,
            Self::Blocked => 3,
        }
    }

    /// Exit of an operation that failed, or whose destination changed after planning.
    pub(crate) fn of_failure(code: Code) -> Self {
        if code == PLAN_CHANGED {
            Self::Blocked
        } else {
            Self::Failure
        }
    }

    pub(crate) fn is_ok(self) -> bool {
        matches!(self, Self::Success | Self::Changes)
    }
}

impl<T> Outcome<T> {
    /// A command that produced its result.
    pub(crate) fn finished(data: T, diagnostics: Vec<Diagnostic>, exit: Exit) -> Self {
        Self {
            data: Some(data),
            diagnostics,
            sources: BTreeMap::new(),
            exit,
        }
    }

    /// A command that stopped before producing anything.
    pub(crate) fn failed(diagnostics: Diagnostics) -> Self {
        Self {
            data: None,
            diagnostics: diagnostics.into_vec(),
            sources: BTreeMap::new(),
            exit: Exit::Failure,
        }
    }
}
