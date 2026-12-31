//! Reading packs from a local folder.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers may panic"
)]

use std::fs::{self, File};
use std::path::Path;

use hydor_core::id::Name;
use hydor_core::pack::{Limits, PackTree, parse_pack};
use hydor_source::path::read_path_pack;
use tempfile::TempDir;

fn pack(files: &[(&str, &str)]) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    let base = [(
        "hydor-pack.toml",
        "schema_version = 1\n[pack]\nname = \"p\"\n",
    )];
    for (path, text) in base.iter().chain(files) {
        let path = folder.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    folder
}

fn sized(folder: &TempDir, path: &str, bytes: u64) {
    let path = folder.path().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    File::create(path).unwrap().set_len(bytes).unwrap();
}

fn codes(folder: &Path, limits: &Limits) -> Vec<String> {
    read_path_pack(folder, "../p", limits)
        .unwrap_err()
        .into_vec()
        .into_iter()
        .map(|found| format!("{} {}", found.code, found.location.unwrap().file))
        .collect()
}

#[cfg(unix)]
fn link_file(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[cfg(windows)]
fn link_file(target: &Path, link: &Path) {
    std::os::windows::fs::symlink_file(target, link)
        .expect("enable developer mode to create symbolic links");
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
fn reads_resources_of_a_folder() {
    let skill = "---\ndescription: x\n---\n";
    let folder = pack(&[("skills/a/SKILL.md", skill), ("skills/a/docs/b.md", "b")]);
    let tree = read_path_pack(folder.path(), "../p", &Limits::DEFAULT).unwrap();
    let parsed = parse_pack(&Name::parse("p").unwrap(), &tree).unwrap().value;
    assert_eq!(parsed.skills[0].meta.file, "../p/skills/a/SKILL.md");
    assert_eq!(parsed.skills[0].assets[0].path.as_str(), "docs/b.md");
}

#[test]
fn ignores_foreign_folders() {
    let folder = pack(&[("skills/a/SKILL.md", "x")]);
    let before = read_path_pack(folder.path(), "p", &Limits::DEFAULT).unwrap();
    sized(&folder, ".git/objects/big", Limits::DEFAULT.file_bytes + 1);
    sized(&folder, "node_modules/x/NUL-like", 1);
    fs::write(folder.path().join("README.md"), "hola").unwrap();
    let after: PackTree = read_path_pack(folder.path(), "p", &Limits::DEFAULT).unwrap();
    assert_eq!(before.hash(), after.hash());
}

#[test]
fn accepts_file_at_limit() {
    let folder = pack(&[]);
    sized(&folder, "skills/a/big.bin", Limits::DEFAULT.file_bytes);
    assert!(read_path_pack(folder.path(), "p", &Limits::DEFAULT).is_ok());
}

#[test]
fn rejects_file_over_limit() {
    let folder = pack(&[]);
    sized(&folder, "skills/a/big.bin", Limits::DEFAULT.file_bytes + 1);
    assert_eq!(
        codes(folder.path(), &Limits::DEFAULT),
        ["pack.limit_exceeded ../p/skills/a/big.bin"]
    );
}

#[test]
fn rejects_too_many_files_and_too_much_content() {
    let folder = pack(&[("skills/a/1", "12345"), ("skills/a/2", "12345")]);
    let limits = |files, pack_bytes| Limits {
        files,
        file_bytes: 1_000,
        pack_bytes,
    };
    assert!(read_path_pack(folder.path(), "p", &limits(5, 1_000)).is_ok());
    assert_eq!(
        codes(folder.path(), &limits(4, 1_000)),
        ["pack.limit_exceeded ../p"]
    );
    assert_eq!(
        codes(folder.path(), &limits(5, 45)),
        ["pack.limit_exceeded ../p"]
    );
}

#[test]
fn keeps_other_errors_when_a_limit_is_exceeded() {
    let outside = tempfile::tempdir().unwrap();
    let folder = pack(&[]);
    sized(&folder, "skills/a/b.bin", Limits::DEFAULT.file_bytes + 1);
    sized(&folder, "skills/a/c.bin", Limits::DEFAULT.file_bytes + 1);
    link_folder(
        outside.path(),
        &folder.path().join("skills").join("a").join("a"),
    );
    assert_eq!(
        codes(folder.path(), &Limits::DEFAULT),
        [
            "pack.symlink ../p/skills/a/a",
            "pack.limit_exceeded ../p/skills/a/b.bin"
        ]
    );
}

#[test]
fn rejects_deep_and_empty_folders() {
    let folder = pack(&[]);
    let deep: Vec<&str> = std::iter::repeat_n("d", 40).collect();
    fs::create_dir_all(folder.path().join("skills").join(deep.join("/"))).unwrap();
    let found = codes(folder.path(), &Limits::DEFAULT);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("pack.limit_exceeded ../p/skills/d/d"),
        "{found:?}"
    );

    let folder = pack(&[]);
    for name in 0..10 {
        fs::create_dir_all(folder.path().join(format!("skills/{name}"))).unwrap();
    }
    let limits = Limits {
        files: 10,
        ..Limits::DEFAULT
    };
    assert_eq!(codes(folder.path(), &limits), ["pack.limit_exceeded ../p"]);
}

#[cfg(unix)]
#[test]
fn rejects_what_is_not_a_file() {
    let folder = pack(&[("skills/a/SKILL.md", "x")]);
    let pipe = folder.path().join("skills/a/pipe");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    assert_eq!(
        codes(folder.path(), &Limits::DEFAULT),
        ["pack.unexpected_file ../p/skills/a/pipe"]
    );
}

#[test]
fn rejects_symlink() {
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret"), "x").unwrap();
    let folder = pack(&[("skills/a/SKILL.md", "x")]);
    link_folder(outside.path(), &folder.path().join("skills").join("b"));
    assert_eq!(
        codes(folder.path(), &Limits::DEFAULT),
        ["pack.symlink ../p/skills/b"]
    );
    link_file(
        &outside.path().join("secret"),
        &folder.path().join("skills/a/c"),
    );
    assert_eq!(
        codes(folder.path(), &Limits::DEFAULT),
        ["pack.symlink ../p/skills/a/c", "pack.symlink ../p/skills/b"]
    );
}

#[test]
fn rejects_linked_resource_folder() {
    let outside = tempfile::tempdir().unwrap();
    let folder = pack(&[]);
    link_folder(outside.path(), &folder.path().join("skills"));
    assert_eq!(
        codes(folder.path(), &Limits::DEFAULT),
        ["pack.symlink ../p/skills"]
    );
}

#[cfg(unix)]
#[test]
fn rejects_names_that_windows_cannot_hold() {
    let folder = pack(&[("skills/a/b:c", "x"), ("skills/a/nul.txt", "x")]);
    assert_eq!(
        codes(folder.path(), &Limits::DEFAULT),
        [
            "pack.invalid_path ../p/skills/a/b:c",
            "pack.reserved_name ../p/skills/a/nul.txt"
        ]
    );
}
