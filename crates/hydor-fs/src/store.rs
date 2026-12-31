//! Files of Hydor in the project, and the lock that keeps two runs apart.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

use hydor_core::diagnostic::{Code, Diagnostic};

use hydor_core::reconcile::BLOCKED_PATH;

use crate::observe::IO;

/// Folder of Hydor in the project.
pub const FOLDER: &str = ".hydor";
/// What Hydor registered.
pub const STATE_FILE: &str = ".hydor/state.json";
/// Held while a run changes the project.
const SYNC_FILE: &str = ".hydor/sync.lock";
/// Exact content of the packs.
pub const LOCK_FILE: &str = "hydor.lock";

/// Another run is changing the project.
pub const LOCKED: Code = Code::new("fs.locked");

/// Every code of this module.
pub const CODES: &[Code] = &[LOCKED];

/// Reads a file of the project, if it exists.
///
/// # Errors
///
/// Fails if it exists and cannot be read, or is a link: its content could be of another project.
pub fn read(root: &Path, path: &str) -> Result<Option<Vec<u8>>, Diagnostic> {
    let full = root.join(path);
    if fs::symlink_metadata(&full).is_ok_and(|metadata| metadata.is_symlink()) {
        return Err(Diagnostic::error(
            BLOCKED_PATH,
            format!("`{path}` es un enlace simbólico"),
            "sustitúyelo por el archivo real",
        ));
    }
    match fs::read(full) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Diagnostic::error(
            IO,
            format!("no se puede leer `{path}`: {error}"),
            "comprueba sus permisos",
        )),
    }
}

/// Explains that a file of Hydor cannot be written.
pub(crate) fn write_error(path: &str, error: &io::Error) -> Diagnostic {
    Diagnostic::error(
        IO,
        format!("no se puede escribir `{path}`: {error}"),
        "comprueba los permisos y que ningún programa lo tenga abierto",
    )
}

/// Checks that the folder of Hydor does not lead out of the project.
pub(crate) fn check_folder(root: &Path) -> Result<(), Diagnostic> {
    let is_folder = match fs::symlink_metadata(root.join(FOLDER)) {
        Ok(metadata) => metadata.is_dir(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => true,
        Err(error) => return Err(write_error(FOLDER, &error)),
    };
    if is_folder {
        return Ok(());
    }
    Err(Diagnostic::error(
        BLOCKED_PATH,
        format!("`{FOLDER}` no es una carpeta del proyecto"),
        "bórralo y repite la orden",
    ))
}

/// Exclusive right to change a project. The system releases it if the process dies.
#[derive(Debug)]
pub struct ProjectLock {
    file: File,
}

impl ProjectLock {
    /// Takes the right to change a project, without waiting.
    ///
    /// # Errors
    ///
    /// Fails if another process has it or the file cannot be created.
    pub fn acquire(root: &Path) -> Result<Self, Diagnostic> {
        check_folder(root)?;
        let open = fs::create_dir_all(root.join(FOLDER)).and_then(|()| {
            let mut options = OpenOptions::new();
            options.create(true).truncate(false).write(true);
            options.open(root.join(SYNC_FILE))
        });
        let file = open.map_err(|error| write_error(SYNC_FILE, &error))?;
        match file.try_lock() {
            Ok(()) => Ok(Self { file }),
            Err(TryLockError::WouldBlock) => Err(Diagnostic::error(
                LOCKED,
                "otra ejecución de Hydor está cambiando este proyecto",
                "espera a que termine y repite la orden",
            )),
            Err(TryLockError::Error(error)) => Err(write_error(SYNC_FILE, &error)),
        }
    }

    /// Gives it back and removes the folder of Hydor if it holds nothing else. If another run
    /// starts in between, the folder is not empty and it stays.
    pub fn release(self, root: &Path) {
        drop(self.file);
        if !root.join(STATE_FILE).exists() {
            let removed = fs::remove_file(root.join(SYNC_FILE));
            let _ = removed.and_then(|()| fs::remove_dir(root.join(FOLDER)));
        }
    }
}
