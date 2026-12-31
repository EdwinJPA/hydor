//! Looking at the destinations of a project.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

use std::fs;
use std::path::Path;

use hydor_core::id::{ContentHash, RelPath};
use hydor_core::reconcile::{BlockReason, Observation};
use hydor_fs::observe::observe;

fn path(text: &str) -> RelPath {
    RelPath::parse(text).unwrap()
}

fn look(root: &Path, text: &str) -> Observation {
    let destination = path(text);
    let observed = observe(root, [&destination]).unwrap();
    observed.files[&destination].clone()
}

#[cfg(unix)]
fn link_folder(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[cfg(windows)]
fn link_folder(target: &Path, link: &Path) {
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([link, target])
        .output()
        .unwrap();
    assert!(made.status.success(), "mklink /J failed");
}

#[test]
fn sees_absent_and_present_files() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("a")).unwrap();
    fs::write(root.path().join("a/b"), b"x\r\n").unwrap();
    assert_eq!(
        look(root.path(), "a/b"),
        Observation::Present(ContentHash::of(b"x\r\n"))
    );
    assert_eq!(look(root.path(), "a/c"), Observation::Absent);
    assert_eq!(look(root.path(), "z/y/x"), Observation::Absent);
}

#[test]
fn sees_blocked_destinations() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("x"), "x").unwrap();
    fs::create_dir(root.path().join("folder")).unwrap();
    fs::write(root.path().join("file"), "x").unwrap();
    link_folder(outside.path(), &root.path().join("link"));
    for (destination, reason) in [
        ("folder", BlockReason::IsFolder),
        ("file/x", BlockReason::ParentIsFile(path("file"))),
        ("link/x", BlockReason::Symlink(path("link"))),
        ("link/none/y", BlockReason::Symlink(path("link"))),
        ("link", BlockReason::Symlink(path("link"))),
    ] {
        assert_eq!(look(root.path(), destination), Observation::Blocked(reason));
    }
}

#[test]
fn sees_names_that_only_differ_in_case() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("a")).unwrap();
    fs::write(root.path().join("a/Guide.md"), "x").unwrap();
    let is_sensitive = !root.path().join("a/guide.md").exists();
    let expected = if is_sensitive {
        Observation::Absent
    } else {
        Observation::CaseAlias(path("a/Guide.md"))
    };
    assert_eq!(look(root.path(), "a/guide.md"), expected);
}
