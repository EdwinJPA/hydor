//! Looking at the destinations of a project.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use hydor_core::id::ContentHash;
use hydor_core::json::{JsonPlace, JsonPointer};
use hydor_core::reconcile::{BlockReason, Observation};
use hydor_fs::observe::{existing_folders, observe, observe_json};
use support::{link_folder, path, tells_case_apart};

fn look(root: &Path, text: &str) -> Observation {
    let destination = path(text);
    let observed = observe(root, [&destination]).unwrap();
    observed.files[&destination].clone()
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
    fs::create_dir_all(root.path().join("folder/b")).unwrap();
    fs::write(root.path().join("folder/a"), "x").unwrap();
    fs::write(root.path().join("folder/b/c"), "x").unwrap();
    fs::write(root.path().join("file"), "x").unwrap();
    link_folder(outside.path(), &root.path().join("link"));
    for (destination, reason) in [
        (
            "folder",
            BlockReason::IsFolder {
                files: BTreeSet::from([path("folder/a"), path("folder/b/c")]),
                folders: BTreeSet::from([path("folder"), path("folder/b")]),
            },
        ),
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
    fs::create_dir_all(root.path().join("a/Docs")).unwrap();
    fs::write(root.path().join("a/Docs/Guide.md"), "x").unwrap();
    let folder = (
        BTreeSet::from([path("a/Docs/Guide.md")]),
        BTreeSet::from([path("a/Docs")]),
    );
    let file = (BTreeSet::from([path("a/Docs/Guide.md")]), BTreeSet::new());
    for (wanted, real, (files, folders)) in [
        ("a/Docs/guide.md", "a/Docs/Guide.md", &file),
        ("a/docs/Guide.md", "a/Docs", &folder),
        ("a/docs/new.md", "a/Docs", &folder),
        ("a/docs", "a/Docs", &folder),
        ("a/Docs/guide.md/x", "a/Docs/Guide.md", &file),
    ] {
        let expected = if tells_case_apart(root.path()) {
            Observation::Absent
        } else {
            Observation::CaseAlias {
                real: path(real),
                files: files.clone(),
                folders: folders.clone(),
            }
        };
        assert_eq!(look(root.path(), wanted), expected, "{wanted}");
    }
}

#[test]
fn a_folder_exists_only_with_its_name_and_without_links() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("a/Docs")).unwrap();
    fs::create_dir(outside.path().join("x")).unwrap();
    fs::write(root.path().join("file"), "x").unwrap();
    link_folder(outside.path(), &root.path().join("link"));
    let folders = ["a", "a/Docs", "a/docs", "file", "link", "link/x", "none"].map(path);
    let found = existing_folders(root.path(), &folders).unwrap();
    assert_eq!(found, BTreeSet::from([path("a"), path("a/Docs")]));
}

#[test]
fn reads_arrays_of_json_files() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("a.json"), "{\"x\": [1, 2], \"y\": {}}").unwrap();
    fs::write(root.path().join("b.json"), "{\n  roto\n}").unwrap();
    fs::write(root.path().join("c.json"), [0xff]).unwrap();
    let files = ["a.json", "b.json", "c.json", "none.json"].map(path);
    let array = JsonPointer::new(["x"]);
    let key = JsonPointer::new(["y"]);
    let mut observed = observe(root.path(), &files).unwrap();
    let places = [JsonPlace::Array(&array), JsonPlace::Key(&key)];
    let places = files
        .iter()
        .flat_map(|file| places.map(|place| (file, place)));
    observe_json(root.path(), &mut observed, places).unwrap();
    let found = |file: &str| observed.json.get(&path(file));
    let good = found("a.json").unwrap().as_ref().unwrap();
    assert_eq!((good.entries(&array).len(), good.containers.len()), (2, 2));
    assert!(good.keys[&key].is_object());
    let bad = found("b.json").unwrap().as_ref().unwrap_err();
    assert_eq!((bad.line, bad.column), (2, 3));
    assert!(found("c.json").unwrap().is_err());
    assert_eq!(found("none.json"), None);
}
