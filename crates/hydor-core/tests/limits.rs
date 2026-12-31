//! Files made to be slow are still read quickly.

use std::collections::BTreeSet;
use std::time::Instant;

use hydor_core::document::SourceText;
use hydor_core::manifest::parse_manifest;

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
