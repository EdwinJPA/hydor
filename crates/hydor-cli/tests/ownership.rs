//! What belongs to the user stays as it is.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;

use support::{SKILL, Sandbox};

const MAIN: &str = ".claude/skills/review/SKILL.md";

fn synced() -> Sandbox {
    let sandbox = Sandbox::with_skill();
    sandbox.write("pack/skills/review/a.md", "uno\n");
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    sandbox
}

fn codes(sandbox: &Sandbox) -> (i32, Vec<String>) {
    let run = sandbox.run(&["sync", "--json"]);
    (run.code, run.codes())
}

fn one(code: i32, name: &str) -> (i32, Vec<String>) {
    (code, vec![name.to_owned()])
}

#[test]
fn conflict_changes_nothing() {
    let sandbox = Sandbox::with_skill();
    sandbox.write("pack/skills/other/SKILL.md", SKILL);
    sandbox.write(&format!("project/{MAIN}"), "mío\n");
    let before = sandbox.tree();
    assert_eq!(codes(&sandbox), one(3, "fs.conflict"));
    assert_eq!(
        sandbox.tree().keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>()
    );
    assert_eq!(sandbox.text(MAIN), "mío\n");
}

#[test]
fn lost_state_is_adopted() {
    let sandbox = synced();
    fs::remove_dir_all(sandbox.path("project/.hydor")).unwrap();
    assert_eq!(codes(&sandbox), (0, vec![]));
    let state = sandbox.text(".hydor/state.json");
    assert_eq!(state.matches("\"adopted\"").count(), 2);
    assert!(!state.contains("\"created\": \""), "{state}");
}

#[test]
fn undesired_adopted_file_is_kept() {
    let sandbox = synced();
    fs::remove_dir_all(sandbox.path("project/.hydor")).unwrap();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    fs::remove_dir_all(sandbox.path("pack/skills")).unwrap();
    assert_eq!(codes(&sandbox), one(0, "fs.kept_adopted"));
    assert!(sandbox.path(&format!("project/{MAIN}")).exists());
    assert_eq!(codes(&sandbox), (0, vec![]));
}

#[test]
fn edited_file_blocks_update() {
    let sandbox = synced();
    sandbox.write(&format!("project/{MAIN}"), "mío\n");
    sandbox.write(
        "pack/skills/review/SKILL.md",
        SKILL.replace("Pasos", "Otros"),
    );
    assert_eq!(codes(&sandbox), one(3, "fs.drift"));
    assert_eq!(sandbox.text(MAIN), "mío\n");
}

#[test]
fn undesired_edited_file_is_kept() {
    let sandbox = synced();
    sandbox.write(&format!("project/{MAIN}"), "mío\n");
    fs::remove_dir_all(sandbox.path("pack/skills")).unwrap();
    assert_eq!(codes(&sandbox), one(0, "fs.kept_edited"));
    assert_eq!(sandbox.text(MAIN), "mío\n");
    assert_eq!(sandbox.text(".claude/skills/review/a.md"), "uno\n");
}

#[test]
fn deleted_file_is_restored() {
    let sandbox = synced();
    fs::remove_file(sandbox.path(&format!("project/{MAIN}"))).unwrap();
    assert_eq!(codes(&sandbox), (0, vec![]));
    assert!(sandbox.text(MAIN).contains("Pasos"));
}

#[test]
fn forged_state_is_rejected() {
    let sandbox = synced();
    let valid = sandbox.text(".hydor/state.json");
    sandbox.write("project/CLAUDE.md", "mío\n");
    sandbox.write("project/.claude/skills/review/CLAUDE.md", "mío\n");
    for path in [
        "CLAUDE.md",
        "src/main.rs",
        ".claude/settings.json",
        ".claude/skills/review/CLAUDE.md",
    ] {
        sandbox.write("project/.hydor/state.json", valid.replace(MAIN, path));
        assert_eq!(
            codes(&sandbox),
            one(1, "state.foreign_destination"),
            "{path}"
        );
    }
    assert_eq!(sandbox.text("CLAUDE.md"), "mío\n");
}

#[test]
fn forged_journal_is_rejected() {
    let sandbox = synced();
    sandbox.write("project/src/main.rs", "mío\n");
    let hash = "sha256:".to_owned() + &"0".repeat(64);
    let journal = format!(
        "\"pending\": {{\"plan_hash\": \"{hash}\", \"dirs\": [], \"files\": [{{\"path\": \"{MAIN}\", \
         \"before\": null, \"after\": null, \"temp\": \"src/main.rs\", \"target\": \"claude\", \"record\": null}}]}}"
    );
    let state = sandbox
        .text(".hydor/state.json")
        .replace("\"pending\": null", &journal);
    sandbox.write("project/.hydor/state.json", state);
    assert_eq!(codes(&sandbox), one(1, "state.foreign_destination"));
    assert_eq!(sandbox.text("src/main.rs"), "mío\n");
}

#[test]
fn invalid_state_is_not_overwritten() {
    let sandbox = synced();
    sandbox.write("project/.hydor/state.json", "{ roto");
    for command in ["sync", "plan", "status"] {
        let run = sandbox.run(&[command, "--json"]);
        assert_eq!(
            (run.code, run.codes()),
            one(1, "state.invalid"),
            "{command}"
        );
    }
    assert_eq!(sandbox.text(".hydor/state.json"), "{ roto");
}

#[test]
fn forbidden_files_are_untouched() {
    let sandbox = Sandbox::with_skill();
    for file in [
        "CLAUDE.md",
        "AGENTS.md",
        ".claude/CLAUDE.md",
        ".claude/agent-memory/a.md",
    ] {
        sandbox.write(&format!("project/{file}"), "mío\n");
    }
    let before = sandbox.tree();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    let after = sandbox.tree();
    for (path, content) in before.iter().filter(|(_, (bytes, _))| bytes.is_some()) {
        assert_eq!(after.get(path), Some(content), "{}", path.display());
    }
}
