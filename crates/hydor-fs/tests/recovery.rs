//! Repeating a `sync` that died at any point.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers may panic")]

mod support;

use std::ops::ControlFlow;

use hydor_core::state::Origin;
use hydor_fs::apply::Stop;
use support::{EXCLUDED, Files, Project};

const BEFORE: Files<'static> = &[
    ("out/same", "igual"),
    ("out/changed", "uno"),
    ("out/deleted", "uno"),
    ("out/old/deep/deleted", "uno"),
    ("out/turns", "archivo"),
    ("out/s.json#/hooks/Same", "igual"),
    ("out/s.json#/hooks/Stop", "uno"),
    ("out/s.json#/hooks/Gone", "uno"),
    ("out/s.json#/keys/same", "igual"),
    ("out/s.json#/keys/changed", "uno"),
    ("out/s.json#/keys/gone", "uno"),
];
const AFTER: Files<'static> = &[
    ("out/same", "igual"),
    ("out/changed", "dos"),
    ("out/created", "dos"),
    ("out/new/deep/created", "dos"),
    ("out/turns/folder", "dos"),
    ("out/s.json#/hooks/Same", "igual"),
    ("out/s.json#/hooks/Stop", "dos"),
    ("out/s.json#/hooks/New", "dos"),
    ("out/s.json#/keys/same", "igual"),
    ("out/s.json#/keys/changed", "dos"),
    ("out/s.json#/keys/new", "dos"),
];
const LATER: Files<'static> = &[
    ("out/changed", "tres"),
    ("out/new/deep/created", "tres"),
    ("out/s.json#/hooks/New", "tres"),
];

const EXCLUDE: &str = ".git/info/exclude";
const INCLUDE: &str = ".worktreeinclude";

/// Settings of the user before Hydor.
const SETTINGS: &str = "{\n    // mío\n    \"hooks\": {\n        \"Stop\": [\n            \"mío\"\n        ]\n    }\n}\n";

/// Applies some files and dies after `steps` steps, unless it has time to finish.
fn die(project: &Project, files: Files<'_>, steps: usize) -> bool {
    let prepared = project.prepare(files);
    let mut left = steps;
    let result = project.apply(&prepared, &mut || match left.checked_sub(1) {
        Some(less) => {
            left = less;
            ControlFlow::Continue(())
        }
        None => ControlFlow::Break(()),
    });
    match result {
        Ok(()) => false,
        Err(Stop::Interrupted) => true,
        Err(stop) => panic!("{stop:?}"),
    }
}

/// Project that died after `steps` steps, or nothing if it had time to finish.
fn dead_after(steps: usize) -> Option<Project> {
    let project = Project::in_repository();
    project.write("out/mine", "mío");
    project.write("out/s.json", SETTINGS);
    project.sync(BEFORE).unwrap();
    die(&project, AFTER, steps).then_some(project)
}

fn recovers_with(files: Files<'_>) -> usize {
    let expected = Project::in_repository();
    expected.write("out/mine", "mío");
    expected.write("out/s.json", SETTINGS);
    expected.sync(files).unwrap();
    let mut steps = 0;
    while let Some(project) = dead_after(steps) {
        project.sync(files).unwrap();
        assert_eq!(project.tree(), expected.tree(), "after {steps} steps");
        for file in [EXCLUDE, INCLUDE] {
            assert_eq!(
                project.text(file),
                expected.text(file),
                "after {steps} steps"
            );
        }
        for (file, text) in files.iter().filter(|(file, _)| !file.contains('#')) {
            assert_eq!(
                project.text(file).as_deref(),
                Some(*text),
                "after {steps} steps"
            );
        }
        let entries = |project: &Project| {
            let text = project.text("out/s.json").unwrap().replace("// mío", "");
            serde_json::from_str::<serde_json::Value>(&text).unwrap()
        };
        assert_eq!(entries(&project), entries(&expected), "after {steps} steps");
        let state = project.state();
        let target = &state.targets["out"];
        let files = target.files.values().map(|record| record.origin);
        let inside = target.json_keys.iter().chain(&target.json_entries);
        let entries = inside.map(|record| record.origin);
        assert!(
            files.chain(entries).all(|origin| origin == Origin::Created),
            "after {steps} steps"
        );
        project.sync(&[]).unwrap();
        let left: Vec<String> = project.tree().into_iter().collect();
        assert_eq!(
            left,
            ["out/", "out/mine", "out/s.json"],
            "after {steps} steps"
        );
        assert_eq!(
            project.text("out/s.json").as_deref(),
            Some(SETTINGS),
            "after {steps} steps"
        );
        assert_eq!(
            project.text(EXCLUDE).as_deref(),
            Some(EXCLUDED),
            "after {steps} steps"
        );
        steps += 1;
    }
    steps
}

