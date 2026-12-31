//! Looks at the destinations of a plan without changing them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use hydor_core::diagnostic::{Code, Diagnostic};
use hydor_core::id::{ContentHash, RelPath, fold_case};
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
) -> Result<Observed, Diagnostic> {
    let mut observed = Observed::default();
    let mut folders = Folders::default();
    for destination in destinations {
        let found = look(root, destination, &mut folders);
        let found = found.map_err(|error| io_error(destination, &error))?;
        observed.files.insert(destination.clone(), found);
    }
    Ok(observed)
}

/// Names inside each folder, by their form without case.
#[derive(Default)]
struct Folders(BTreeMap<PathBuf, BTreeMap<String, BTreeSet<String>>>);

impl Folders {
    /// Name that the disk has for a path, if it only differs in case.
    fn other_case(&mut self, root: &Path, path: &RelPath) -> io::Result<Option<RelPath>> {
        let (folder, name) = match path.as_str().rsplit_once('/') {
            Some((folder, name)) => (root.join(folder), name),
            None => (root.to_owned(), path.as_str()),
        };
        if !self.0.contains_key(&folder) {
            let mut names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            for entry in fs::read_dir(&folder)? {
                let name = entry?.file_name().to_string_lossy().into_owned();
                names.entry(fold_case(&name)).or_default().insert(name);
            }
            self.0.insert(folder.clone(), names);
        }
        let names = self
            .0
            .get(&folder)
            .and_then(|names| names.get(&fold_case(name)));
        let other = names.filter(|names| !names.contains(name));
        let other = other.and_then(BTreeSet::first).and_then(|other| {
            let folder = path.as_str().strip_suffix(name)?;
            RelPath::parse(&format!("{folder}{other}")).ok()
        });
        Ok(other)
    }
}

/// Explains that a path of the project cannot be read or written.
pub fn io_error(path: &RelPath, error: &io::Error) -> Diagnostic {
    Diagnostic::error(
        IO,
        format!("no se puede usar `{path}`: {error}"),
        "comprueba los permisos y que ningún programa lo tenga abierto",
    )
}

fn look(root: &Path, destination: &RelPath, folders: &mut Folders) -> io::Result<Observation> {
    let mut real_parent: Option<RelPath> = None;
    for parent in destination.parents() {
        match metadata(root, &parent)? {
            None => return Ok(real_parent.map_or(Observation::Absent, Observation::CaseAlias)),
            Some(found) if found.is_symlink() => {
                return Ok(Observation::Blocked(BlockReason::Symlink(parent)));
            }
            Some(found) if !found.is_dir() => {
                return Ok(Observation::Blocked(BlockReason::ParentIsFile(parent)));
            }
            Some(_) => {
                real_parent = real_parent.or(folders.other_case(root, &parent)?);
            }
        }
    }
    let Some(found) = metadata(root, destination)? else {
        return Ok(real_parent.map_or(Observation::Absent, Observation::CaseAlias));
    };
    if found.is_symlink() {
        let reason = BlockReason::Symlink(destination.clone());
        return Ok(Observation::Blocked(reason));
    }
    if let Some(real) = real_path(root, destination, folders)? {
        return Ok(Observation::CaseAlias(real));
    }
    if found.is_dir() {
        let mut files = BTreeSet::new();
        let mut inside = BTreeSet::new();
        list(root, destination, &mut files, &mut inside)?;
        return Ok(Observation::Blocked(BlockReason::IsFolder {
            files,
            folders: inside,
        }));
    }
    fs::read(root.join(destination.as_str()))
        .map(|bytes| Observation::Present(ContentHash::of(&bytes)))
}

/// Path with the names that the disk has, if any of them only differs in case.
fn real_path(root: &Path, path: &RelPath, folders: &mut Folders) -> io::Result<Option<RelPath>> {
    let mut real = String::new();
    let mut differs = false;
    for part in path.parents().chain([path.clone()]) {
        let other = folders.other_case(root, &part)?;
        differs |= other.is_some();
        let name = other.unwrap_or(part);
        let name = name.components().last().unwrap_or_default();
        real = if real.is_empty() {
            name.to_owned()
        } else {
            format!("{real}/{name}")
        };
    }
    Ok(RelPath::parse(&real).ok().filter(|_| differs))
}

/// Everything inside a folder. A name that Hydor would not generate counts as the folder itself,
/// which is never one of its files.
fn list(
    root: &Path,
    folder: &RelPath,
    files: &mut BTreeSet<RelPath>,
    folders: &mut BTreeSet<RelPath>,
) -> io::Result<()> {
    folders.insert(folder.clone());
    for entry in fs::read_dir(root.join(folder.as_str()))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        match RelPath::parse(&format!("{folder}/{name}")) {
            Ok(path) if entry.file_type()?.is_dir() => list(root, &path, files, folders)?,
            Ok(path) => {
                files.insert(path);
            }
            Err(_) => {
                files.insert(folder.clone());
            }
        }
    }
    Ok(())
}

/// The folders of a list that exist and are not links.
///
/// # Errors
///
/// Fails if one of them cannot be read.
pub fn existing_folders<'a>(
    root: &Path,
    folders: impl IntoIterator<Item = &'a RelPath>,
) -> Result<BTreeSet<RelPath>, Diagnostic> {
    let mut existing = BTreeSet::new();
    for folder in folders {
        let found = metadata(root, folder).map_err(|error| io_error(folder, &error))?;
        if found.is_some_and(|found| found.is_dir()) {
            existing.insert(folder.clone());
        }
    }
    Ok(existing)
}

fn metadata(root: &Path, path: &RelPath) -> io::Result<Option<Metadata>> {
    match fs::symlink_metadata(root.join(path.as_str())) {
        Ok(found) => Ok(Some(found)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
