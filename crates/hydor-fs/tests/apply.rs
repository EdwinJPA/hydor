//! Applying plans to a project.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers may panic")]

mod support;

use std::fs;
use std::ops::ControlFlow;

use hydor_core::id::ContentHash;
use hydor_core::reconcile::PLAN_CHANGED;
use hydor_core::state::Origin;
use hydor_fs::apply::Stop;
use hydor_fs::store::{ProjectLock, STATE_FILE, read};
use support::{EXCLUDED, Project, link_file, link_folder, path, tells_case_apart};

fn failure(result: Result<(), Stop>) -> (Option<String>, hydor_core::diagnostic::Code) {
    match result.unwrap_err() {
        Stop::Failed { path, error, .. } => (path.map(|path| path.to_string()), error.code),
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
    let prepared = project.prepare(&[("out/a", "uno")]);
    link_folder(outside.path(), &project.root().join(".hydor"));
    let result = project.apply(&prepared, &mut || ControlFlow::Continue(()));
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

#[test]
fn links_in_the_state_folder_are_not_followed() {
    for name in ["state.tmp", "lock.tmp"] {
        let outside = tempfile::tempdir().unwrap();
        let victim = outside.path().join("victim");
        fs::write(&victim, "mío").unwrap();
        let project = Project::new();
        fs::create_dir(project.root().join(".hydor")).unwrap();
        link_file(&victim, &project.root().join(".hydor").join(name));
        project.sync(&[("out/a", "uno")]).unwrap();
        assert_eq!(fs::read_to_string(&victim).unwrap(), "mío", "{name}");
    }
}

#[test]
fn state_and_lock_cannot_be_links() {
    let outside = tempfile::tempdir().unwrap();
    let project = Project::new();
    let folder = project.root().join(".hydor");
    fs::create_dir(&folder).unwrap();
    fs::write(outside.path().join("state"), "{}").unwrap();
    link_file(&outside.path().join("state"), &folder.join("state.json"));
    link_file(&outside.path().join("none"), &folder.join("sync.lock"));
    let blocked = hydor_core::reconcile::BLOCKED_PATH;
    assert_eq!(read(project.root(), STATE_FILE).unwrap_err().code, blocked);
    assert_eq!(
        ProjectLock::acquire(project.root()).unwrap_err().code,
        blocked
    );
    assert!(!outside.path().join("none").exists());
}

#[test]
fn reading_through_a_linked_folder_is_rejected() {
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("state.json"), "{}").unwrap();
    let project = Project::new();
    link_folder(outside.path(), &project.root().join(".hydor"));
    let error = read(project.root(), STATE_FILE).unwrap_err();
    assert_eq!(error.code, hydor_core::reconcile::BLOCKED_PATH);
}

#[test]
fn folders_behind_a_link_are_not_removed() {
    let outside = tempfile::tempdir().unwrap();
    let project = Project::new();
    project.sync(&[("out/a/b/c", "uno")]).unwrap();
    let folder = project.root().join("out").join("a");
    fs::remove_dir_all(&folder).unwrap();
    fs::create_dir(outside.path().join("b")).unwrap();
    link_folder(outside.path(), &folder);
    project.sync(&[]).unwrap();
    assert!(outside.path().join("b").is_dir());
    assert!(fs::symlink_metadata(&folder).unwrap().is_symlink());
}

#[test]
fn a_failed_write_removes_the_folders_it_created() {
    let project = Project::new();
    let prepared = project.prepare(&[("out/a", "uno"), ("out/b/c", "dos")]);
    let result = project.apply(&prepared, &mut || {
        if project.tree().iter().any(|name| name.starts_with("out/b/")) {
            fs::remove_dir_all(project.root().join("out/b")).unwrap();
            fs::create_dir(project.root().join("out/b")).unwrap();
        }
        ControlFlow::Continue(())
    });
    assert!(result.is_err());
    let left: Vec<String> = project.tree().into_iter().collect();
    assert_eq!(left, ["out/", "out/a"]);
}

/// Names of the files and folders after changing one set of files for another.
fn renamed(from: &str, to: &str, mine: Option<&str>) -> (Project, bool) {
    let project = Project::new();
    project.sync(&[(from, "uno")]).unwrap();
    if let Some(mine) = mine {
        project.write(mine, "mío");
    }
    let is_blocked = project.prepare(&[(to, "dos")]).plan.is_blocked();
    if !is_blocked {
        project.sync(&[(to, "dos")]).unwrap();
    }
    (project, is_blocked)
}

#[test]
fn changes_the_case_of_a_folder() {
    for (from, to) in [
        ("out/Docs/a", "out/docs/a"),
        ("out/Docs/a", "out/docs/b"),
        ("out/Docs", "out/docs/a"),
        ("out/Docs/a", "out/docs"),
        ("out/Docs/Sub/a", "out/docs/sub/a"),
    ] {
        let (project, is_blocked) = renamed(from, to, None);
        assert!(!is_blocked, "{from} -> {to}");
        assert!(
            project.tree().contains(to),
            "{from} -> {to}: {:?}",
            project.tree()
        );
        assert_eq!(project.text(to).as_deref(), Some("dos"));
        project.sync(&[]).unwrap();
        assert!(
            project.tree().is_empty(),
            "{from} -> {to}: {:?}",
            project.tree()
        );
    }
}

#[test]
fn a_folder_that_stays_cannot_change_its_case() {
    let folder = tempfile::tempdir().unwrap();
    let (project, is_blocked) = renamed("out/Docs/a", "out/docs/a", Some("out/Docs/mine"));
    assert_eq!(is_blocked, !tells_case_apart(folder.path()));
    assert_eq!(project.text("out/Docs/mine").as_deref(), Some("mío"));
    if is_blocked {
        assert_eq!(project.text("out/Docs/a").as_deref(), Some("uno"));
    }
}

#[cfg(windows)]
#[test]
fn waits_for_a_file_that_another_program_has_open() {
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::Duration;
    let project = Project::new();
    project.sync(&[("out/a", "uno"), ("out/b", "uno")]).unwrap();
    let mut options = fs::OpenOptions::new();
    options.read(true).share_mode(1);
    let open = |file: &str| options.open(project.root().join(file)).unwrap();
    let busy = [open("out/a"), open("out/b")];
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        drop(busy);
    });
    project.sync(&[("out/a", "dos")]).unwrap();
    release.join().unwrap();
    assert_eq!(
        (project.text("out/a").as_deref(), project.text("out/b")),
        (Some("dos"), None)
    );
}

