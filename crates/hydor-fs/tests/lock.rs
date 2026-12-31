//! Only one run changes a project.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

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

#[test]
fn two_writers_never_coincide() {
    let root = tempfile::tempdir().unwrap();
    let (inside, together, taken) = (
        AtomicUsize::new(0),
        AtomicUsize::new(0),
        AtomicUsize::new(0),
    );
    let write = || {
        for _ in 0..500 {
            match ProjectLock::acquire(root.path()) {
                Ok(lock) => {
                    together.fetch_max(inside.fetch_add(1, SeqCst) + 1, SeqCst);
                    std::thread::sleep(Duration::from_micros(200));
                    inside.fetch_sub(1, SeqCst);
                    taken.fetch_add(1, SeqCst);
                    lock.release(root.path());
                }
                Err(error) => assert_eq!(error.code, LOCKED, "{}", error.message),
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(write);
        }
    });
    assert_eq!(together.into_inner(), 1);
    assert!(taken.into_inner() > 8);
    ProjectLock::acquire(root.path())
        .unwrap()
        .release(root.path());
    assert!(!root.path().join(".hydor").exists());
}

#[test]
fn leftover_files_of_hydor_go_too() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join(".hydor")).unwrap();
    for name in ["state.tmp", "lock.tmp"] {
        std::fs::write(root.path().join(".hydor").join(name), "").unwrap();
    }
    ProjectLock::acquire(root.path())
        .unwrap()
        .release(root.path());
    assert!(!root.path().join(".hydor").exists());
}
