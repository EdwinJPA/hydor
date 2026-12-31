//! Approvals of what runs commands or widens permissions.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;

use serde_json::json;
use support::Sandbox;

const RISKY: &str = "---\ndescription: x\nextensions:\n  claude:\n    allowed-tools: Read, Bash(.claude/skills/review/run.sh)\n---\nPasos\n";
const MAIN: &str = ".claude/skills/review/SKILL.md";

/// Project whose pack has the skill `review`, which needs an approval, and a script.
fn risky() -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.write("pack/skills/review/SKILL.md", RISKY);
    sandbox.write("pack/skills/review/run.sh", "ls\n");
    sandbox
}

fn codes(sandbox: &Sandbox, args: &[&str]) -> (i32, Vec<String>) {
    let args = [args, &["--json"]].concat();
    let run = sandbox.run(&args);
    (run.code, run.codes())
}

fn one(code: i32, name: &str) -> (i32, Vec<String>) {
    (code, vec![name.to_owned()])
}

const DONE: (i32, Vec<String>) = (0, Vec::new());

#[test]
fn missing_approval_writes_nothing() {
    let sandbox = risky();
    let before = sandbox.tree().into_keys().collect::<Vec<_>>();
    let run = sandbox.run(&["sync"]);
    assert_eq!(run.code, 3);
    insta::assert_snapshot!(
        "missing_approval",
        format!("{}----\n{}", run.stdout, run.stderr)
    );
    assert_eq!(sandbox.tree().into_keys().collect::<Vec<_>>(), before);
    assert!(!sandbox.data().exists());
}

#[test]
fn json_never_prompts() {
    let sandbox = risky();
    let run = sandbox.run(&["sync", "--json"]);
    assert_eq!((run.code, run.codes()), one(3, "trust.required"));
    let data = &run.json()["data"];
    assert_eq!(data["applied"], false);
    assert_eq!(data["summary"]["requires_trust"], 1);
    let change = &data["targets"][0]["changes"][0];
    assert_eq!(change["action"], "create");
    let detail = "Bash(.claude/skills/review/run.sh)";
    let grants = json!([{"kind": "widens_permissions", "detail": detail, "context": null}]);
    assert_eq!(change["trust"], json!({"reason": "new", "grants": grants}));
}

#[test]
fn approve_covers_only_named_resource() {
    let sandbox = risky();
    sandbox.write("pack/commands/log.md", "!`git log`\n");
    let run = sandbox.run(&["sync", "--approve", "p:skill/review", "--json"]);
    assert_eq!((run.code, run.codes()), one(3, "trust.required"));
    assert_eq!(run.json()["diagnostics"][0]["resource"], "p:command/log");
    assert!(!sandbox.path("project").join(MAIN).exists());
    let both = [
        "sync",
        "--approve",
        "p:skill/review",
        "--approve",
        "p:command/log",
    ];
    assert_eq!(codes(&sandbox, &both), DONE);
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
}

