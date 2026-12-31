//! Rules between crates and purity of the core and the targets.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const IO_MODULES: [&str; 8] = ["fs", "process", "net", "env", "io", "os", "path", "*"];
const IMPURE_TYPES: [&str; 5] = ["SystemTime", "Instant", "HashMap", "HashSet", "RandomState"];

fn is_target(crate_name: &str) -> bool {
    crate_name.starts_with("hydor-target-")
}

fn is_allowed(from: &str, to: &str) -> bool {
    match from {
        "hydor-cli" => true,
        "hydor-core" => false,
        _ => to == "hydor-core",
    }
}

fn dependency_tables(manifest: &toml::Table) -> Vec<&toml::Table> {
    let by_platform = manifest
        .get("target")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|platforms| platforms.values().filter_map(toml::Value::as_table));
    std::iter::once(manifest)
        .chain(by_platform)
        .flat_map(|table| {
            ["dependencies", "build-dependencies"]
                .into_iter()
                .filter_map(|key| table.get(key).and_then(toml::Value::as_table))
        })
        .collect()
}

fn package_name<'a>(key: &'a str, value: &'a toml::Value, shared: &'a toml::Table) -> &'a str {
    let renamed = |value: &'a toml::Value| value.get("package").and_then(toml::Value::as_str);
    let is_shared = value.get("workspace").is_some();
    let inherited = shared.get(key).filter(|_| is_shared).and_then(renamed);
    renamed(value).or(inherited).unwrap_or(key)
}

fn forbidden_edges(manifests: &BTreeMap<String, toml::Table>, shared: &toml::Table) -> Vec<String> {
    manifests
        .iter()
        .flat_map(|(from, manifest)| {
            dependency_tables(manifest)
                .into_iter()
                .flatten()
                .map(|(key, value)| package_name(key, value, shared))
                .filter(|to| to.starts_with("hydor-") && !is_allowed(from, to))
                .map(move |to| format!("{from} -> {to}"))
        })
        .collect()
}

fn is_word(text: &str, start: usize, length: usize) -> bool {
    let is_part = |character: char| character.is_alphanumeric() || character == '_';
    !text[..start].chars().next_back().is_some_and(is_part)
        && !text[start + length..].chars().next().is_some_and(is_part)
}

