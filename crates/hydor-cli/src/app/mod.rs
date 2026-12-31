//! Use cases: one per command. They neither print nor ask.

pub(crate) mod plan;

use std::collections::BTreeMap;

use hydor_core::diagnostic::{Diagnostic, Diagnostics};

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

    pub(crate) fn is_ok(self) -> bool {
        matches!(self, Self::Success | Self::Changes)
    }
}

impl<T> Outcome<T> {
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
