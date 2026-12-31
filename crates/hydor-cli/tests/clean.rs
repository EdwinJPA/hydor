//! `hydor clean` from the command line.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;

use support::{SKILL, Sandbox};

const MAIN: &str = ".claude/skills/review/SKILL.md";
const ASSET: &str = ".claude/skills/review/docs/a.md";

fn project() -> Sandbox {
    let sandbox = Sandbox::with_skill();
    sandbox.write("pack/skills/review/docs/a.md", "uno\n");
    sandbox.write("project/.claude/skills/mine/SKILL.md", "mío\n");
    sandbox.write("project/.claude/settings.json", "{}\n");
    fs::create_dir_all(sandbox.path("project/.claude/skills/empty")).unwrap();
    sandbox
}

#[test]
fn clean_restores_original_tree() {
    let sandbox = project();
    let before = sandbox.contents();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    let run = sandbox.run(&["clean"]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    insta::assert_snapshot!("clean_text", run.stdout);
    let mut after = sandbox.contents();
    assert!(after.remove("hydor.lock").is_some());
    assert_eq!(after, before);
}

#[test]
fn clean_without_state_is_a_no_op() {
    let sandbox = project();
    let before = sandbox.tree();
    let run = sandbox.run(&["clean"]);
    assert_eq!(
        (run.code, run.stdout.as_str()),
        (0, "No hay nada que limpiar\n")
    );
    assert_eq!(sandbox.tree(), before);
}

#[test]
fn clean_needs_neither_manifest_nor_packs() {
    let sandbox = project();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    fs::remove_file(sandbox.path("project/hydor.toml")).unwrap();
    fs::remove_dir_all(sandbox.path("pack")).unwrap();
    assert_eq!(sandbox.run(&["clean"]).code, 0);
    assert!(!sandbox.path("project").join(MAIN).exists());
}

#[test]
fn clean_keeps_edited_file_and_record() {
    let sandbox = project();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    sandbox.write(&format!("project/{ASSET}"), "editado\n");
    let run = sandbox.run(&["clean", "--json"]);
    assert_eq!(
        (run.code, run.codes()),
        (0, vec!["fs.kept_edited".to_owned()])
    );
    let kept = &run.json()["data"]["kept"];
    assert_eq!(
        kept[0],
        serde_json::json!({"path": MAIN, "pointer": null, "reason": "edited"})
    );
    assert_eq!(kept[1]["path"], ASSET);
    assert_eq!(run.json()["data"]["removed"], serde_json::json!([]));
    assert_eq!(sandbox.text(ASSET), "editado\n");
    assert!(sandbox.text(".hydor/state.json").contains(MAIN));

    let run = sandbox.run(&["clean", "--force"]);
    assert_eq!(run.code, 0);
    assert!(!sandbox.path("project/.claude/skills/review").exists());
    assert!(!sandbox.path("project/.hydor").exists());
}

#[test]
fn clean_keeps_adopted_file() {
    let sandbox = project();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    fs::remove_dir_all(sandbox.path("project/.hydor")).unwrap();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    let run = sandbox.run(&["clean", "--json"]);
    assert_eq!(
        (run.code, run.codes()),
        (0, vec!["fs.kept_adopted".to_owned()])
    );
    assert!(sandbox.text(MAIN).contains("Pasos"));
}

#[test]
fn clean_after_the_pack_changed_removes_the_old_files() {
    let sandbox = project();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    sandbox.write(
        "pack/skills/review/SKILL.md",
        SKILL.replace("Pasos", "Otros"),
    );
    assert_eq!(sandbox.run(&["clean"]).code, 0);
    assert!(!sandbox.path("project").join(MAIN).exists());
}

#[test]
fn clean_reports_operations() {
    let sandbox = project();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    let run = sandbox.run(&["clean", "--json"]);
    let expected = serde_json::json!({
        "removed": [
            {"op": "delete", "path": MAIN, "pointer": null},
            {"op": "delete", "path": ASSET, "pointer": null}
        ],
        "kept": [],
        "blocks": []
    });
    assert_eq!(run.json()["data"], expected);
}
