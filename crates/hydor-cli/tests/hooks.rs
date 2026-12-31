//! Hooks inside the settings that the user also edits.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use serde_json::{Value, json};
use support::Sandbox;

const SETTINGS: &str = ".claude/settings.local.json";
const HOOK: &str = "event = \"post_tool_use\"\nmatcher = \"Edit\"\nrun.command = \"cargo fmt\"\n";
const MINE: &str = "// arriba\n{\n    \"permissions\": {\n        \"allow\": [\"Bash(ls)\"]\n    },\n    \"hooks\": {\n        // mío\n        \"PostToolUse\": [\n            {\n                \"matcher\": \"Bash\",\n                \"hooks\": [{\"type\": \"command\", \"command\": \"mío\"}]\n            }\n        ]\n    }\n}\n";
const ENTRY: &str = "            {\n                \"hooks\": [\n                    {\n                        \"command\": \"cargo fmt\",\n                        \"type\": \"command\"\n                    }\n                ],\n                \"matcher\": \"Edit\"\n            }";

fn project() -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.write("pack/hooks/fmt.toml", HOOK);
    sandbox
}

fn with_settings(settings: &str) -> Sandbox {
    let sandbox = project();
    sandbox.write(&format!("project/{SETTINGS}"), settings);
    sandbox
}

fn codes(sandbox: &Sandbox, args: &[&str]) -> (i32, Vec<String>) {
    let run = sandbox.run(&[args, &["--json"]].concat());
    (run.code, run.codes())
}

const DONE: (i32, Vec<String>) = (0, Vec::new());

fn one(code: i32, name: &str) -> (i32, Vec<String>) {
    (code, vec![name.to_owned()])
}

#[test]
fn clean_restores_settings() {
    let sandbox = with_settings(MINE);
    let run = sandbox.run(&["sync", "--yes"]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    insta::assert_snapshot!("hook_sync", run.stdout);
    let expected = MINE.replace(
        "\"command\": \"mío\"}]\n            }\n",
        &format!("\"command\": \"mío\"}}]\n            }},\n{ENTRY}\n"),
    );
    assert_eq!(sandbox.text(SETTINGS), expected);
    assert_eq!(codes(&sandbox, &["clean"]), DONE);
    assert_eq!(sandbox.text(SETTINGS), MINE);
    assert!(!sandbox.path("project/.hydor").exists());
}

#[test]
fn clean_removes_created_settings() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    assert!(sandbox.path("project").join(SETTINGS).exists());
    let run = sandbox.run(&["clean", "--json"]);
    let removed = json!([{"op": "remove_json", "path": SETTINGS, "pointer": "/hooks/PostToolUse"}]);
    assert_eq!(run.json()["data"]["removed"], removed);
    assert!(!sandbox.path("project/.claude").exists());
}

#[test]
fn plan_shows_the_entry() {
    let sandbox = with_settings(MINE);
    let run = sandbox.run(&["plan", "--diff"]);
    insta::assert_snapshot!("hook_plan", run.stdout);
    let run = sandbox.run(&["plan", "--diff", "--json"]);
    let change = &run.json()["data"]["targets"][0]["changes"][0];
    let operation = &change["operations"][0];
    assert_eq!(
        (&operation["op"], &operation["before"]),
        (&json!("merge_json"), &Value::Null)
    );
    let after: Value = serde_json::from_str(operation["after"].as_str().unwrap()).unwrap();
    assert_eq!(after["matcher"], "Edit");
    let grant = json!({"kind": "runs_command", "detail": "cargo fmt", "context": "evento PostToolUse, matcher Edit, shell por defecto"});
    assert_eq!(change["trust"]["grants"], json!([grant]));
}

