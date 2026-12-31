//! Contract of the `--json` output.

mod support;

use serde_json::Value;
use support::Sandbox;

#[test]
fn wraps_plan_in_envelope() {
    let run = Sandbox::with_skill().run(&["--json", "plan"]);
    let json = run.json();
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["hydor_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        (&json["command"], &json["ok"]),
        (&"plan".into(), &true.into())
    );
    assert_eq!(json["diagnostics"], Value::Array(Vec::new()));
}

#[test]
fn wraps_manifest_error() {
    let sandbox = Sandbox::new();
    sandbox.write("project/hydor.toml", "schema_version = \n");
    let run = sandbox.run(&["plan", "--json"]);
    let json = run.json();
    assert_eq!(
        (run.code, &json["ok"], &json["data"]),
        (1, &false.into(), &Value::Null)
    );
    let found = &json["diagnostics"][0];
    assert_eq!(found["code"], "manifest.invalid_toml");
    assert_eq!(found["severity"], "error");
    assert_eq!(found["location"]["file"], "hydor.toml");
    assert!(found["help"].is_string());
}

#[test]
fn wraps_usage_error() {
    let sandbox = Sandbox::new();
    for args in [
        &["plan", "--json", "--nope"][..],
        &["--json"],
        &["nada", "--json"],
    ] {
        let run = sandbox.run(args);
        assert_eq!(
            (run.code, run.codes()),
            (1, vec!["cli.usage".to_owned()]),
            "{args:?}"
        );
        assert_eq!(run.stderr, "", "{args:?}");
    }
}

#[test]
fn hidden_characters_are_escaped() {
    let sandbox = Sandbox::new();
    let text = "---\ndescription: \"a\\u202Eb\\u009Bc\\U000E0041\"\n---\n";
    sandbox.write("pack/skills/review/SKILL.md", text);
    let run = sandbox.run(&["plan", "--json"]);
    assert!(
        run.stdout.contains(r"a\u202eb\u009bc\udb40\udc41"),
        "{}",
        run.stdout
    );
    let description = &run.json()["data"]["targets"][0]["changes"][0]["description"];
    assert_eq!(description, "a\u{202e}b\u{9b}c\u{e0041}");
}