#[test]
fn yes_approves_all() {
    let sandbox = risky();
    let run = sandbox.run(&["sync", "--yes"]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    insta::assert_snapshot!("approved", run.stdout);
    let files = fs::read_dir(sandbox.data().join("approvals")).unwrap();
    let files: Vec<_> = files.map(|file| file.unwrap().path()).collect();
    assert_eq!(files.len(), 1);
    let stored = fs::read_to_string(&files[0]).unwrap();
    let stored: serde_json::Value = serde_json::from_str(&stored).unwrap();
    assert!(
        stored["approvals"]["p:skill/review"].is_string(),
        "{stored}"
    );
    assert!(
        stored["project"].as_str().unwrap().ends_with("/project"),
        "{stored}"
    );
}

#[test]
fn rejects_unknown_resource_id() {
    let sandbox = risky();
    for id in ["p:skill/nada", "review", ""] {
        let found = codes(&sandbox, &["sync", "--yes", "--approve", id]);
        assert_eq!(found, one(1, "cli.unknown_resource"), "{id}");
    }
    assert!(!sandbox.path("project").join(MAIN).exists());
}

#[test]
fn asset_change_asks_again() {
    let sandbox = risky();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    sandbox.write("pack/skills/review/run.sh", "rm x\n");
    let run = sandbox.run(&["sync", "--json"]);
    assert_eq!((run.code, run.codes()), one(3, "trust.changed"));
    let change = &run.json()["data"]["targets"][0]["changes"][0];
    assert_eq!(
        (&change["action"], &change["trust"]["reason"]),
        (&json!("update"), &json!("changed"))
    );
    assert_eq!(sandbox.text(".claude/skills/review/run.sh"), "ls\n");
}

#[test]
fn approved_resource_does_not_ask_twice() {
    let sandbox = risky();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    fs::remove_dir_all(sandbox.path("project/.claude")).unwrap();
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
}

#[test]
fn unrelated_change_does_not_ask() {
    let sandbox = risky();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    sandbox.write("pack/rules/capas.md", "Siempre\n");
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
}

#[test]
fn approvals_inside_project_are_ignored() {
    let author = risky();
    assert_eq!(codes(&author, &["sync", "--yes"]), DONE);
    let approvals = fs::read_dir(author.data().join("approvals")).unwrap();
    let approvals = approvals.last().unwrap().unwrap().path();
    let name = approvals.file_name().unwrap().to_str().unwrap();
    let text = fs::read_to_string(&approvals).unwrap();
    let victim = risky();
    for folder in [
        "project/.hydor",
        "project/.hydor/approvals",
        "project/approvals",
        "data/approvals",
    ] {
        victim.write(&format!("{folder}/{name}"), &text);
        victim.write(&format!("{folder}/approvals.json"), &text);
    }
    assert_eq!(codes(&victim, &["sync"]), one(3, "trust.required"));
}

#[test]
fn failed_sync_stores_no_approval() {
    let sandbox = risky();
    sandbox.write("project/.claude/skills/review", "mío\n");
    assert_eq!(
        codes(&sandbox, &["sync", "--yes"]),
        (3, vec!["fs.blocked_path".to_owned(); 2])
    );
    assert!(!sandbox.data().exists());
    fs::remove_file(sandbox.path("project/.claude/skills/review")).unwrap();
    assert_eq!(codes(&sandbox, &["sync"]), one(3, "trust.required"));
}

#[test]
fn present_but_unapproved_is_reported() {
    let sandbox = risky();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    fs::remove_dir_all(sandbox.data()).unwrap();
    let run = sandbox.run(&["plan", "--check", "--json"]);
    assert_eq!((run.code, run.codes()), DONE);
    let change = &run.json()["data"]["targets"][0]["changes"][0];
    assert_eq!(
        (&change["action"], &change["operations"]),
        (&json!("approve"), &json!([]))
    );
    assert_eq!(codes(&sandbox, &["sync"]), one(3, "trust.required"));

    fs::remove_dir_all(sandbox.path("project/.hydor")).unwrap();
    let run = sandbox.run(&["plan", "--check", "--json"]);
    assert_eq!(run.code, 0);
    let change = &run.json()["data"]["targets"][0]["changes"][0];
    assert_eq!(
        (&change["action"], &change["trust"]["reason"]),
        (&json!("adopt"), &json!("new"))
    );
    assert_eq!(codes(&sandbox, &["sync"]), one(3, "trust.required"));
    assert!(!sandbox.path("project/.hydor").exists());
}

#[test]
fn unwanted_approvals_are_forgotten() {
    let sandbox = risky();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    fs::remove_dir_all(sandbox.path("pack/skills")).unwrap();
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    assert_eq!(
        fs::read_dir(sandbox.data().join("approvals"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn clean_forgets_approvals_unless_it_keeps_something() {
    let sandbox = risky();
    let stored = || {
        fs::read_dir(sandbox.data().join("approvals"))
            .unwrap()
            .count()
    };
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    sandbox.write(&format!("project/{MAIN}"), "editado\n");
    assert_eq!(codes(&sandbox, &["clean"]), one(0, "fs.kept_edited"));
    assert_eq!(stored(), 1);
    assert_eq!(codes(&sandbox, &["clean", "--force"]), DONE);
    assert_eq!(stored(), 0);
}

#[test]
fn invalid_approvals_are_not_overwritten() {
    let sandbox = risky();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let file = fs::read_dir(sandbox.data().join("approvals")).unwrap();
    let file = file.last().unwrap().unwrap().path();
    fs::write(&file, "roto").unwrap();
    for command in ["plan", "sync", "status"] {
        assert_eq!(codes(&sandbox, &[command]), one(1, "trust.store_invalid"));
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), "roto");
}

#[test]
fn a_relative_data_folder_is_rejected() {
    let sandbox = risky();
    let data = std::path::Path::new("datos");
    let run = support::run_with(&sandbox.path("project"), &["sync", "--yes", "--json"], data);
    assert_eq!((run.code, run.codes()), one(1, "cli.invalid_data_folder"));
}

#[test]
fn every_grant_kind_requires_approval() {
    let sandbox = Sandbox::new();
    let claude = |field: &str| {
        format!("---\ndescription: x\nextensions:\n  claude:\n    {field}\n---\nhola\n")
    };
    let hooks = "hooks: {Stop: [{hooks: [{type: command, command: ls}]}]}";
    let shared = [
        ("hooks", claude(hooks)),
        ("tools", claude("allowed-tools: Bash")),
        ("unknown", claude("futureField: true")),
        ("inline", "---\ndescription: x\n---\n!`ls`\n".to_owned()),
        (
            "block",
            "---\ndescription: x\n---\n```!\nls\n```\n".to_owned(),
        ),
    ];
    let mut expected = 0;
    for (name, text) in &shared {
        sandbox.write(&format!("pack/skills/s-{name}/SKILL.md"), text);
        sandbox.write(&format!("pack/commands/c-{name}.md"), text);
        expected += 2;
    }
    let mode = |mode: &str| claude(&format!("permissionMode: {mode}"));
    for (name, text) in [
        ("hooks", claude(hooks)),
        ("bypass", mode("bypassPermissions")),
        ("edits", mode("acceptEdits")),
        ("auto", mode("auto")),
        ("memory", claude("memory: user")),
        ("prompt", claude("initialPrompt: x")),
        ("omit", claude("omitClaudeMd: true")),
        ("experimental", claude("experimental: {}")),
        ("unknown", claude("futureField: true")),
    ] {
        sandbox.write(&format!("pack/agents/a-{name}.md"), text);
        expected += 1;
    }
    let run = sandbox.run(&["sync", "--json"]);
    let missing = run.codes();
    let missing = missing.iter().filter(|code| *code == "trust.required");
    assert_eq!((run.code, missing.count()), (3, expected));
    assert!(!sandbox.path("project/.claude").exists());
}