#[test]
fn identical_user_hook_survives_clean() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let mut settings: Value = serde_json::from_str(&sandbox.text(SETTINGS)).unwrap();
    let entries = settings["hooks"]["PostToolUse"].as_array_mut().unwrap();
    entries.push(entries[0].clone());
    sandbox.write(&format!("project/{SETTINGS}"), settings.to_string());
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    assert_eq!(codes(&sandbox, &["clean"]), DONE);
    let left: Value = serde_json::from_str(&sandbox.text(SETTINGS)).unwrap();
    assert_eq!(left["hooks"]["PostToolUse"].as_array().unwrap().len(), 1);
}

#[test]
fn reformatted_file_has_no_changes() {
    let sandbox = with_settings("{\"model\": \"opus\"}");
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let settings: Value = serde_json::from_str(&sandbox.text(SETTINGS)).unwrap();
    sandbox.write(&format!("project/{SETTINGS}"), settings.to_string());
    let run = sandbox.run(&["plan", "--check", "--json"]);
    assert_eq!(
        (run.code, &run.json()["data"]["targets"][0]["changes"]),
        (0, &json!([]))
    );
}

#[test]
fn edited_hook_blocks_sync() {
    let sandbox = with_settings(MINE);
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let edited = sandbox
        .text(SETTINGS)
        .replace("cargo fmt", "cargo fmt --all");
    sandbox.write(&format!("project/{SETTINGS}"), &edited);
    let run = sandbox.run(&["sync"]);
    assert_eq!(run.code, 3);
    insta::assert_snapshot!("hook_edited", run.stderr);
    assert_eq!(sandbox.text(SETTINGS), edited);
    let place = format!("--force={SETTINGS}#/hooks/PostToolUse");
    assert_eq!(codes(&sandbox, &["sync", &place]), DONE);
    assert_eq!(sandbox.text(SETTINGS).matches("cargo fmt").count(), 2);
    let other = format!("--force={SETTINGS}#/hooks/Stop");
    assert_eq!(
        codes(&sandbox, &["sync", &other]),
        one(1, "cli.unknown_destination")
    );
}

#[test]
fn clean_shows_an_edited_hook() {
    let sandbox = project();
    sandbox.write(
        "pack/hooks/check/hook.toml",
        "event = \"stop\"\n[run]\nprogram = \"sh\"\nargs = [\"${pack_root}/a.sh\"]\n",
    );
    sandbox.write("pack/hooks/check/a.sh", "ls\n");
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let edited = sandbox.text(SETTINGS).replace("\"sh\"", "\"bash\"");
    sandbox.write(&format!("project/{SETTINGS}"), edited);
    let script = sandbox.path("project/.claude/hydor/p/check/a.sh");
    assert_eq!(codes(&sandbox, &["clean"]), one(0, "fs.entry_missing"));
    assert!(script.exists() && sandbox.text(SETTINGS).contains("bash"));
    assert_eq!(
        codes(&sandbox, &["clean", "--force"]),
        one(0, "fs.entry_missing")
    );
    assert!(!script.exists() && sandbox.text(SETTINGS).contains("bash"));
    assert!(!sandbox.path("project/.hydor").exists());
}

#[test]
fn row_13_reports_invalid_json() {
    let conflict = "{\n<<<<<<< HEAD\n  \"a\": 1\n=======\n";
    let sandbox = with_settings(conflict);
    sandbox.write("pack/rules/a.md", "Siempre\n");
    for command in ["plan", "sync"] {
        let run = sandbox.run(&[command, "--json"]);
        assert_eq!((run.code, run.codes()), one(3, "fs.invalid_json"));
        let at = json!({"file": SETTINGS, "line": 2, "column": 1});
        assert_eq!(run.json()["diagnostics"][0]["location"], at);
    }
    assert_eq!(sandbox.text(SETTINGS), conflict);
    assert!(!sandbox.path("project/.claude/rules").exists());

    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    sandbox.write(&format!("project/{SETTINGS}"), conflict);
    let run = sandbox.run(&["clean", "--force", "--json"]);
    assert_eq!((run.code, run.codes()), one(3, "fs.invalid_json"));
    assert_eq!(run.json()["data"]["removed"], json!([]));
    assert_eq!(sandbox.text(SETTINGS), conflict);
}

