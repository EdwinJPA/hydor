//! Finding the repository of a project without running git.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;
use std::path::Path;

use hydor_fs::git_layout::git_layout;
use support::link_folder;
use tempfile::TempDir;

/// Folder with a repository in `repo` that has a project in `repo/apps/web`.
fn repository() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir_all(folder.path().join("repo/apps/web")).unwrap();
    make(&folder.path().join("repo/.git"));
    folder
}

/// Makes a folder look like the one where git keeps a repository.
fn make(git: &Path) {
    fs::create_dir_all(git.join("objects")).unwrap();
    fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
}

fn find(folder: &TempDir, project: &str) -> Option<(String, String)> {
    let found = git_layout(&folder.path().join(project))?.repository;
    Some((found.id, found.prefix))
}

fn some(id: &str, prefix: &str) -> Option<(String, String)> {
    Some((id.to_owned(), prefix.to_owned()))
}

/// Writes the `.git` file of a folder.
fn point(folder: &TempDir, project: &str, target: &str) {
    fs::create_dir_all(folder.path().join(project)).unwrap();
    let text = format!("gitdir: {target}\n");
    fs::write(folder.path().join(project).join(".git"), text).unwrap();
}

#[test]
fn finds_the_repository_above() {
    let folder = repository();
    assert_eq!(find(&folder, "repo"), some(".", ""));
    assert_eq!(find(&folder, "repo/apps/web"), some("apps/web", "apps/web"));
    assert_eq!(find(&folder, "."), None);
    assert_eq!(find(&folder, "no-existe"), None);
}

#[test]
fn worktrees_have_their_own_name() {
    let folder = repository();
    let own = folder.path().join("repo/.git/worktrees/otro");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("commondir"), "../..\n").unwrap();
    let absolute = own.to_str().unwrap().replace('\\', "/");
    for target in [absolute.as_str(), "../repo/.git/worktrees/otro"] {
        point(&folder, "otro", target);
        fs::create_dir_all(folder.path().join("otro/apps/web")).unwrap();
        assert_eq!(find(&folder, "otro"), some(".@otro", ""));
        let expected = some("apps/web@otro", "apps/web");
        assert_eq!(find(&folder, "otro/apps/web"), expected);
    }
}

#[test]
fn submodules_have_their_own_repository() {
    let folder = repository();
    make(&folder.path().join("repo/.git/modules/lib"));
    point(&folder, "repo/lib", "../.git/modules/lib");
    assert_eq!(find(&folder, "repo/lib"), some(".", ""));
}

#[test]
fn rejects_fake_git_dir() {
    let folder = repository();
    fs::create_dir_all(folder.path().join("fotos/objects")).unwrap();
    for target in [
        "../fotos",
        "../no-existe",
        "",
        "//servidor/repo/.git",
        "\\\\servidor\\repo\\.git",
        "/\\servidor/repo/.git",
    ] {
        point(&folder, "falso", target);
        assert_eq!(find(&folder, "falso"), None, "{target}");
    }
    let mark = folder.path().join("falso/.git");
    for text in [
        "../repo/.git".to_owned(),
        format!("gitdir: ../repo/.git{}", " ".repeat(5000)),
    ] {
        fs::write(&mark, text).unwrap();
        assert_eq!(find(&folder, "falso"), None);
    }
    point(&folder, "falso", "../repo/.git");
    assert_eq!(find(&folder, "falso"), some(".", ""));
}

#[test]
fn a_linked_folder_is_not_used() {
    let folder = repository();
    fs::create_dir(folder.path().join("fuera")).unwrap();
    let info = folder.path().join("repo").join(".git").join("info");
    link_folder(&folder.path().join("fuera"), &info);
    assert_eq!(find(&folder, "repo"), None);
}