fn grouped_io_modules(text: &str) -> Vec<(usize, &'static str)> {
    let mut found = Vec::new();
    for (start, prefix) in text.match_indices("std::{") {
        let mut depth = 1;
        let mut expects_name = true;
        for (offset, character) in text[start + prefix.len()..].char_indices() {
            let position = start + prefix.len() + offset;
            if expects_name && depth == 1 && (character.is_alphabetic() || character == '*') {
                expects_name = false;
                found.extend(
                    IO_MODULES
                        .into_iter()
                        .filter(|module| {
                            text[position..].starts_with(module)
                                && is_word(text, position, module.len())
                        })
                        .map(|module| (position, module)),
                );
            }
            match character {
                '{' => depth += 1,
                '}' => depth -= 1,
                ',' if depth == 1 => expects_name = true,
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
    }
    found
}

fn impure_uses(crate_name: &str, sources: &BTreeMap<String, String>) -> Vec<String> {
    if crate_name != "hydor-core" && !is_target(crate_name) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (file, text) in sources {
        let paths = IO_MODULES.map(|module| format!("std::{module}"));
        let mut uses: Vec<(usize, String)> = paths
            .iter()
            .map(String::as_str)
            .chain(IMPURE_TYPES)
            .flat_map(|name| {
                text.match_indices(name)
                    .filter(|(position, _)| is_word(text, *position, name.len()))
                    .map(|(position, _)| (position, name.to_owned()))
            })
            .chain(
                grouped_io_modules(text)
                    .into_iter()
                    .map(|(position, module)| (position, format!("std::{module}"))),
            )
            .collect();
        uses.sort();
        found.extend(uses.into_iter().map(|(position, name)| {
            let line = text[..position].matches('\n').count() + 1;
            format!("{crate_name}/{file}:{line}: {name}")
        }));
    }
    found
}

fn rust_files(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .flat_map(|path| match path.is_dir() {
            true => rust_files(&path),
            false => vec![path],
        })
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect()
}

fn read_manifest(folder: &Path) -> toml::Table {
    toml::from_str(&fs::read_to_string(folder.join("Cargo.toml")).unwrap()).unwrap()
}

fn workspace_root() -> PathBuf {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    crates.parent().unwrap().to_owned()
}

fn workspace_crates() -> BTreeMap<String, PathBuf> {
    fs::read_dir(workspace_root().join("crates"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|folder| folder.join("Cargo.toml").is_file())
        .map(|folder| {
            let name = read_manifest(&folder)["package"]["name"]
                .as_str()
                .unwrap()
                .to_owned();
            (name, folder)
        })
        .collect()
}

fn manifests(entries: &[(&str, &str)]) -> BTreeMap<String, toml::Table> {
    entries
        .iter()
        .map(|(name, text)| ((*name).to_owned(), toml::from_str(text).unwrap()))
        .collect()
}

fn sources(text: &str) -> BTreeMap<String, String> {
    BTreeMap::from([("src/lib.rs".to_owned(), text.to_owned())])
}

#[test]
fn detects_target_depending_on_fs() {
    let found = forbidden_edges(
        &manifests(&[(
            "hydor-target-claude",
            "[target.'cfg(windows)'.dependencies]\nhydor-fs = \"0.1.0\"",
        )]),
        &toml::Table::new(),
    );
    assert_eq!(found, ["hydor-target-claude -> hydor-fs"]);
}

#[test]
fn detects_core_depending_on_another_crate() {
    let found = forbidden_edges(
        &manifests(&[(
            "hydor-core",
            "[build-dependencies]\nhydor-source.workspace = true",
        )]),
        &toml::Table::new(),
    );
    assert_eq!(found, ["hydor-core -> hydor-source"]);
}

#[test]
fn accepts_allowed_edges() {
    let found = forbidden_edges(
        &manifests(&[
            ("hydor-core", "[dependencies]\ntoml = \"1\""),
            ("hydor-fs", "[dependencies]\nhydor-core.workspace = true"),
            (
                "hydor-target-claude",
                "[dependencies]\nhydor-core.workspace = true\n[dev-dependencies]\nhydor-fs.workspace = true",
            ),
            ("hydor-cli", "[dependencies]\nhydor-fs.workspace = true"),
        ]),
        &toml::Table::new(),
    );
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn detects_std_fs_in_core() {
    let found = impure_uses("hydor-core", &sources("//! Core.\n\nuse std::fs;\n"));
    assert_eq!(found, ["hydor-core/src/lib.rs:3: std::fs"]);
}

#[test]
fn detects_nested_import_of_io_module() {
    let found = impure_uses(
        "hydor-core",
        &sources("use std::{\n    collections::BTreeMap,\n    env,\n};\n"),
    );
    assert_eq!(found, ["hydor-core/src/lib.rs:3: std::env"]);
}

#[test]
fn detects_hash_map_in_target() {
    let found = impure_uses(
        "hydor-target-claude",
        &sources("type Index = std::collections::HashMap<u8, u8>;\n"),
    );
    assert_eq!(found, ["hydor-target-claude/src/lib.rs:1: HashMap"]);
}

#[test]
fn ignores_io_in_other_crates() {
    assert_eq!(
        impure_uses("hydor-fs", &sources("use std::fs;\n")),
        Vec::<String>::new()
    );
}

#[test]
fn detects_renamed_dependency() {
    let entries = [
        (
            "hydor-core",
            "[dependencies]\ndisk = { package = \"hydor-fs\", path = \"../x\" }",
        ),
        (
            "hydor-target-claude",
            "[dependencies]\nshared-disk.workspace = true",
        ),
    ];
    let shared = toml::from_str("shared-disk = { package = \"hydor-fs\", path = \"x\" }").unwrap();
    let found = forbidden_edges(&manifests(&entries), &shared);
    assert_eq!(
        found,
        ["hydor-core -> hydor-fs", "hydor-target-claude -> hydor-fs"]
    );
}

#[test]
fn detects_io_that_does_not_name_the_fs_module() {
    let text =
        "use std::path::Path;\nuse std::*;\nuse std::{io, os};\nuse std::hash::RandomState;\n";
    let found = impure_uses("hydor-core", &sources(text));
    assert_eq!(
        found,
        [
            "hydor-core/src/lib.rs:1: std::path",
            "hydor-core/src/lib.rs:2: std::*",
            "hydor-core/src/lib.rs:3: std::io",
            "hydor-core/src/lib.rs:3: std::os",
            "hydor-core/src/lib.rs:4: RandomState",
        ]
    );
}

#[test]
fn workspace_respects_dependency_rules() {
    let manifests: BTreeMap<String, toml::Table> = workspace_crates()
        .into_iter()
        .map(|(name, folder)| (name, read_manifest(&folder)))
        .collect();
    assert!(manifests.contains_key("hydor-core"));
    let root = read_manifest(&workspace_root());
    let shared = root["workspace"]["dependencies"].as_table().unwrap();
    assert_eq!(forbidden_edges(&manifests, shared), Vec::<String>::new());
}

#[test]
fn pure_crates_have_no_io() {
    let found: Vec<String> = workspace_crates()
        .into_iter()
        .flat_map(|(name, folder)| {
            let sources = rust_files(&folder.join("src"))
                .into_iter()
                .map(|path| {
                    let relative = path.strip_prefix(&folder).unwrap().display().to_string();
                    (
                        relative.replace('\\', "/"),
                        fs::read_to_string(&path).unwrap(),
                    )
                })
                .collect();
            impure_uses(&name, &sources)
        })
        .collect();
    assert_eq!(found, Vec::<String>::new());
}
