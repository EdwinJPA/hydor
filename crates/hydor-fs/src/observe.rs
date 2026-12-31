//! Looks at the destinations of a plan without changing them.

use std::fs::{self, Metadata};
use std::io;
use std::path::Path;

use hydor_core::diagnostic::{Code, Diagnostic, Diagnostics};
use hydor_core::id::{ContentHash, RelPath};
use hydor_core::reconcile::{BlockReason, Observation, Observed};

/// A file or folder of the project cannot be read or written.
pub const IO: Code = Code::new("fs.io");

/// Every code of this module.
pub const CODES: &[Code] = &[IO];

/// Looks at each destination inside the project.
///
/// # Errors
///
/// Fails if a destination exists and cannot be read.
pub fn observe<'a>(
    root: &Path,
    destinations: impl IntoIterator<Item = &'a RelPath>,
) -> Result<Observed, Diagnostics> {
    let mut observed = Observed::default();
    for destination in destinations {
        let found = look(root, destination).map_err(|error| io_error(destination, &error))?;
        observed.files.insert(destination.clone(), found);
    }
    Ok(observed)
}

/// Explains that a path of the project cannot be read or written.
pub fn io_error(path: &RelPath, error: &io::Error) -> Diagnostic {
    Diagnostic::error(
        IO,
        format!("no se puede usar `{path}`: {error}"),
        "comprueba los permisos y que ningún programa lo tenga abierto",
    )
}

fn look(root: &Path, destination: &RelPath) -> io::Result<Observation> {
    for parent in destination.parents() {
        match metadata(root, &parent)? {
            None => return Ok(Observation::Absent),
            Some(found) if found.is_symlink() => {
                return Ok(Observation::Blocked(BlockReason::Symlink(parent)));
            }
            Some(found) if !found.is_dir() => {
                return Ok(Observation::Blocked(BlockReason::ParentIsFile(parent)));
            }
            Some(_) => {}
        }
    }
    match metadata(root, destination)? {
        None => Ok(Observation::Absent),
        Some(found) if found.is_symlink() => Ok(Observation::Blocked(BlockReason::Symlink(
            destination.clone(),
        ))),
        Some(found) if found.is_dir() => Ok(Observation::Blocked(BlockReason::IsFolder)),
        Some(_) => match real_name(root, destination)? {
            Some(other) => Ok(Observation::CaseAlias(other)),
            None => fs::read(root.join(destination.as_str()))
                .map(|bytes| Observation::Present(ContentHash::of(&bytes))),
        },
    }
}

fn metadata(root: &Path, path: &RelPath) -> io::Result<Option<Metadata>> {
    match fs::symlink_metadata(root.join(path.as_str())) {
        Ok(found) => Ok(Some(found)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn real_name(root: &Path, path: &RelPath) -> io::Result<Option<RelPath>> {
    let (folder, name) = path
        .as_str()
        .rsplit_once('/')
        .map_or(("", path.as_str()), |(folder, name)| (folder, name));
    let mut alias = None;
    for entry in fs::read_dir(root.join(folder))? {
        let found = entry?.file_name().to_string_lossy().into_owned();
        if found == name {
            return Ok(None);
        }
        if found.to_lowercase() == name.to_lowercase() {
            let separator = if folder.is_empty() { "" } else { "/" };
            alias = RelPath::parse(&format!("{folder}{separator}{found}")).ok();
        }
    }
    Ok(alias)
}
