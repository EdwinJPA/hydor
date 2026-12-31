//! User-facing diagnostics shared by every crate.

use std::fmt;

use crate::id::ResourceId;

/// Stable identifier of a kind of diagnostic, such as `manifest.not_found`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Code(&'static str);

impl Code {
    /// Declares a code. Codes of a target start with `target.<id>.`.
    pub const fn new(code: &'static str) -> Self {
        Self(code)
    }

    /// The code as it appears in the `--json` output.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for Code {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

/// How serious a diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// The command cannot continue.
    Error,
    /// The command continues, but the user should act.
    Warning,
    /// Nothing to do.
    Info,
}

/// Position inside a text file. Lines and columns start at 1; columns count characters.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Location {
    /// File as the user knows it, with `/` as separator.
    pub file: String,
    /// Line, starting at 1.
    pub line: u32,
    /// Column in characters, starting at 1.
    pub column: u32,
}

impl Location {
    /// Start of a file.
    pub fn start(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            line: 1,
            column: 1,
        }
    }
}

pub(crate) fn saturating_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Something the user must know about their files or about a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// How serious it is.
    pub severity: Severity,
    /// Stable code for integrations.
    pub code: Code,
    /// What happened, in Spanish.
    pub message: String,
    /// What to do about it, in Spanish.
    pub help: Option<String>,
    /// Resource it refers to.
    pub resource: Option<Box<ResourceId>>,
    /// Where it comes from.
    pub location: Option<Location>,
    /// Whether the text at that position could be a secret, and must not be shown.
    pub hides_source: bool,
}

impl Diagnostic {
    /// An error, which always tells the user what to do.
    pub fn error(code: Code, message: impl Into<String>, help: impl Into<String>) -> Self {
        Self::new(Severity::Error, code, message, Some(help.into()))
    }

    /// A warning, which tells the user what to do.
    pub fn warning(code: Code, message: impl Into<String>, help: impl Into<String>) -> Self {
        Self::new(Severity::Warning, code, message, Some(help.into()))
    }

    /// Something worth knowing that needs nothing from the user right now.
    pub fn info(code: Code, message: impl Into<String>, help: impl Into<String>) -> Self {
        Self::new(Severity::Info, code, message, Some(help.into()))
    }

    fn new(
        severity: Severity,
        code: Code,
        message: impl Into<String>,
        help: Option<String>,
    ) -> Self {
        Self {
            severity,
            code,
            message: message.into(),
            help,
            resource: None,
            location: None,
            hides_source: false,
        }
    }

    /// Adds the resource it refers to.
    #[must_use]
    pub fn with_resource(mut self, resource: ResourceId) -> Self {
        self.resource = Some(Box::new(resource));
        self
    }

    /// Keeps the text at its position from being shown.
    #[must_use]
    pub fn hiding_source(mut self) -> Self {
        self.hides_source = true;
        self
    }

    /// Adds the position it comes from.
    #[must_use]
    pub fn at(mut self, location: Location) -> Self {
        self.location = Some(location);
        self
    }
}

/// One or more diagnostics that stopped an operation, at least one of them an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostics(Vec<Diagnostic>);

impl Diagnostics {
    /// The same problems without the positions in a file, which does not have that text yet.
    #[must_use]
    pub fn without_positions_in(mut self, file: &str) -> Self {
        for found in &mut self.0 {
            found.location.take_if(|at| at.file == file);
        }
        self
    }

    /// The diagnostics, sorted by position and code.
    pub fn into_vec(self) -> Vec<Diagnostic> {
        self.0
    }

    /// The diagnostics, sorted by position and code.
    pub fn as_slice(&self) -> &[Diagnostic] {
        &self.0
    }
}

impl From<Diagnostic> for Diagnostics {
    fn from(diagnostic: Diagnostic) -> Self {
        Self(vec![diagnostic])
    }
}

impl fmt::Display for Diagnostics {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, diagnostic) in self.0.iter().enumerate() {
            let separator = if index == 0 { "" } else { "\n" };
            write!(
                formatter,
                "{separator}{}: {}",
                diagnostic.code, diagnostic.message
            )?;
        }
        Ok(())
    }
}

impl std::error::Error for Diagnostics {}

/// A value together with the warnings and notes found while producing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked<T> {
    /// The value.
    pub value: T,
    /// Warnings and notes, never errors.
    pub notes: Vec<Diagnostic>,
}

/// Collects diagnostics so that a reader reports every problem at once.
#[derive(Debug, Default)]
pub struct Findings(Vec<Diagnostic>);

impl Findings {
    /// Takes the value of a result, or keeps its errors.
    pub fn keep_all<T>(&mut self, result: Result<T, Diagnostics>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(errors) => {
                self.0.extend(errors.0);
                None
            }
        }
    }

    /// Keeps the text that any of them points to from being shown.
    pub(crate) fn hide_sources(&mut self) {
        self.0
            .iter_mut()
            .for_each(|found| found.hides_source = true);
    }

    /// Adds a diagnostic.
    pub fn push(&mut self, diagnostic: Diagnostic) {
        self.0.push(diagnostic);
    }

    /// Returns a value or keeps the reason why there is none.
    pub fn keep<T>(&mut self, result: Result<T, Diagnostic>) -> Option<T> {
        result.map_err(|error| self.push(error)).ok()
    }

    /// Keeps the diagnostics of another result and returns its value, if it has one.
    pub fn absorb<T>(&mut self, result: Result<Checked<T>, Diagnostics>) -> Option<T> {
        match result {
            Ok(checked) => {
                self.0.extend(checked.notes);
                Some(checked.value)
            }
            Err(diagnostics) => {
                self.0.extend(diagnostics.0);
                None
            }
        }
    }

    /// Keeps the findings of a resource and says which one they belong to.
    pub fn absorb_for(&mut self, findings: Self, resource: &ResourceId) {
        let found = findings.0.into_iter();
        self.0
            .extend(found.map(|found| found.with_resource(resource.clone())));
    }

    /// Ends the collection. The caller pushes an error whenever `value` is `None`.
    ///
    /// # Errors
    ///
    /// Returns every diagnostic if any of them is an error or there is no value.
    pub fn into_result<T>(mut self, value: Option<T>) -> Result<Checked<T>, Diagnostics> {
        self.0
            .sort_by(|a, b| (&a.location, a.code).cmp(&(&b.location, b.code)));
        let failed = self.0.iter().any(|found| found.severity == Severity::Error);
        match value {
            Some(value) if !failed => Ok(Checked {
                value,
                notes: self.0,
            }),
            _ => Err(Diagnostics(self.0)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: Code = Code::new("test.code");

    #[test]
    fn collects_every_error_in_order() {
        let at = |line| Location {
            file: "a".into(),
            line,
            column: 1,
        };
        let mut findings = Findings::default();
        findings.push(Diagnostic::error(CODE, "segundo", "x").at(at(9)));
        findings.push(Diagnostic::error(CODE, "primero", "x").at(at(2)));
        let messages: Vec<String> = findings
            .into_result(Some(()))
            .unwrap_err()
            .into_vec()
            .into_iter()
            .map(|found| found.message)
            .collect();
        assert_eq!(messages, ["primero", "segundo"]);
    }

    #[test]
    fn warnings_do_not_stop_the_result() {
        let mut findings = Findings::default();
        findings.push(Diagnostic::warning(CODE, "aviso", "x"));
        let checked = findings.into_result(Some(7)).unwrap();
        assert_eq!((checked.value, checked.notes.len()), (7, 1));
    }
}
