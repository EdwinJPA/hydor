//! Reads and writes the files where Hydor keeps a block.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use hydor_core::blocks::{Block, BlockFile, BlockRecord, BlockTexts};
use hydor_core::diagnostic::Diagnostic;
use hydor_core::reconcile::PLAN_CHANGED;

use crate::atomic;
use crate::git_layout::{GitLayout, leads_away};
use crate::observe::IO;
use crate::store::{BLOCK_TEMP, exclusively, read, write_error};

/// Reads every file that can have a block.
pub fn read_blocks(root: &Path, git: Option<&GitLayout>) -> BlockTexts {
    let include = (
        BlockFile::WorktreeInclude,
        read_block(root, git, BlockFile::WorktreeInclude),
    );
    let exclude = git.map(|_| {
        (
            BlockFile::Exclude,
            read_block(root, git, BlockFile::Exclude),
        )
    });
    [Some(include), exclude].into_iter().flatten().collect()
}

fn read_block(
    root: &Path,
    git: Option<&GitLayout>,
    file: BlockFile,
) -> Result<Option<String>, Diagnostic> {
    let bytes = match (file, git) {
        (BlockFile::WorktreeInclude, _) => read(root, file.as_str())?,
        (BlockFile::Exclude, Some(git)) if !leads_away(&git.info) => {
            match fs::read(git.info.join("exclude")) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => return Err(write_error(file.as_str(), &error)),
            }
        }
        (BlockFile::Exclude, _) => return Err(changed(file)),
    };
    let text = bytes.map(String::from_utf8).transpose();
    text.map_err(|_| {
        Diagnostic::error(
            IO,
            format!("`{}` no es UTF-8", file.as_str()),
            "guárdalo con codificación UTF-8 y repite la orden",
        )
    })
}

/// Puts a block in its file as it is now, so that nothing written since planning is lost. Returns
/// what is registered about it.
pub(crate) fn write_block(
    root: &Path,
    git: Option<&GitLayout>,
    block: &Block,
) -> Result<Option<BlockRecord>, Diagnostic> {
    let file = block.file;
    let failed = |error: io::Error| write_error(file.as_str(), &error);
    let (path, temp): (PathBuf, PathBuf) = match (file, git) {
        (BlockFile::WorktreeInclude, _) => (root.join(file.as_str()), root.join(BLOCK_TEMP)),
        (BlockFile::Exclude, Some(git)) => {
            fs::create_dir_all(&git.info).map_err(failed)?;
            (git.info.join("exclude"), git.info.join("hydor.tmp"))
        }
        (BlockFile::Exclude, None) => return Err(changed(file)),
    };
    let write = || {
        let text = read_block(root, git, file)?;
        let after = block.rewrite(text.as_deref()).map_err(|_| changed(file))?;
        if after.has_changes {
            match &after.text {
                Some(text) => atomic::replace_kept(&path, &temp, text).map_err(failed)?,
                None => atomic::remove(&path).map_err(failed)?,
            }
        }
        Ok(after.record)
    };
    match (file, git) {
        (BlockFile::Exclude, Some(git)) => {
            exclusively(&git.info.join("hydor.lock"), write).map_err(failed)?
        }
        _ => write(),
    }
}

fn changed(file: BlockFile) -> Diagnostic {
    Diagnostic::error(
        PLAN_CHANGED,
        format!("`{}` cambió mientras Hydor aplicaba el plan", file.as_str()),
        "repite la orden: tu versión sigue ahí",
    )
}
