//! Repositories and packs that were already downloaded.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU32, Ordering};

use hydor_core::git::GitUrl;
use hydor_core::id::ContentHash;
use hydor_core::pack::{Limits, PackTree};

use crate::path::read_path_pack;

/// Folder where Hydor keeps what it downloads. Everything in it can be downloaded again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cache {
    root: PathBuf,
}

impl Cache {
    /// Cache in a folder, which does not have to exist.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Repository for an address, with the right to change it until the file is dropped.
    pub(crate) fn repository(&self, url: &GitUrl) -> io::Result<(PathBuf, File)> {
        let folder = self.root.join("git");
        fs::create_dir_all(&folder)?;
        let name = digits(&ContentHash::of(url.as_str().as_bytes()));
        let mut options = OpenOptions::new();
        options.create(true).truncate(false).write(true);
        let lock = options.open(folder.join(format!("{name}.lock")))?;
        lock.lock()?;
        Ok((folder.join(name), lock))
    }

    /// Pack with this content, if it is there and nobody changed it.
    pub(crate) fn pack(&self, hash: &ContentHash, label: &str) -> Option<PackTree> {
        let folder = self.packs().join(digits(hash));
        if !folder.is_dir() {
            return None;
        }
        let pack = read_path_pack(&folder, label, &Limits::DEFAULT).ok();
        let pack = pack.filter(|pack| pack.hash() == *hash);
        if pack.is_none() {
            let _ = fs::remove_dir_all(&folder);
        }
        pack
    }

    /// Keeps a pack for the next time. If another run is faster, its copy stays.
    pub(crate) fn keep(&self, pack: &PackTree) -> io::Result<()> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let folder = self.packs().join(digits(&pack.hash()));
        if folder.is_dir() {
            return Ok(());
        }
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = self.packs().join(format!("tmp-{}-{number}", process::id()));
        let written = write(&temp, pack).and_then(|()| fs::rename(&temp, &folder));
        if written.is_err() {
            let _ = fs::remove_dir_all(&temp);
        }
        if folder.is_dir() { Ok(()) } else { written }
    }

    fn packs(&self) -> PathBuf {
        self.root.join("trees")
    }
}

fn write(folder: &Path, pack: &PackTree) -> io::Result<()> {
    for (path, bytes) in pack.files() {
        let file = folder.join(path.as_str());
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(file, bytes)?;
    }
    Ok(())
}

fn digits(hash: &ContentHash) -> String {
    hash.to_string().trim_start_matches("sha256:").to_owned()
}
