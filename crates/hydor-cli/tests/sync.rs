//! `hydor sync` from the command line.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;

use support::{SKILL, Sandbox};

const MAIN: &str = ".claude/skills/review/SKILL.md";

#[test]
fn first_sync_writes_and_records() {
    let sandbox = Sandbox::with_skill();
    sandbox.write("pack/skills/review/docs/a.md", "uno\n");
    let run = sandbox.run(&["sync"]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    insta::assert_snapshot!("first_sync_text", run.stdout);
    assert_eq!(
        sandbox.text(MAIN),
        "---\nname: \"review\"\ndescription: \"Revisa\"\n---\nPasos\n"
    );
    insta::assert_snapshot!("first_sync_state", sandbox.text(".hydor/state.json"));
    insta::assert_snapshot!("first_sync_lock", sandbox.text("hydor.lock"));
}

#[test]
fn pack_change_updates_and_removes() {
    let sandbox = Sandbox::with_skill();
    sandbox.write("pack/skills/review/docs/a.md", "uno\n");
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    sandbox.write(
        "pack/skills/review/SKILL.md",
        SKILL.replace("Pasos", "Otros"),
    );
    fs::remove_file(sandbox.path("pack/skills/review/docs/a.md")).unwrap();
    let run = sandbox.run(&["sync", "--json"]);
    assert_eq!(run.code, 0);
    let data = &run.json()["data"];
    assert_eq!(
        (&data["applied"], &data["failed_at"]),
        (&true.into(), &().into())
    );
    assert_eq!(data["summary"]["update"], 1);
    let operations = data["targets"][0]["changes"][0]["operations"]
        .as_array()
        .unwrap()
        .clone();
    let operations: Vec<&str> = operations
        .iter()
        .map(|found| found["op"].as_str().unwrap())
        .collect();
    assert_eq!(operations, ["write", "delete"]);
    assert!(sandbox.text(MAIN).ends_with("Otros\n"));
    assert!(!sandbox.path("project/.claude/skills/review/docs").exists());
}

#[test]
fn removed_skill_leaves_no_trace() {
    let sandbox = Sandbox::with_skill();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    fs::remove_dir_all(sandbox.path("pack/skills")).unwrap();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    assert!(!sandbox.path("project/.claude").exists());
}

#[test]
fn second_sync_touches_nothing() {
    let sandbox = Sandbox::with_skill();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    let before = sandbox.tree();
    let run = sandbox.run(&["sync"]);
    assert_eq!(run.code, 0);
    assert!(run.stdout.contains("Sin cambios"), "{}", run.stdout);
    assert_eq!(sandbox.tree(), before);
}

#[test]
fn expect_plan_rejects_other_plan() {
    let sandbox = Sandbox::with_skill();
    let plan = sandbox.run(&["plan", "--json"]).json();
    let hash = plan["data"]["plan_hash"].as_str().unwrap().to_owned();
    sandbox.write(
        "pack/skills/review/SKILL.md",
        SKILL.replace("Pasos", "Otros"),
    );
    let run = sandbox.run(&["sync", "--json", "--expect-plan", &hash]);
    assert_eq!(
        (run.code, run.codes()),
        (3, vec!["plan.changed".to_owned()])
    );
    assert!(!sandbox.path("project/.claude").exists());
    assert!(!sandbox.path("project/.hydor").exists());

    sandbox.write("pack/skills/review/SKILL.md", SKILL);
    assert_eq!(sandbox.run(&["sync", "--expect-plan", &hash]).code, 0);
}

#[test]
fn check_counts_changes_with_state_and_lock() {
    let sandbox = Sandbox::with_skill();
    assert_eq!(
        sandbox.run(&["plan", "--check"]).code,
        2,
        "there is no lock"
    );
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    assert_eq!(sandbox.run(&["plan", "--check"]).code, 0);

    fs::remove_dir_all(sandbox.path("project/.hydor")).unwrap();
    fs::remove_dir_all(sandbox.path("project/.claude")).unwrap();
    assert_eq!(sandbox.run(&["plan", "--check"]).code, 0, "a fresh clone");

    assert_eq!(sandbox.run(&["sync"]).code, 0);
    sandbox.write(
        "pack/skills/review/SKILL.md",
        SKILL.replace("Pasos", "Otros"),
    );
    let run = sandbox.run(&["plan", "--check", "--json"]);
    assert_eq!(
        (run.code, &run.json()["data"]["lock_changed"]),
        (2, &true.into())
    );
}

#[test]
fn missing_manifest_creates_nothing() {
    let sandbox = Sandbox::new();
    let run = support::run_in(&sandbox.path("pack"), &["sync", "--json"]);
    assert_eq!(
        (run.code, run.codes()),
        (1, vec!["manifest.not_found".to_owned()])
    );
    assert!(!sandbox.path("pack/.hydor").exists());
}

#[test]
fn verbose_output_goes_to_stderr() {
    let sandbox = Sandbox::with_skill();
    let quiet = sandbox.run(&["plan"]);
    let stages = sandbox.run(&["plan", "-v"]);
    assert_eq!(stages.stdout, quiet.stdout);
    assert!(stages.stderr.contains("packs: "), "{}", stages.stderr);
    assert!(!stages.stderr.contains(MAIN));
    let details = sandbox.run(&["sync", "-vv"]);
    assert!(details.stderr.contains(MAIN), "{}", details.stderr);
    assert!(!details.stderr.contains("Pasos"));
}
