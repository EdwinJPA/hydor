//! Catalog of diagnostic codes.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use hydor_core::{blocks, lock, manifest, pack, reconcile, select, state, target, trust, validate};
use support::repository;

fn declared_in(folder: &Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            declared_in(&path, found);
        } else {
            let text = fs::read_to_string(&path).unwrap();
            let text = text.split("#[cfg(test)]").next().unwrap();
            let codes = text.split("Code::new(\"").skip(1);
            found.extend(codes.map(|rest| rest.split('"').next().unwrap().to_owned()));
        }
    }
}

#[test]
fn code_catalog() {
    let catalog: Vec<String> = [
        blocks::CODES,
        lock::CODES,
        manifest::CODES,
        pack::CODES,
        reconcile::CODES,
        select::CODES,
        state::CODES,
        target::CODES,
        trust::CODES,
        validate::CODES,
        hydor_source::path::CODES,
        hydor_source::resolve::CODES,
        hydor_fs::observe::CODES,
        hydor_fs::store::CODES,
        hydor_target_claude::CODES,
        hydor_cli::CODES,
    ]
    .concat()
    .into_iter()
    .map(|code| code.to_string())
    .collect();
    let unique: BTreeSet<&String> = catalog.iter().collect();
    assert_eq!(unique.len(), catalog.len(), "a code is repeated");

    let mut declared = Vec::new();
    for entry in fs::read_dir(repository().join("crates")).unwrap() {
        declared_in(&entry.unwrap().path().join("src"), &mut declared);
    }
    declared.sort();
    assert_eq!(unique.into_iter().cloned().collect::<Vec<_>>(), declared);
    insta::assert_snapshot!("code_catalog", declared.join("\n"));
}
