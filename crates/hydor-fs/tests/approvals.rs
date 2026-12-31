//! Approvals of the user, outside the project.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

use std::fs;

use hydor_core::trust::{Approvals, STORE_INVALID};
use hydor_fs::approvals::ApprovalStore;

#[test]
fn each_project_has_its_own_file() {
    let data = tempfile::tempdir().unwrap();
    let projects = tempfile::tempdir().unwrap();
    for name in ["a", "b"] {
        fs::create_dir_all(projects.path().join(name).join("sub")).unwrap();
    }
    let open = |path: &str| ApprovalStore::new(data.path(), &projects.path().join(path)).unwrap();
    assert_eq!(open("a"), open("a/sub/.."));
    assert_ne!(open("a"), open("b"));
    assert_eq!(open("a").read().unwrap(), Approvals::default());
    assert!(ApprovalStore::new(data.path(), &projects.path().join("none")).is_err());
}

#[test]
fn an_unreadable_file_is_named() {
    let data = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let store = ApprovalStore::new(data.path(), project.path()).unwrap();
    let shown = format!("{store:?}");
    let name = shown.split("approvals").nth(1).unwrap();
    let name: String = name
        .chars()
        .filter(char::is_ascii_hexdigit)
        .take(64)
        .collect();
    fs::create_dir(data.path().join("approvals")).unwrap();
    fs::write(
        data.path().join("approvals").join(format!("{name}.json")),
        "roto",
    )
    .unwrap();
    let error = store.read().unwrap_err();
    assert_eq!(error.code, STORE_INVALID);
    assert!(error.message.contains(&name), "{}", error.message);
}
