//! Repeating a `sync` that died at any point.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers may panic")]

mod support;

use std::ops::ControlFlow;

use hydor_core::state::Origin;
use hydor_fs::apply::Stop;
use support::{Files, Project};

const BEFORE: Files<'static> = &[
    ("out/same", "igual"),
    ("out/changed", "uno"),
    ("out/deleted", "uno"),
    ("out/old/deep/deleted", "uno"),
    ("out/turns", "archivo"),
];
const AFTER: Files<'static> = &[
    ("out/same", "igual"),
    ("out/changed", "dos"),
    ("out/created", "dos"),
    ("out/new/deep/created", "dos"),
    ("out/turns/folder", "dos"),
];
const LATER: Files<'static> = &[("out/changed", "tres"), ("out/new/deep/created", "tres")];

/// Project that died after `steps` steps, or nothing if it had time to finish.
fn dead_after(steps: usize) -> Option<Project> {
    let project = Project::new();
    project.write("out/mine", "mío");
    project.sync(BEFORE).unwrap();
    let prepared = project.prepare(AFTER);
    let mut left = steps;
    let result = project.apply(&prepared, &mut || match left.checked_sub(1) {
        Some(less) => {
            left = less;
            ControlFlow::Continue(())
        }
        None => ControlFlow::Break(()),
    });
    match result {
        Ok(()) => None,
        Err(Stop::Interrupted) => Some(project),
        Err(stop) => panic!("{stop:?}"),
    }
}

fn recovers_with(files: Files<'_>) -> usize {
    let expected = Project::new();
    expected.write("out/mine", "mío");
    expected.sync(files).unwrap();
    let mut steps = 0;
    while let Some(project) = dead_after(steps) {
        project.sync(files).unwrap();
        assert_eq!(project.tree(), expected.tree(), "after {steps} steps");
        for (file, text) in files {
            assert_eq!(
                project.text(file).as_deref(),
                Some(*text),
                "after {steps} steps"
            );
        }
        let state = project.state();
        let mut records = state.targets["out"].files.values();
        assert!(
            records.all(|record| record.origin == Origin::Created),
            "after {steps} steps"
        );
        project.sync(&[]).unwrap();
        let left: Vec<String> = project.tree().into_iter().collect();
        assert_eq!(left, ["out/", "out/mine"], "after {steps} steps");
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
