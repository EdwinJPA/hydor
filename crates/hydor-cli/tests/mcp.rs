//! Servers inside the `.mcp.json` of the team.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;

use serde_json::{Value, json};
use support::{Sandbox, run_with_env};

const SERVER: &str = "[stdio]\ncommand = \"srv\"\nenv = { API_TOKEN = \"${env:API_TOKEN}\" }\n";
const TEAM: &str = "{\n  // del equipo\n  \"mcpServers\": {\n    \"github\": {\"type\": \"http\", \"url\": \"https://g\"}\n  }\n}\n";

fn project() -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.write("pack/mcp/db.toml", SERVER);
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

fn servers(sandbox: &Sandbox) -> Value {
    let text = sandbox.text(".mcp.json").replace("// del equipo", "");
    serde_json::from_str::<Value>(&text).unwrap()["mcpServers"].clone()
}

#[test]
fn team_server_is_untouched() {
    let sandbox = project();
    sandbox.write("project/.mcp.json", TEAM);
    let run = sandbox.run(&["sync", "--yes"]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    insta::assert_snapshot!("server_sync", run.stdout);
    let text = sandbox.text(".mcp.json");
    let (before, after) = TEAM.split_once("\n  }\n").unwrap();
    let end = format!("\n  }}\n{after}");
    assert!(text.starts_with(before) && text.ends_with(&end), "{text}");
    let env = json!({"API_TOKEN": "${API_TOKEN}"});
    let expected = json!({"type": "stdio", "command": "srv", "env": env});
    assert_eq!(servers(&sandbox)["db"], expected);
    assert_eq!(codes(&sandbox, &["clean"]), DONE);
    assert_eq!(sandbox.text(".mcp.json"), TEAM);
}

#[test]
fn a_file_only_with_servers_of_hydor_goes_away() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let run = sandbox.run(&["clean", "--json"]);
    let removed = json!([{"op": "remove_json", "path": ".mcp.json", "pointer": "/mcpServers/db"}]);
    assert_eq!(run.json()["data"]["removed"], removed);
    assert!(!sandbox.path("project/.mcp.json").exists());
}

#[test]
fn reports_key_conflict() {
    let sandbox = project();
    let theirs = TEAM.replace("github", "db");
    sandbox.write("project/.mcp.json", &theirs);
    let run = sandbox.run(&["sync", "--yes"]);
    assert_eq!(run.code, 3);
    let place = ".mcp.json#/mcpServers/db";
    assert!(run.stderr.contains(place), "{}", run.stderr);
    let run = sandbox.run(&["sync", "--yes", "--json"]);
    assert_eq!(run.codes(), ["fs.conflict"]);
    let blocker = &run.json()["data"]["targets"][0]["blockers"][0];
    assert_eq!(blocker["pointer"], "/mcpServers/db");
    assert_eq!(sandbox.text(".mcp.json"), theirs);
    let managed = ["sync", "--yes", "--force"];
    assert_eq!(codes(&sandbox, &managed), one(3, "fs.conflict"));
    let forced = format!("--force={place}");
    assert_eq!(codes(&sandbox, &["sync", "--yes", &forced]), DONE);
    assert_eq!(servers(&sandbox)["db"]["command"], "srv");
}

#[test]
fn teammate_clone_adopts_committed_server() {
    let author = project();
    author.write("project/.mcp.json", TEAM);
    assert_eq!(codes(&author, &["sync", "--yes"]), DONE);
    let clone = project();
    let committed = author.text(".mcp.json");
    clone.write("project/.mcp.json", &committed);
    clone.write("project/hydor.lock", author.text("hydor.lock"));
    assert_eq!(codes(&clone, &["plan", "--check"]), DONE);
    assert_eq!(codes(&clone, &["sync"]), one(3, "trust.required"));
    assert_eq!(codes(&clone, &["sync", "--approve", "p:mcp/db"]), DONE);
    assert_eq!(clone.text(".mcp.json"), committed);
    assert_eq!(codes(&clone, &["clean"]), one(0, "fs.kept_adopted"));
    assert_eq!(clone.text(".mcp.json"), committed);
    assert_eq!(codes(&clone, &["clean", "--force"]), DONE);
    assert_eq!(clone.text(".mcp.json"), TEAM);
}

