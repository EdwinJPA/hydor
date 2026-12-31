//! Applying plans to a project.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers may panic")]

mod support;

use std::fs;
use std::ops::ControlFlow;
use std::path::Path;

use hydor_core::id::ContentHash;
use hydor_core::reconcile::PLAN_CHANGED;
use hydor_core::state::Origin;
use hydor_fs::apply::Stop;
use support::{Project, path};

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

fn failure(result: Result<(), Stop>) -> (Option<String>, hydor_core::diagnostic::Code) {
    match result.unwrap_err() {
        Stop::Failed { path, error } => (path.map(|path| path.to_string()), error.code),
        Stop::Interrupted => panic!("nobody interrupted it"),
    }
}

#[test]
fn writes_files_and_registers_them() {
    let project = Project::new();
    project
        .sync(&[("out/a", "uno"), ("out/b/c", "dos")])
        .unwrap();
    assert_eq!(project.text("out/b/c").as_deref(), Some("dos"));
    assert_eq!(project.text("hydor.lock").as_deref(), Some("lock\n"));
    let state = project.state();
    let record = &state.targets["out"].files[&path("out/b/c")];
    assert_eq!(
        (record.hash, record.origin),
        (ContentHash::of(b"dos"), Origin::Created)
    );
    let folders: Vec<_> = state.created.dirs.iter().map(|dir| dir.as_str()).collect();
    assert_eq!(folders, ["out", "out/b"]);
    assert_eq!(state.pending, None);
}

#[test]
fn removes_only_what_it_created() {
    let project = Project::new();
    project.write("out/mine/x", "mío");
    fs::create_dir(project.root().join("out/empty")).unwrap();
    project
        .sync(&[
            ("out/a", "uno"),
            ("out/b/c/d", "dos"),
            ("out/mine/y", "tres"),
        ])
        .unwrap();
    project.sync(&[("out/a", "UNO")]).unwrap();
    let tree: Vec<String> = project.tree().into_iter().collect();
    assert_eq!(
        tree,
        ["out/", "out/a", "out/empty/", "out/mine/", "out/mine/x"]
    );
    assert_eq!(project.text("out/a").as_deref(), Some("UNO"));
    project.sync(&[]).unwrap();
    assert!(project.state().targets.is_empty());
}

#[test]
fn swaps_files_and_folders() {
    let project = Project::new();
    project.sync(&[("out/docs", "uno")]).unwrap();
    project.sync(&[("out/docs/a/b", "dos")]).unwrap();
    assert_eq!(project.text("out/docs/a/b").as_deref(), Some("dos"));
    project.sync(&[("out/docs", "tres")]).unwrap();
    assert_eq!(project.text("out/docs").as_deref(), Some("tres"));
}

#[test]
fn changes_the_case_of_a_name() {
    let project = Project::new();
    project.sync(&[("out/Guide.md", "uno")]).unwrap();
    project.sync(&[("out/guide.md", "dos")]).unwrap();
    let tree: Vec<String> = project.tree().into_iter().collect();
    assert_eq!(tree, ["out/", "out/guide.md"]);
    project.sync(&[("out/guide.md", "dos")]).unwrap();
    assert_eq!(project.text("out/guide.md").as_deref(), Some("dos"));
}

#[test]
fn edit_after_plan_is_preserved() {
    let project = Project::new();
    project
        .sync(&[("out/a", "uno"), ("out/b", "uno"), ("out/c", "uno")])
        .unwrap();
    for (edited, wanted) in [
        (
            "out/b",
            &[("out/a", "dos"), ("out/b", "dos"), ("out/c", "uno")][..],
        ),
        ("out/c", &[]),
    ] {
        let prepared = project.prepare(wanted);
        project.write(edited, "mío");
        let result = project.apply(&prepared, &mut || ControlFlow::Continue(()));
        assert_eq!(failure(result), (Some(edited.to_owned()), PLAN_CHANGED));
        assert_eq!(project.text(edited).as_deref(), Some("mío"));
        assert!(!project.tree().iter().any(|name| name.ends_with(".tmp")));
        project.write(edited, "uno");
    }
}

