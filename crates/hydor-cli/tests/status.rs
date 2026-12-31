//! `hydor status` from the command line.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use support::{SKILL, Sandbox};

#[test]
fn status_reports_every_situation() {
    let sandbox = Sandbox::with_skill();
    let pack =
        "schema_version = 1\n[pack]\nname = \"p\"\nversion = \"1.2.0\"\nkind = \"harness\"\n";
    sandbox.write("pack/hydor-pack.toml", pack);
    sandbox.write("pack/skills/edited/SKILL.md", SKILL);
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    sandbox.write("project/.claude/skills/edited/SKILL.md", "mío\n");
    sandbox.write("pack/skills/new/SKILL.md", SKILL);
    sandbox.write("pack/skills/taken/SKILL.md", SKILL);
    sandbox.write("project/.claude/skills/taken/SKILL.md", "mío\n");

    let before = sandbox.tree();
    let run = sandbox.run(&["status"]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    insta::assert_snapshot!("status_text", run.stdout);
    let run = sandbox.run(&["status", "--json"]);
    assert_eq!(run.code, 0);
    let version = format!("\"{}\"", env!("CARGO_PKG_VERSION"));
    insta::assert_snapshot!("status_json", run.stdout.replace(&version, "\"[version]\""));
    assert_eq!(sandbox.tree(), before);
}
