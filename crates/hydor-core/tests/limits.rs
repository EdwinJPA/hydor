//! Files made to be slow are still read quickly.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

use std::collections::BTreeSet;
use std::time::Instant;

use hydor_core::document::SourceText;
use hydor_core::id::{Name, RelPath};
use hydor_core::manifest::parse_manifest;
use hydor_core::pack::{PackTree, parse_pack};
use hydor_core::select::assemble;

#[test]
fn positions_of_many_keys_are_found_quickly() {
    for separator in ["\n", ", "] {
        let keys: Vec<String> = (0..15_000).map(|key| format!("k{key} = 'ñ'")).collect();
        let keys = keys.join(separator);
        let table = match separator {
            "\n" => format!("[x]\n{keys}\n"),
            _ => format!("x = {{ {keys} }}\n"),
        };
        let source = SourceText {
            file: "hydor.toml".into(),
            text: format!("schema_version = 1\n{table}"),
        };
        let start = Instant::now();
        assert!(parse_manifest(&source, &BTreeSet::new()).is_err());
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    }
}

#[test]
fn a_huge_reference_is_not_compared_with_every_name() {
    let huge = format!(
        "---\ndescription: x\nskills: [{}]\n---\nx\n",
        "a".repeat(500_000)
    );
    let mut files = vec![
        (
            "hydor-pack.toml".to_owned(),
            "schema_version = 1\n[pack]\nname = \"p\"\n".to_owned(),
        ),
        ("agents/a.md".to_owned(), huge),
    ];
    for number in 0..200 {
        let skill = "---\ndescription: x\n---\n".to_owned();
        files.push((format!("skills/s{number}/SKILL.md"), skill));
    }
    let files = files
        .into_iter()
        .map(|(path, text)| (RelPath::parse(&path).unwrap(), text.into()));
    let tree = PackTree::new("p", files).unwrap();
    let pack = parse_pack(&Name::parse("p").unwrap(), &tree).unwrap().value;
    let start = Instant::now();
    assert!(assemble(vec![pack], None).is_err());
    assert!(start.elapsed().as_secs() < 2, "{:?}", start.elapsed());
}
