//! Only one run changes a project.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

use hydor_fs::store::{LOCKED, ProjectLock};

#[test]
fn second_writer_is_rejected() {
    let root = tempfile::tempdir().unwrap();
    let first = ProjectLock::acquire(root.path()).unwrap();
    let second = ProjectLock::acquire(root.path()).unwrap_err();
    assert_eq!(second.code, LOCKED);
    drop(first);
    assert!(ProjectLock::acquire(root.path()).is_ok());
}

#[test]
fn leaves_no_trace_when_there_is_nothing_to_keep() {
    let root = tempfile::tempdir().unwrap();
    ProjectLock::acquire(root.path())
        .unwrap()
        .release(root.path());
    assert!(!root.path().join(".hydor").exists());

    std::fs::create_dir(root.path().join(".hydor")).unwrap();
    std::fs::write(root.path().join(".hydor/state.json"), "{}").unwrap();
    ProjectLock::acquire(root.path())
        .unwrap()
        .release(root.path());
    assert!(root.path().join(".hydor/state.json").exists());
}