#[test]
fn edit_while_writing_is_preserved() {
    let project = Project::new();
    project.sync(&[("out/a", "uno")]).unwrap();
    let prepared = project.prepare(&[("out/a", "dos")]);
    let result = project.apply(&prepared, &mut || {
        if project.tree().iter().any(|name| name.ends_with(".tmp")) {
            project.write("out/a", "mío");
        }
        ControlFlow::Continue(())
    });
    assert_eq!(failure(result).1, PLAN_CHANGED);
    assert_eq!(project.text("out/a").as_deref(), Some("mío"));
    assert_eq!(project.tree().len(), 2, "no temporary file is left");
}

#[test]
fn file_created_after_plan_is_preserved() {
    let project = Project::new();
    let prepared = project.prepare(&[("out/a", "uno")]);
    project.write("out/a", "mío");
    let result = project.apply(&prepared, &mut || ControlFlow::Continue(()));
    assert_eq!(failure(result).1, PLAN_CHANGED);
    assert_eq!(project.text("out/a").as_deref(), Some("mío"));
}

#[test]
fn failed_write_keeps_completed_records() {
    let project = Project::new();
    project.sync(&[("out/a", "uno")]).unwrap();
    let lock = project.root().join("hydor.lock");
    fs::write(&lock, "anterior").unwrap();
    let prepared = project.prepare(&[("out/a", "dos"), ("out/b/c", "dos")]);
    let mut steps = 0;
    let result = project.apply(&prepared, &mut || {
        steps += 1;
        if steps == 2 {
            fs::write(project.root().join("out/b"), "estorbo").unwrap();
        }
        ControlFlow::Continue(())
    });
    assert_eq!(failure(result).0, Some("out/b/c".to_owned()));
    let state = project.state();
    let files = &state.targets["out"].files;
    assert_eq!(files.len(), 1);
    assert_eq!(files[&path("out/a")].hash, ContentHash::of(b"dos"));
    assert_eq!(state.pending, None);
    assert_eq!(fs::read_to_string(lock).unwrap(), "anterior");
}

#[cfg(unix)]
#[test]
fn unwritable_folder_is_an_io_error() {
    use std::os::unix::fs::PermissionsExt;
    let project = Project::new();
    project.write("out/mine", "mío");
    let folder = project.root().join("out");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    let result = project.sync(&[("out/a", "uno")]);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        failure(result),
        (Some("out/a".to_owned()), hydor_fs::observe::IO)
    );
}

#[test]
fn never_writes_through_symlink() {
    let outside = tempfile::tempdir().unwrap();
    let project = Project::new();
    let prepared = project.prepare(&[("out/a/b", "uno")]);
    fs::create_dir(project.root().join("out")).unwrap();
    link_folder(outside.path(), &project.root().join("out").join("a"));
    assert!(project.prepare(&[("out/a/b", "uno")]).plan.is_blocked());
    let result = project.apply(&prepared, &mut || ControlFlow::Continue(()));
    assert_eq!(failure(result).1, PLAN_CHANGED);
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn state_folder_cannot_be_a_link() {
    let outside = tempfile::tempdir().unwrap();
    let project = Project::new();
    link_folder(outside.path(), &project.root().join(".hydor"));
    let result = project.sync(&[("out/a", "uno")]);
    assert_eq!(failure(result).1, hydor_core::reconcile::BLOCKED_PATH);
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    assert_eq!(project.text("out/a"), None);
}

#[cfg(unix)]
#[test]
fn sets_and_keeps_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let project = Project::new();
    let mode = |file: &str| {
        let metadata = fs::metadata(project.root().join(file)).unwrap();
        metadata.permissions().mode() & 0o777
    };
    project
        .sync(&[("out/a", "uno"), ("out/b.sh", "uno")])
        .unwrap();
    assert_eq!((mode("out/a"), mode("out/b.sh")), (0o644, 0o755));
    let private = fs::Permissions::from_mode(0o600);
    fs::set_permissions(project.root().join("out/a"), private).unwrap();
    project
        .sync(&[("out/a", "dos"), ("out/b.sh", "uno")])
        .unwrap();
    assert_eq!(mode("out/a"), 0o600);
}