#[test]
fn recovers_from_every_checkpoint() {
    assert!(recovers_with(AFTER) > 10);
}

#[test]
fn recovers_after_pack_change() {
    recovers_with(LATER);
}

#[test]
fn recovers_when_the_pack_goes_back() {
    recovers_with(BEFORE);
}

#[test]
fn edit_after_death_is_not_lost() {
    let mut steps = 1;
    while let Some(project) = dead_after(steps) {
        project.write("out/changed", "mío");
        let prepared = project.prepare(AFTER);
        assert!(prepared.plan.is_blocked(), "after {steps} steps");
        assert_eq!(project.text("out/changed").as_deref(), Some("mío"));
        steps += 1;
    }
}

#[test]
fn recovers_from_two_deaths() {
    const LESS: Files<'static> = &[("out/changed", "tres"), ("out/s.json#/hooks/Stop", "tres")];
    let steps = (0..).take_while(|steps| dead_after(*steps).is_some());
    std::thread::scope(|scope| {
        for first in steps {
            scope.spawn(move || {
                for second in 0.. {
                    let project = dead_after(first).unwrap();
                    if !die(&project, LESS, second) {
                        break;
                    }
                    project.sync(LESS).unwrap();
                    project.sync(&[]).unwrap();
                    let left: Vec<String> = project.tree().into_iter().collect();
                    assert_eq!(
                        left,
                        ["out/", "out/mine", "out/s.json"],
                        "{first} and {second} steps"
                    );
                    let excluded = project.text(EXCLUDE);
                    assert_eq!(
                        excluded.as_deref(),
                        Some(EXCLUDED),
                        "{first} and {second} steps"
                    );
                    let settings = project.text("out/s.json");
                    assert_eq!(
                        settings.as_deref(),
                        Some(SETTINGS),
                        "{first} and {second} steps"
                    );
                }
            });
        }
    });
}

#[test]
fn settings_edited_after_death_are_not_lost() {
    for steps in 1.. {
        let Some(project) = dead_after(steps) else {
            break;
        };
        let edited = project
            .text("out/s.json")
            .unwrap()
            .replace("// mío", "// mío, otra vez");
        project.write("out/s.json", &edited);
        project.sync(AFTER).unwrap();
        project.sync(&[]).unwrap();
        let expected = SETTINGS.replace("// mío", "// mío, otra vez");
        let left = project.text("out/s.json");
        assert_eq!(
            left.as_deref(),
            Some(expected.as_str()),
            "after {steps} steps"
        );
    }
}

#[test]
fn a_repository_created_later_is_recovered_too() {
    let without_git = || {
        let project = Project::new();
        project.sync(BEFORE).unwrap();
        project.make_repository();
        project
    };
    let mut steps = 0;
    loop {
        let project = without_git();
        if !die(&project, BEFORE, steps) {
            break;
        }
        project.sync(BEFORE).unwrap();
        assert!(project.text(INCLUDE).is_some());
        project.sync(&[]).unwrap();
        assert_eq!(project.text(INCLUDE), None, "after {steps} steps");
        let excluded = project.text(EXCLUDE);
        assert_eq!(excluded.as_deref(), Some(EXCLUDED), "after {steps} steps");
        steps += 1;
    }
    assert!(steps > 3);
}