#[test]
fn invalid_settings_are_not_printed() {
    let sandbox = with_settings("{\n  \"env\": {\"TOKEN\": \"abc123\" oops}\n}\n");
    let run = sandbox.run(&["plan"]);
    assert!(run.stderr.contains("settings.local.json"), "{}", run.stderr);
    assert!(!run.stderr.contains("abc123"), "{}", run.stderr);
}

#[test]
fn creates_missing_containers() {
    let original = "{\n  \"permissions\": {}\n}\n";
    let sandbox = with_settings(original);
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let settings: Value = serde_json::from_str(&sandbox.text(SETTINGS)).unwrap();
    assert!(settings["hooks"]["PostToolUse"][0].is_object());
    assert_eq!(codes(&sandbox, &["clean"]), DONE);
    assert_eq!(sandbox.text(SETTINGS), original);
}

#[test]
fn hook_asset_change_asks_again() {
    let sandbox = Sandbox::new();
    sandbox.write(
        "pack/hooks/check/hook.toml",
        "event = \"stop\"\nrun.command = \"sh ${pack_root}/check.sh\"\n",
    );
    sandbox.write("pack/hooks/check/check.sh", "ls\n");
    assert_eq!(codes(&sandbox, &["sync"]), one(3, "trust.required"));
    assert_eq!(
        codes(&sandbox, &["sync", "--approve", "p:hook/check"]),
        DONE
    );
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    sandbox.write("pack/hooks/check/check.sh", "pwd\n");
    assert_eq!(codes(&sandbox, &["sync"]), one(3, "trust.changed"));
}

#[test]
fn hooks_move_to_the_file_of_the_team() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let manifest = format!(
        "{}[targets.claude]\nhooks_file = \"project\"\n",
        support::MANIFEST
    );
    sandbox.write("project/hydor.toml", manifest);
    assert_eq!(codes(&sandbox, &["sync"]), one(3, "trust.changed"));
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    assert!(!sandbox.path("project").join(SETTINGS).exists());
    assert!(sandbox.text(".claude/settings.json").contains("cargo fmt"));
}

#[test]
fn a_team_settings_file_is_checked_without_state() {
    let sandbox = project();
    let manifest = format!(
        "{}[targets.claude]\nhooks_file = \"project\"\n",
        support::MANIFEST
    );
    sandbox.write("project/hydor.toml", manifest);
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    std::fs::remove_dir_all(sandbox.path("project/.hydor")).unwrap();
    assert_eq!(codes(&sandbox, &["plan", "--check"]), DONE);
    sandbox.write("pack/hooks/fmt.toml", HOOK.replace("fmt", "check"));
    assert_eq!(codes(&sandbox, &["plan", "--check"]).0, 2);
}

#[test]
fn a_sync_that_died_after_the_settings_is_finished() {
    let sandbox = with_settings(MINE);
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let state: Value = serde_json::from_str(&sandbox.text(".hydor/state.json")).unwrap();
    let entry = state["targets"]["claude"]["json_entries"][0].clone();
    let journal = json!({
        "schema_version": 1,
        "targets": {},
        "created": {"dirs": [], "json_containers": []},
        "blocks": [],
        "pending": {"dirs": [], "blocks": [], "files": [{
            "path": SETTINGS,
            "after": format!("sha256:{}", "0".repeat(64)),
            "temp": null,
            "target": "claude",
            "record": null,
            "json": {"keys": [], "entries": [entry], "before": [], "containers": []},
        }]},
    });
    sandbox.write("project/.hydor/state.json", journal.to_string());
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    assert_eq!(sandbox.text(SETTINGS).matches("cargo fmt").count(), 1);
    assert_eq!(codes(&sandbox, &["clean"]), DONE);
    assert_eq!(sandbox.text(SETTINGS), MINE);
}