#[test]
fn a_shared_file_that_only_hydor_uses_comes_and_goes() {
    let project = Project::new();
    let entries = [
        ("out/s.json#/hooks/Stop", "uno"),
        ("out/s.json#/hooks/Start", "uno"),
    ];
    project.sync(&entries).unwrap();
    let state = project.state();
    assert_eq!(state.targets["out"].json_entries.len(), 2);
    assert_eq!(state.created.json_containers.len(), 4);
    project.sync(&entries[..1]).unwrap();
    assert_eq!(project.state().created.json_containers.len(), 3);
    assert!(!project.text("out/s.json").unwrap().contains("Start"));
    project.sync(&[]).unwrap();
    assert!(project.tree().is_empty() && project.text(STATE_FILE).is_none());
}

#[test]
fn settings_edited_after_plan_are_preserved() {
    let project = Project::new();
    project.write("out/s.json", "{}\n");
    let prepared = project.prepare(&[("out/a", "uno"), ("out/s.json#/hooks/Stop", "uno")]);
    let mut left = 2;
    let result = project.apply(&prepared, &mut || {
        left -= 1;
        if left == 0 {
            project.write("out/s.json", "{\"mío\": 1}\n");
        }
        ControlFlow::Continue(())
    });
    assert_eq!(
        failure(result),
        (Some("out/s.json".to_owned()), PLAN_CHANGED)
    );
    assert_eq!(
        project.text("out/s.json").as_deref(),
        Some("{\"mío\": 1}\n")
    );
    let state = project.state();
    let target = &state.targets["out"];
    assert_eq!((target.files.len(), target.json_entries.len()), (1, 0));

    project.write("out/s.json", "{}\n");
    let prepared = project.prepare(&[("out/b", "uno"), ("out/s.json#/hooks/Stop", "uno")]);
    project.write("out/s.json", "{\"mío\": 2}\n");
    let result = project.apply(&prepared, &mut || ControlFlow::Continue(()));
    assert_eq!(failure(result).1, PLAN_CHANGED);
    assert_eq!(project.text("out/b"), None);
}

