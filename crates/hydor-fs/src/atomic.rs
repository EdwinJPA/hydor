//! Files that are either old or new, never half written.

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::Duration;

const ATTEMPTS: u32 = 5;
const PAUSE: Duration = Duration::from_millis(100);

/// Writes a new file next to its destination, with the permissions that it will have.
pub(crate) fn write_temp(
    temp: &Path,
    destination: &Path,
    bytes: &[u8],
    executable: bool,
) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(temp)?;
    file.write_all(bytes)?;
    if let Some(permissions) = permissions(destination, executable)? {
        file.set_permissions(permissions)?;
    }
    file.sync_all()
}

/// Replaces a file with another one of the same volume.
pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    retry(|| fs::rename(from, to))
}

/// Deletes a file.
pub(crate) fn remove(path: &Path) -> io::Result<()> {
    retry(|| fs::remove_file(path))
}

/// Writes a file of Hydor through a temporary one, only if its content changes.
pub(crate) fn replace(path: &Path, temp: &Path, text: &str) -> io::Result<()> {
    if fs::read(path).is_ok_and(|bytes| bytes == text.as_bytes()) {
        return Ok(());
    }
    let mut file = File::create(temp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    rename(temp, path)
}

/// On Windows another program, such as an antivirus, can hold a file for a moment.
fn retry(mut operation: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for _ in 1..ATTEMPTS {
        match operation() {
            Err(error) if cfg!(windows) && error.kind() == io::ErrorKind::PermissionDenied => {
                thread::sleep(PAUSE);
            }
            result => return result,
        }
    }
    operation()
}

#[cfg(unix)]
fn permissions(destination: &Path, executable: bool) -> io::Result<Option<Permissions>> {
    use std::os::unix::fs::PermissionsExt;
    let mode = match fs::metadata(destination) {
        Ok(metadata) => metadata.permissions().mode(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => 0o644,
        Err(error) => return Err(error),
    };
    let mode = if executable { mode | 0o755 } else { mode };
    Ok(Some(Permissions::from_mode(mode)))
}

#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps, reason = "same signature as on Unix")]
fn permissions(_destination: &Path, _executable: bool) -> io::Result<Option<Permissions>> {
    Ok(None)
}
