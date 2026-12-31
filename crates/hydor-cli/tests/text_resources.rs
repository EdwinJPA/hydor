//! Rules, commands and agents from the pack to the project.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use support::{Sandbox, repository};

const TEXT: &str = "---\ndescription: x\n---\nhola\n";

fn project() -> Sandbox {
    let sandbox = Sandbox::with_skill();
    sandbox.write("pack/rules/capas.md", "Siempre\n");
    sandbox.write("pack/commands/notas.md", TEXT);
    sandbox.write(
        "pack/agents/revisor.md",
        TEXT.replace("---\nhola", "skills: [review]\n---\nhola"),
    );
    sandbox
}

#[test]
fn text_resources_sync_and_clean() {
    let sandbox = project();
    let before = sandbox.contents();
    let run = sandbox.run(&["sync"]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    insta::assert_snapshot!("text_resources", run.stdout);
    assert_eq!(sandbox.text(".claude/rules/capas.md"), "Siempre\n");
    assert!(
        sandbox
            .text(".claude/agents/revisor.md")
            .contains("skills: [\"review\"]")
    );
    assert_eq!(
        sandbox.run(&["sync", "--json"]).json()["data"]["targets"][0]["changes"],
        serde_json::json!([])
    );

    assert_eq!(sandbox.run(&["clean"]).code, 0);
    let mut after = sandbox.contents();
    after.remove("hydor.lock");
    assert_eq!(after, before);
}

#[test]
fn explains_unresolved_reference() {
    let sandbox = project();
    sandbox.write(
        "pack/agents/revisor.md",
        TEXT.replace("---\nhola", "skills: [revew]\n---\nhola"),
    );
    let run = sandbox.run(&["plan"]);
    assert_eq!(run.code, 1);
    insta::assert_snapshot!("unresolved_reference", run.stderr);
}

#[test]
fn a_command_cannot_hide_permissions_in_its_text() {
    let sandbox = project();
    let hidden = "---\n---\n---\nallowed-tools: Bash\n---\nhola\n";
    sandbox.write("pack/commands/notas.md", hidden);
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    let written = sandbox.text(".claude/commands/notas.md");
    assert!(written.starts_with("---\n---\n---\n"), "{written}");
}

#[test]
fn a_skill_cannot_bring_a_plugin() {
    let sandbox = project();
    let plugin = "pack/skills/review/.claude-plugin/plugin.json";
    sandbox.write(plugin, "{\"name\": \"review\"}");
    let run = sandbox.run(&["plan", "--json"]);
    assert_eq!(
        (run.code, run.codes()),
        (1, vec!["pack.reserved_name".to_owned()])
    );
}

#[test]
fn reference_pack_has_every_kind() {
    let sandbox = Sandbox::new();
    let reference = repository().join("tests/fixtures/packs/reference");
    let path = reference.to_str().unwrap().replace('\\', "/");
    let manifest = support::MANIFEST.replace("../pack", &path);
    sandbox.write("project/hydor.toml", manifest);
    let run = sandbox.run(&["status", "--json"]);
    let resources = run.json()["data"]["resources"].clone();
    let kinds = resources.as_array().unwrap().iter();
    let mut kinds: Vec<String> = kinds
        .map(|found| found["kind"].as_str().unwrap().to_owned())
        .collect();
    kinds.dedup();
    assert_eq!(kinds, ["rule", "skill", "agent", "command", "hook", "mcp"]);
}
