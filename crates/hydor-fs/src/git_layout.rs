//! Finds the repository of a project by reading files. Git does not have to be installed.

use std::fs;
use std::path::{Component, Path, PathBuf};

use hydor_core::blocks::Repository;
use tracing::debug;

/// Largest file of git that says where something is.
const MAX_POINTER: u64 = 4096;

/// Where git keeps what matters to Hydor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitLayout {
    /// Folder of the file with what git ignores. Every worktree shares it.
    pub(crate) info: PathBuf,
    /// Place of the project in the repository.
    pub repository: Repository,
}

/// Finds the repository that holds a project, if there is one that git would use.
pub fn git_layout(root: &Path) -> Option<GitLayout> {
    let layout = find(root);
    if layout.is_none() {
        debug!("sin repositorio de git: no hay nada que ocultar");
    }
    layout
}

fn find(root: &Path) -> Option<GitLayout> {
    let root = fs::canonicalize(root).ok()?;
    let mut folders = root.ancestors();
    let top = folders.find(|folder| fs::symlink_metadata(folder.join(".git")).is_ok())?;
    let mark = top.join(".git");
    let (common, worktree) = match fs::symlink_metadata(&mark).ok()? {
        found if found.is_dir() => (mark, None),
        found if found.is_file() => linked(top, &mark)?,
        _ => return None,
    };
    let is_repository = common.join("HEAD").is_file() && common.join("objects").is_dir();
    let info = common.join("info");
    if !is_repository || leads_away(&info) {
        return None;
    }
    let parts = root.strip_prefix(top).ok()?.components();
    let parts = parts.filter_map(|part| match part {
        Component::Normal(name) => Some(name.to_string_lossy()),
        _ => None,
    });
    let prefix = parts.collect::<Vec<_>>().join("/");
    let folder = if prefix.is_empty() { "." } else { &prefix };
    let id = match worktree {
        Some(worktree) => format!("{folder}@{worktree}"),
        None => folder.to_owned(),
    };
    let shown = |character: char| {
        if character.is_control() {
            '?'
        } else {
            character
        }
    };
    Some(GitLayout {
        info,
        repository: Repository {
            id: id.chars().map(shown).collect(),
            prefix,
        },
    })
}

/// Whether the folder with what git ignores, or its file, is a link to somewhere else.
pub(crate) fn leads_away(info: &Path) -> bool {
    [info.to_owned(), info.join("exclude")].iter().any(|path| {
        let found = fs::symlink_metadata(path);
        found.is_ok_and(|found| found.is_symlink())
    })
}

/// Repository of a worktree or a submodule, whose `.git` is a file that says where it is, and the
/// name of the worktree.
fn linked(folder: &Path, mark: &Path) -> Option<(PathBuf, Option<String>)> {
    let text = pointer(mark)?;
    let own = follow(folder, text.strip_prefix("gitdir:")?.trim())?;
    let Some(common) = pointer(&own.join("commondir")) else {
        return Some((own, None));
    };
    let name = own.file_name()?.to_string_lossy().into_owned();
    Some((follow(&own, common.trim())?, Some(name)))
}

fn pointer(file: &Path) -> Option<String> {
    let found = fs::metadata(file).ok()?;
    let is_small = found.is_file() && found.len() <= MAX_POINTER;
    is_small.then(|| fs::read_to_string(file).ok()).flatten()
}

/// Path that a file of git names. One of another machine is not followed: looking at it would
/// already send something there.
fn follow(folder: &Path, target: &str) -> Option<PathBuf> {
    let is_separator = |character: char| character == '/' || character == '\\';
    let is_remote = target
        .chars()
        .take(2)
        .filter(|one| is_separator(*one))
        .count()
        == 2;
    (!is_remote && !target.is_empty()).then(|| folder.join(target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_machines_are_never_looked_at() {
        for target in [
            "//servidor/x",
            "\\\\servidor\\x",
            "/\\servidor/x",
            "\\/servidor/x",
            "",
        ] {
            assert_eq!(follow(Path::new("a"), target), None, "{target}");
        }
        assert!(follow(Path::new("a"), "../x//y").is_some());
        assert!(follow(Path::new("a"), "/x").is_some());
    }
}
