//! `hydor status` from the command line.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use support::{SKILL, Sandbox};

#[test]
fn status_reports_every_situation() {
    let sandbox = Sandbox::with_skill();
    let pack = "schema_version = 1\n[pack]\nname = \"p\"\nversion = \"1.2.0\"\nkind = \"harness\"\ndescription = \"Automatización\"\n";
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

#[test]
fn a_broken_file_stops_every_resource_that_needs_it() {
    let sandbox = Sandbox::new();
    let hook = "event = \"stop\"\nrun.command = \"ls\"\n";
    let server = "[stdio]\ncommand = \"srv\"\n";
    for name in ["a", "b"] {
        sandbox.write(&format!("pack/hooks/{name}.toml"), hook);
        sandbox.write(&format!("pack/mcp/{name}.toml"), server);
    }
    let settings = "project/.claude/settings.local.json";
    let situations = || {
        let run = sandbox.run(&["status", "--json"]);
        let resources = run.json()["data"]["resources"].clone();
        let resources = resources.as_array().unwrap().iter();
        let found = resources.map(|one| one["status"].as_str().unwrap().to_owned());
        found.collect::<Vec<_>>()
    };
    sandbox.write(settings, "{ roto");
    sandbox.write("project/.mcp.json", "{ roto");
    assert_eq!(situations(), ["conflict"; 4]);
    assert_eq!(sandbox.run(&["plan", "--json"]).codes().len(), 2);
    std::fs::remove_file(sandbox.path(settings)).unwrap();
    std::fs::remove_file(sandbox.path("project/.mcp.json")).unwrap();
    assert_eq!(sandbox.run(&["sync", "--yes"]).code, 0);
    let edited = sandbox
        .text(".claude/settings.local.json")
        .replacen("ls", "ls -a", 1);
    sandbox.write(settings, edited);
    let found = situations();
    assert_eq!(
        found.iter().filter(|one| *one == "drift").count(),
        1,
        "{found:?}"
    );
}
