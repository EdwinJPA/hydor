//! Files that are either old or new, never half written.

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::Duration;

const ATTEMPTS: u32 = 5;
const PAUSE: Duration = Duration::from_millis(100);

/// Writes a new file next to its destination, with the permissions that it will have. If it fails,
/// it leaves nothing behind.
pub(crate) fn write_temp(
    temp: &Path,
    destination: &Path,
    bytes: &[u8],
    executable: bool,
) -> io::Result<()> {
    let file = OpenOptions::new().write(true).create_new(true).open(temp)?;
    fill(file, destination, bytes, executable).inspect_err(|_| {
        let _ = fs::remove_file(temp);
    })
}

fn fill(mut file: File, destination: &Path, bytes: &[u8], executable: bool) -> io::Result<()> {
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

/// Writes a file of Hydor through a temporary one, only if its content changes. An old temporary
/// file is deleted and never opened: it could be a link to anywhere.
pub(crate) fn replace(path: &Path, temp: &Path, text: &str) -> io::Result<()> {
    if fs::read(path).is_ok_and(|bytes| bytes == text.as_bytes()) {
        return Ok(());
    }
    match fs::remove_file(temp) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut file = OpenOptions::new().write(true).create_new(true).open(temp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    rename(temp, path)
}

/// Replaces a file of the user through a temporary one, with the permissions that it had.
pub(crate) fn replace_kept(path: &Path, temp: &Path, text: &str) -> io::Result<()> {
    match fs::remove_file(temp) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    write_temp(temp, path, text.as_bytes(), false)?;
    rename(temp, path).inspect_err(|_| {
        let _ = fs::remove_file(temp);
    })
}

/// Whether another program, such as an antivirus, may be holding the file for a moment. Windows
/// says that access is denied, or that the file or a part of it is in use.
pub(crate) fn is_busy(error: &io::Error) -> bool {
    cfg!(windows) && (is_denied(error) || matches!(error.raw_os_error(), Some(32 | 33)))
}

/// Whether the system says that access is denied. Windows also says it of a file that somebody is
/// deleting.
pub(crate) fn is_denied(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::PermissionDenied
}

fn retry(mut operation: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for _ in 1..ATTEMPTS {
        match operation() {
            Err(error) if is_busy(&error) => {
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

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_file_in_use_is_worth_waiting_for() {
        for (code, expected) in [(5, true), (32, true), (33, true), (2, false), (112, false)] {
            assert_eq!(
                is_busy(&io::Error::from_raw_os_error(code)),
                expected,
                "{code}"
            );
        }
    }
}
