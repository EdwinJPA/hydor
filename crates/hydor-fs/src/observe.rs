//! Looks at the destinations of a plan without changing them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use hydor_core::diagnostic::{Code, Diagnostic};
use hydor_core::id::{ContentHash, RelPath, fold_case};
use hydor_core::json::{InvalidJson, JsonPlace};
use hydor_core::reconcile::{BlockReason, Observation, Observed};

use crate::json_edit;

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

/// Reads some places of JSON files that were already looked at.
///
/// # Errors
///
/// Fails if a file exists and cannot be read. One that is not valid JSON is part of the result.
pub fn observe_json<'a>(
    root: &Path,
    observed: &mut Observed,
    places: impl IntoIterator<Item = (&'a RelPath, JsonPlace<'a>)>,
) -> Result<(), Diagnostic> {
    let mut files: BTreeMap<&RelPath, Vec<JsonPlace<'_>>> = BTreeMap::new();
    for (file, place) in places {
        files.entry(file).or_default().push(place);
    }
    for (file, places) in files {
        let Observation::Present(_) = observed.at(file) else {
            continue;
        };
        let bytes = fs::read(root.join(file.as_str())).map_err(|error| io_error(file, &error))?;
        let found = Observation::Present(ContentHash::of(&bytes));
        observed.files.insert(file.clone(), found);
        let content = match std::str::from_utf8(&bytes) {
            Ok(text) => json_edit::read(text, places),
            Err(_) => Err(InvalidJson {
                line: 1,
                column: 1,
                message: "no es UTF-8".to_owned(),
            }),
        };
        observed.json.insert(file.clone(), content);
    }
    Ok(())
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
    for part in destination.parents().chain([destination.clone()]) {
        let Some(found) = metadata(root, &part)? else {
            return Ok(Observation::Absent);
        };
        if found.is_symlink() {
            return Ok(Observation::Blocked(BlockReason::Symlink(part)));
        }
        if let Some(real) = folders.other_case(root, &part)? {
            let (files, folders) = contents(root, &real, &found)?;
            return Ok(Observation::CaseAlias {
                real,
                files,
                folders,
            });
        }
        if part == *destination && found.is_dir() {
            let (files, folders) = contents(root, &part, &found)?;
            return Ok(Observation::Blocked(BlockReason::IsFolder {
                files,
                folders,
            }));
        }
        if part != *destination && !found.is_dir() {
            return Ok(Observation::Blocked(BlockReason::ParentIsFile(part)));
        }
    }
    fs::read(root.join(destination.as_str()))
        .map(|bytes| Observation::Present(ContentHash::of(&bytes)))
}

/// Files and folders at a path, which counts as one of them.
fn contents(
    root: &Path,
    path: &RelPath,
    found: &Metadata,
) -> io::Result<(BTreeSet<RelPath>, BTreeSet<RelPath>)> {
    let mut files = BTreeSet::new();
    let mut folders = BTreeSet::new();
    if found.is_dir() {
        list(root, path, &mut files, &mut folders)?;
    } else {
        files.insert(path.clone());
    }
    Ok((files, folders))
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

/// The folders of a list that exist with exactly that name and without any link on the way.
///
/// # Errors
///
/// Fails if one of them cannot be read.
pub fn existing_folders<'a>(
    root: &Path,
    folders: impl IntoIterator<Item = &'a RelPath>,
) -> Result<BTreeSet<RelPath>, Diagnostic> {
    let mut names = Folders::default();
    let mut existing = BTreeSet::new();
    for folder in folders {
        let found = is_folder(root, folder, &mut names);
        if found.map_err(|error| io_error(folder, &error))? {
            existing.insert(folder.clone());
        }
    }
    Ok(existing)
}

fn is_folder(root: &Path, path: &RelPath, names: &mut Folders) -> io::Result<bool> {
    for part in path.parents().chain([path.clone()]) {
        let found = metadata(root, &part)?;
        if !found.is_some_and(|found| found.is_dir()) || names.other_case(root, &part)?.is_some() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn metadata(root: &Path, path: &RelPath) -> io::Result<Option<Metadata>> {
    match fs::symlink_metadata(root.join(path.as_str())) {
        Ok(found) => Ok(Some(found)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