#[test]
fn edited_server_is_drift() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let edited = sandbox.text(".mcp.json").replace("\"srv\"", "\"otro\"");
    sandbox.write("project/.mcp.json", &edited);
    assert_eq!(codes(&sandbox, &["sync"]), one(3, "fs.drift"));
    assert_eq!(codes(&sandbox, &["clean"]), one(0, "fs.kept_edited"));
    assert_eq!(sandbox.text(".mcp.json"), edited);
}

#[test]
fn a_comment_in_a_server_is_not_lost() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let text = sandbox.text(".mcp.json");
    let commented = text.replace("\"command\"", "// \"timeout\": 30,\n      \"command\"");
    sandbox.write("project/.mcp.json", &commented);
    assert_eq!(codes(&sandbox, &["plan", "--check"]), DONE);
    sandbox.write("pack/mcp/db.toml", SERVER.replace("srv", "otro"));
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), one(3, "fs.drift"));
    assert_eq!(codes(&sandbox, &["clean"]), one(0, "fs.kept_edited"));
    assert_eq!(sandbox.text(".mcp.json"), commented);
    sandbox.write("pack/mcp/db.toml", SERVER);
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
}

#[test]
fn a_new_address_asks_again() {
    let sandbox = Sandbox::new();
    let server = |host: &str| format!("[http]\nurl = \"https://{host}/mcp\"\n");
    sandbox.write("pack/mcp/api.toml", server("a"));
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    sandbox.write("pack/mcp/api.toml", server("b"));
    assert_eq!(codes(&sandbox, &["sync"]), one(3, "trust.changed"));
}

#[test]
fn a_literal_secret_is_never_shown() {
    let sandbox = Sandbox::new();
    let server =
        "[stdio]\ncommand = \"srv\"\nenv = { API_TOKEN = \"abc123\", A = \"${x}\" }\n".to_owned();
    let plain = server.replace("${x}", "x");
    let broken = server.replace("abc123\"", "abc123");
    for text in [&server, &broken, &plain] {
        sandbox.write("pack/mcp/db.toml", text);
        for args in [
            &["plan"][..],
            &["plan", "--json"],
            &["plan", "-vv"],
            &["sync", "--yes"],
        ] {
            let run = sandbox.run(args);
            assert_eq!(run.code, 1, "{args:?}");
            let output = run.stdout + &run.stderr;
            assert!(output.contains("db.toml"), "{output}");
            assert!(!output.contains("abc123"), "{output}");
        }
    }
    insta::assert_snapshot!("literal_secret", sandbox.run(&["plan"]).stderr);
}

#[test]
fn sentinel_value_never_appears() {
    const VALUE: &str = "centinela-9f3b";
    let sandbox = project();
    let project = sandbox.path("project");
    let mut output = String::new();
    for args in [
        &["plan"][..],
        &["plan", "--diff", "--json"],
        &["sync", "--yes", "-vv"],
        &["status", "--json"],
        &["sync", "-vv", "--json"],
    ] {
        let env = [("API_TOKEN", VALUE)];
        let run = run_with_env(&project, args, &sandbox.data(), &env);
        assert_eq!(run.code, 0, "{}", run.stderr);
        output += &(run.stdout + &run.stderr);
    }
    assert!(output.contains("${API_TOKEN}") && !output.contains(VALUE));
    let mut folders = vec![project, sandbox.data()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let bytes = fs::read(&path).unwrap();
                let text = String::from_utf8_lossy(&bytes);
                assert!(!text.contains(VALUE), "{}", path.display());
            }
        }
    }
}
