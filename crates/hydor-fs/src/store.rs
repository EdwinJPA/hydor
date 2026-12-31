//! Files of Hydor in the project, and the lock that keeps two runs apart.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;
use std::thread;
use std::time::Duration;

use hydor_core::diagnostic::{Code, Diagnostic};

use hydor_core::reconcile::BLOCKED_PATH;

use crate::atomic;
use crate::observe::IO;

/// Folder of Hydor in the project.
pub const FOLDER: &str = ".hydor";
/// What Hydor registered.
pub const STATE_FILE: &str = ".hydor/state.json";
/// Held while a run changes the project.
const SYNC_FILE: &str = ".hydor/sync.lock";
/// Next state, before it takes the place of the other one.
pub(crate) const STATE_TEMP: &str = ".hydor/state.tmp";
/// Next lock, before it takes the place of the other one.
pub(crate) const LOCK_TEMP: &str = ".hydor/lock.tmp";
/// Next `.worktreeinclude`, before it takes the place of the other one.
pub(crate) const BLOCK_TEMP: &str = ".hydor/block.tmp";
/// Next manifest, before it takes the place of the other one.
const MANIFEST_TEMP: &str = ".hydor/manifest.tmp";
/// What the team wants.
pub const MANIFEST_FILE: &str = "hydor.toml";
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
    check_links(root, path)?;
    match fs::read(root.join(path)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Diagnostic::error(
            IO,
            format!("no se puede leer `{path}`: {error}"),
            "comprueba sus permisos",
        )),
    }
}

/// Checks that no link leads a path of the project somewhere else.
fn check_links(root: &Path, path: &str) -> Result<(), Diagnostic> {
    let folders = path.match_indices('/').map(|(end, _)| &path[..end]);
    let mut parts = folders.chain([path]);
    let link = parts.find(|part| {
        let found = fs::symlink_metadata(root.join(part));
        found.is_ok_and(|found| found.is_symlink())
    });
    match link {
        None => Ok(()),
        Some(link) => Err(Diagnostic::error(
            BLOCKED_PATH,
            format!("`{link}` es un enlace"),
            "sustitúyelo por el archivo o la carpeta real",
        )),
    }
}

/// Writes `hydor.lock`. The caller has the right to change the project.
///
/// # Errors
///
/// Fails if it cannot be written.
pub fn write_lock(root: &Path, text: &str) -> Result<(), Diagnostic> {
    let done = atomic::replace(&root.join(LOCK_FILE), &root.join(LOCK_TEMP), text);
    done.map_err(|error| write_error(LOCK_FILE, &error))
}

/// Writes `hydor.toml`. The caller has the right to change the project.
///
/// # Errors
///
/// Fails if it cannot be written.
pub fn write_manifest(root: &Path, text: &str) -> Result<(), Diagnostic> {
    let done = atomic::replace_kept(&root.join(MANIFEST_FILE), &root.join(MANIFEST_TEMP), text);
    done.map_err(|error| write_error(MANIFEST_FILE, &error))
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
    let is_folder = is_folder_or_nothing(root).map_err(|error| write_error(FOLDER, &error))?;
    if is_folder {
        Ok(())
    } else {
        Err(not_a_folder())
    }
}

fn not_a_folder() -> Diagnostic {
    Diagnostic::error(
        BLOCKED_PATH,
        format!("`{FOLDER}` no es una carpeta del proyecto"),
        "bórralo y repite la orden",
    )
}

