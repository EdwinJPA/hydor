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
    let project = Project::new();
    project.write("out/mine", "mío");
    project.sync(BEFORE).unwrap();
    die(&project, AFTER, steps).then_some(project)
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

#[test]
fn recovers_from_two_deaths() {
    const LESS: Files<'static> = &[("out/changed", "tres")];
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
                    assert_eq!(left, ["out/", "out/mine"], "{first} and {second} steps");
                }
            });
        }
    });
}