#[test]
fn a_failure_keeps_what_was_registered_in_settings() {
    let project = Project::new();
    let (entry, key) = ("out/s.json#/hooks/Stop", "out/s.json#/keys/a");
    project
        .sync(&[("out/a", "uno"), (entry, "uno"), (key, "uno")])
        .unwrap();
    let after = [("out/a", "dos"), (entry, "dos"), (key, "dos")];
    let prepared = project.prepare(&after);
    let mut left = 2;
    let result = project.apply(&prepared, &mut || {
        left -= 1;
        if left == 0 {
            let text = project.text("out/s.json").unwrap();
            project.write("out/s.json", &format!("// mío\n{text}"));
        }
        ControlFlow::Continue(())
    });
    assert_eq!(failure(result).0.as_deref(), Some("out/s.json"));
    let state = project.state();
    let target = &state.targets["out"];
    let hashes = target.json_entries.iter().chain(&target.json_keys);
    let hashes: Vec<_> = hashes.map(|record| record.hash).collect();
    assert_eq!(hashes, [hydor_core::json::hash(&"uno".into()); 2]);
    assert_eq!(state.created.json_containers.len(), 4);
    project.sync(&after).unwrap();
    let text = project.text("out/s.json").unwrap();
    assert_eq!(text.matches("dos").count(), 2);
}

#[test]
fn a_failed_deletion_leaves_no_folder_without_owner() {
    let project = Project::new();
    project
        .sync(&[("out/a/x", "uno"), ("out/b/y", "uno")])
        .unwrap();
    let prepared = project.prepare(&[]);
    let result = project.apply(&prepared, &mut || {
        if project.text("out/a/x").is_none() {
            project.write("out/b/y", "mío");
        }
        ControlFlow::Continue(())
    });
    assert_eq!(failure(result), (Some("out/b/y".to_owned()), PLAN_CHANGED));
    let left: Vec<String> = project.tree().into_iter().collect();
    assert_eq!(left, ["out/", "out/b/", "out/b/y"]);
}

#[test]
fn a_block_that_cannot_be_written_keeps_its_record() {
    let project = Project::in_repository();
    let exclude = ".git/info/exclude";
    project.sync(&[("out/a", "uno")]).unwrap();
    let written = project.text(exclude).unwrap();
    let prepared = project.prepare(&[("out/b", "uno")]);
    project.write(exclude, &format!("{written}# >>> hydor .\n"));
    let result = project.apply(&prepared, &mut || ControlFlow::Continue(()));
    assert_eq!(failure(result), (None, PLAN_CHANGED));
    project.write(exclude, &written);
    project.sync(&[]).unwrap();
    assert_eq!(project.text(exclude).as_deref(), Some(EXCLUDED));
}

#[test]
fn a_folder_that_becomes_a_link_is_not_followed() {
    let project = Project::in_repository();
    let prepared = project.prepare(&[("out/a", "uno")]);
    let git = project.root().join(".git");
    std::fs::rename(git.join("info"), project.root().join("fuera")).unwrap();
    link_folder(&project.root().join("fuera"), &git.join("info"));
    let result = project.apply(&prepared, &mut || ControlFlow::Continue(()));
    assert_eq!(failure(result).1, PLAN_CHANGED);
    assert_eq!(project.text("fuera/exclude").as_deref(), Some(EXCLUDED));
}

#[test]
fn worktrees_never_lose_the_block_of_another() {
    let main = Project::in_repository();
    let names = ["a", "b", "c", "d", "e", "f"];
    let worktrees = names.map(|name| {
        let own = format!(".git/worktrees/{name}");
        main.write(&format!("{own}/commondir"), "../..\n");
        let worktree = Project::new();
        let target = main.root().join(&own);
        let target = target.to_str().unwrap().replace('\\', "/");
        worktree.write(".git", &format!("gitdir: {target}\n"));
        worktree
    });
    std::thread::scope(|scope| {
        for worktree in &worktrees {
            scope.spawn(|| {
                for _ in 0..8 {
                    worktree.sync(&[("out/a", "uno")]).unwrap();
                    worktree.sync(&[]).unwrap();
                }
                worktree.sync(&[("out/a", "uno")]).unwrap();
            });
        }
    });
    let text = main.text(".git/info/exclude").unwrap();
    for name in names {
        let start = format!("# >>> hydor .@{name}\n");
        assert_eq!(text.matches(&start).count(), 1, "{text}");
    }
    for worktree in &worktrees {
        worktree.sync(&[]).unwrap();
    }
    let left = main.text(".git/info/exclude").unwrap();
    assert_eq!(left.trim_end(), EXCLUDED);
}