fn is_folder_or_nothing(root: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(root.join(FOLDER)) {
        Ok(metadata) => Ok(metadata.is_dir()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error),
    }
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
        let locked = || {
            Diagnostic::error(
                LOCKED,
                "otra ejecución de Hydor está cambiando este proyecto",
                "espera a que termine y repite la orden",
            )
        };
        let mut failure = locked();
        for _ in 0..ATTEMPTS {
            let folder = is_folder_or_nothing(root);
            if matches!(folder, Ok(false)) {
                return Err(not_a_folder());
            }
            check_links(root, SYNC_FILE)?;
            let file = match folder.and_then(|_| {
                fs::create_dir_all(root.join(FOLDER))?;
                open(&root.join(SYNC_FILE))
            }) {
                Ok(file) => file,
                Err(error) if was_removed(&error) => continue,
                Err(error) if atomic::is_busy(&error) => {
                    failure = if atomic::is_denied(&error) {
                        write_error(SYNC_FILE, &error)
                    } else {
                        locked()
                    };
                    thread::sleep(PAUSE);
                    continue;
                }
                Err(error) => return Err(write_error(SYNC_FILE, &error)),
            };
            match file.try_lock() {
                Ok(()) if is_deleted(&file) => {}
                Ok(()) => return Ok(Self { file }),
                Err(TryLockError::WouldBlock) => return Err(locked()),
                Err(TryLockError::Error(error)) => return Err(write_error(SYNC_FILE, &error)),
            }
        }
        Err(failure)
    }

    /// Gives it back. If there is no state, it also removes what Hydor left in its folder, and the
    /// folder if it is empty.
    pub fn release(self, root: &Path) {
        if root.join(STATE_FILE).exists() {
            return;
        }
        for temp in [STATE_TEMP, LOCK_TEMP, BLOCK_TEMP, MANIFEST_TEMP] {
            let _ = fs::remove_file(root.join(temp));
        }
        remove_lock(self.file, &root.join(SYNC_FILE));
        let _ = fs::remove_dir(root.join(FOLDER));
    }
}

/// Whoever had already opened the file finds out that it was deleted.
#[cfg(unix)]
fn remove_lock(lock: File, file: &Path) {
    let _ = fs::remove_file(file);
    drop(lock);
}

/// It cannot be deleted while somebody has it open, so whoever takes it next keeps it.
#[cfg(not(unix))]
fn remove_lock(lock: File, file: &Path) {
    drop(lock);
    let _ = fs::remove_file(file);
}

/// Does something while nobody else can do the same. Others wait: it takes a moment.
pub(crate) fn exclusively<T>(path: &Path, work: impl FnOnce() -> T) -> io::Result<T> {
    let mut failure = io::Error::from(io::ErrorKind::ResourceBusy);
    for _ in 0..ATTEMPTS * 10 {
        match open(path) {
            Ok(file) => match file.try_lock() {
                Ok(()) if is_deleted(&file) => continue,
                Ok(()) => {
                    let result = work();
                    remove_lock(file, path);
                    return Ok(result);
                }
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(error)) => return Err(error),
            },
            Err(error) if atomic::is_busy(&error) => failure = error,
            Err(error) => return Err(error),
        }
        thread::sleep(PAUSE);
    }
    Err(failure)
}

/// Whether another run removed the folder at the same time. If it could not be created because it
/// exists, it is no longer there: [`check_folder`] rejects anything else. macOS says that the
/// argument is not valid when the folder disappears while the file is being created.
fn was_removed(error: &io::Error) -> bool {
    let kinds = [io::ErrorKind::NotFound, io::ErrorKind::AlreadyExists];
    kinds.contains(&error.kind())
        || (cfg!(target_os = "macos") && error.kind() == io::ErrorKind::InvalidInput)
}

/// Times that a run tries to take the lock while others delete it.
const ATTEMPTS: u32 = 20;
/// Time between two of them.
const PAUSE: Duration = Duration::from_millis(20);

fn open(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const READ_AND_WRITE_BUT_NOT_DELETE: u32 = 1 | 2;
        options.share_mode(READ_AND_WRITE_BUT_NOT_DELETE);
    }
    options.open(path)
}

#[cfg(unix)]
fn is_deleted(file: &File) -> bool {
    use std::os::unix::fs::MetadataExt;
    file.metadata().is_ok_and(|metadata| metadata.nlink() == 0)
}

#[cfg(not(unix))]
fn is_deleted(_file: &File) -> bool {
    false
}
