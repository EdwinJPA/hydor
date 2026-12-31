//! Choosing which version wins.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use support::{SKILL, Sandbox};

const MAIN: &str = ".claude/skills/review/SKILL.md";

fn conflict() -> Sandbox {
    let sandbox = Sandbox::with_skill();
    sandbox.write(&format!("project/{MAIN}"), "mío\n");
    sandbox
}

#[test]
fn forces_named_conflict() {
    let sandbox = conflict();
    let run = sandbox.run(&["sync"]);
    assert_eq!(run.code, 3);
    let order = format!("hydor sync --force={MAIN}");
    assert!(run.stderr.contains(&order), "{}", run.stderr);

    assert_eq!(sandbox.run(&["sync", "--force"]).code, 3);
    assert_eq!(sandbox.text(MAIN), "mío\n");
    assert_eq!(sandbox.run(&["sync", &format!("--force={MAIN}")]).code, 0);
    assert!(sandbox.text(MAIN).contains("Pasos"));
    assert_eq!(sandbox.run(&["clean"]).code, 0);
    assert!(!sandbox.path("project").join(MAIN).exists());
}

#[test]
fn force_only_replaces_what_hydor_manages() {
    let sandbox = Sandbox::with_skill();
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    sandbox.write(&format!("project/{MAIN}"), "mío\n");
    sandbox.write("pack/skills/other/SKILL.md", SKILL);
    sandbox.write("project/.claude/skills/other/SKILL.md", "ajeno\n");
    assert_eq!(sandbox.run(&["sync", "--force"]).code, 3);
    assert_eq!(sandbox.text(MAIN), "mío\n");

    let both = ["sync", "--force", "--force=.claude/skills/other/SKILL.md"];
    assert_eq!(sandbox.run(&both).code, 0);
    assert!(sandbox.text(MAIN).contains("Pasos"));
    assert!(
        sandbox
            .text(".claude/skills/other/SKILL.md")
            .contains("Pasos")
    );
}

#[test]
fn rejects_unknown_destination() {
    let sandbox = conflict();
    for destination in [".claude/nada.md", "../x", "CLAUDE.md", "", "C:/x"] {
        let run = sandbox.run(&["sync", "--json", &format!("--force={destination}")]);
        assert_eq!(
            (run.code, run.codes()),
            (1, vec!["cli.unknown_destination".to_owned()]),
            "{destination}"
        );
    }
    assert_eq!(sandbox.text(MAIN), "mío\n");
    assert!(!sandbox.path("project/.hydor").exists());
}

#[cfg(windows)]
#[test]
fn accepts_windows_separators() {
    let sandbox = conflict();
    let destination = MAIN.replace('/', "\\");
    assert_eq!(
        sandbox
            .run(&["sync", &format!("--force={destination}")])
            .code,
        0
    );
}
