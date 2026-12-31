//! Projects that use a part of their packs.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use serde_json::json;
use support::{MANIFEST, SKILL, Sandbox};

const PROFILES: &str = "[profiles.backend]\nexclude = [\"p:skill/deploy\"]\n[profiles.todo]\n";

/// Project with the skills `review` and `deploy`, and the profile `backend` in use.
fn project() -> Sandbox {
    let sandbox = Sandbox::with_skill();
    sandbox.write("pack/skills/deploy/SKILL.md", SKILL);
    let manifest = MANIFEST.replace("[sources]", "profile = \"backend\"\n[sources]");
    sandbox.write("project/hydor.toml", manifest + PROFILES);
    sandbox
}

fn codes(sandbox: &Sandbox, args: &[&str]) -> (i32, Vec<String>) {
    let run = sandbox.run(&[args, &["--json"]].concat());
    (run.code, run.codes())
}

const DONE: (i32, Vec<String>) = (0, Vec::new());

fn has(sandbox: &Sandbox, skill: &str) -> bool {
    let path = format!("project/.claude/skills/{skill}/SKILL.md");
    sandbox.path(&path).exists()
}

#[test]
fn profile_option_overrides_manifest() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    assert!(has(&sandbox, "review") && !has(&sandbox, "deploy"));
    assert_eq!(codes(&sandbox, &["sync", "--profile", "todo"]), DONE);
    assert!(has(&sandbox, "review") && has(&sandbox, "deploy"));
    let run = sandbox.run(&["--profile", "nada", "plan"]);
    assert_eq!(run.code, 1);
    insta::assert_snapshot!("unknown_profile", run.stderr);
}

#[test]
fn leaving_profile_removes_skill() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--profile", "todo"]), DONE);
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    assert!(has(&sandbox, "review") && !has(&sandbox, "deploy"));
}

#[test]
fn an_edited_skill_that_leaves_the_profile_is_kept() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--profile", "todo"]), DONE);
    sandbox.write("project/.claude/skills/deploy/SKILL.md", "editado\n");
    let expected = (0, vec!["fs.kept_edited".to_owned()]);
    assert_eq!(codes(&sandbox, &["sync"]), expected);
    assert_eq!(sandbox.text(".claude/skills/deploy/SKILL.md"), "editado\n");
}

#[test]
fn status_lists_not_included() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    insta::assert_snapshot!("status_with_profile", sandbox.run(&["status"]).stdout);
    let data = sandbox.run(&["status", "--json"]).json()["data"].clone();
    assert_eq!(data["profile"], "backend");
    let found: Vec<_> = data["resources"].as_array().unwrap().iter().collect();
    let shown = found
        .iter()
        .map(|one| json!([one["id"], one["included"], one["status"]]));
    let expected = [
        json!(["p:skill/review", true, "applied"]),
        json!(["p:skill/deploy", false, "not_included"]),
    ];
    assert_eq!(shown.collect::<Vec<_>>(), expected);
}

#[test]
fn explains_excluded_reference() {
    let sandbox = project();
    let agent = "---\ndescription: x\nskills: [deploy]\n---\nEres\n";
    sandbox.write("pack/agents/ops.md", agent);
    let run = sandbox.run(&["plan"]);
    assert_eq!(run.code, 1);
    insta::assert_snapshot!("excluded_reference", run.stderr);
}
