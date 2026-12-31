//! Approvals of the user for one project, outside of it: a repository could bring them already set.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use hydor_core::diagnostic::Diagnostic;
use hydor_core::document::SourceText;
use hydor_core::id::{ContentHash, fold_case};
use hydor_core::trust::Approvals;

use crate::atomic;
use crate::observe::IO;
use crate::store::write_error;

/// File with the approvals of one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalStore {
    file: PathBuf,
    project: String,
}

impl ApprovalStore {
    /// Finds the file of a project inside the folder where Hydor keeps data of the user.
    ///
    /// # Errors
    ///
    /// Fails if the project has no real path.
    pub fn new(data: &Path, root: &Path) -> Result<Self, Diagnostic> {
        let real = fs::canonicalize(root).map_err(|error| {
            Diagnostic::error(
                IO,
                format!("no se puede usar `{}`: {error}", root.display()),
                "comprueba la ruta del proyecto y sus permisos",
            )
        })?;
        let project = portable(&real.to_string_lossy());
        let hash = ContentHash::of(project.as_bytes()).to_string();
        let name = hash.trim_start_matches("sha256:");
        Ok(Self {
            file: data.join("approvals").join(format!("{name}.json")),
            project,
        })
    }

    /// Reads what the user approved, or nothing if there is no file.
    ///
    /// # Errors
    ///
    /// Fails if it cannot be read or is not valid.
    pub fn read(&self) -> Result<Approvals, Diagnostic> {
        let file = self.file.display().to_string();
        match fs::read(&self.file) {
            Ok(bytes) => Approvals::parse(&SourceText {
                file,
                text: String::from_utf8_lossy(&bytes).into_owned(),
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Approvals::default()),
            Err(error) => Err(Diagnostic::error(
                IO,
                format!("no se puede leer `{file}`: {error}"),
                "comprueba sus permisos",
            )),
        }
    }

    /// Replaces what the user approved. Without any approval there is no file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written.
    pub fn write(&self, approvals: &Approvals) -> Result<(), Diagnostic> {
        self.store(approvals)
            .map_err(|error| write_error(&self.file.display().to_string(), &error))
    }

    fn store(&self, approvals: &Approvals) -> io::Result<()> {
        if approvals.is_empty() {
            return match atomic::remove(&self.file) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            };
        }
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        let text = approvals.to_json(&self.project)?;
        atomic::replace(&self.file, &self.file.with_extension("tmp"), &text)
    }
}

/// Path with `/`, without the prefix that Windows adds to real paths and with its drive in upper
/// case.
fn portable(path: &str) -> String {
    if !cfg!(windows) {
        return path.to_owned();
    }
    let path = match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_owned(),
    };
    let path = path.replace('\\', "/");
    match path.split_once(':') {
        Some((drive, rest)) => format!("{}:{rest}", fold_case(drive).to_uppercase()),
        None => path,
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn the_same_project_always_has_the_same_path() {
        for (real, expected) in [
            (r"\\?\d:\Repos\App", "D:/Repos/App"),
            (r"\\?\D:\Repos\App", "D:/Repos/App"),
            (r"\\?\UNC\host\share\app", "//host/share/app"),
        ] {
            assert_eq!(portable(real), expected);
        }
    }
}
