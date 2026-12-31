//! `hydor init`: the smallest manifest that works.

use std::fs::OpenOptions;
use std::io::{self, Write};

use hydor_core::diagnostic::{Diagnostic, Diagnostics};
use hydor_core::manifest;
use hydor_fs::manifest_edit::INITIAL_MANIFEST;
use hydor_fs::observe::IO;

use super::project::MANIFEST_FILE;
use super::{Exit, Outcome, Place};

/// Creates the manifest, unless there is one.
pub(crate) fn run(place: &Place) -> Outcome<()> {
    match create(place) {
        Ok(()) => Outcome::finished((), Vec::new(), Exit::Success),
        Err(error) => Outcome::failed(Diagnostics::from(error)),
    }
}

fn create(place: &Place) -> Result<(), Diagnostic> {
    let path = place.root.join(MANIFEST_FILE);
    let file = OpenOptions::new().write(true).create_new(true).open(path);
    let done = file.and_then(|mut file| file.write_all(INITIAL_MANIFEST.as_bytes()));
    done.map_err(|error| match error.kind() {
        io::ErrorKind::AlreadyExists => Diagnostic::error(
            manifest::ALREADY_EXISTS,
            format!("ya hay un `{MANIFEST_FILE}`"),
            "añade packs con `hydor add <carpeta o repositorio>`",
        ),
        _ => Diagnostic::error(
            IO,
            format!("no se puede crear `{MANIFEST_FILE}`: {error}"),
            "comprueba que la carpeta existe y sus permisos",
        ),
    })
}
