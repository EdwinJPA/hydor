//! Paths of packs never leave their folder.

use std::path::{Component, Path};

use hydor_core::id::RelPath;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn rel_path_never_escapes(text in r"([a-zA-Z.:/\\ ]|\.\./|NUL|\PC){0,24}") {
        if let Ok(path) = RelPath::parse(&text) {
            let root = Path::new("root");
            let joined = root.join(path.as_str());
            prop_assert!(joined.starts_with(root));
            prop_assert!(joined.components().all(|part| matches!(part, Component::Normal(_))));
            prop_assert!(!path.as_str().contains(['\\', ':']));
        }
    }
}
