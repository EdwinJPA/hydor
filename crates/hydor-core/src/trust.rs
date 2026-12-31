//! Approvals of the resources that run something or widen the permissions of the agent.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::diagnostic::{Code, Diagnostic};
use crate::document::SourceText;
use crate::id::{ContentHash, FieldHasher, ResourceId};
use crate::target::{Content, DesiredState, Grant};

/// A resource needs an approval that it never had.
pub const REQUIRED: Code = Code::new("trust.required");
/// A resource changed after being approved.
pub const CHANGED: Code = Code::new("trust.changed");
/// The approvals of the user cannot be read.
pub const STORE_INVALID: Code = Code::new("trust.store_invalid");

/// Every code of this module.
pub const CODES: &[Code] = &[REQUIRED, CHANGED, STORE_INVALID];

/// What a person approved for one project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Approvals(BTreeMap<ResourceId, ContentHash>);

/// File where they are stored.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Store {
    schema_version: u32,
    /// Path of the project, for people.
    project: String,
    approvals: BTreeMap<ResourceId, ContentHash>,
}

/// Kind of an artifact in a hash: a whole file.
const WHOLE_FILE: u8 = 0;
/// Kind of an artifact in a hash: a key of a JSON file.
const JSON_KEY: u8 = 1;
/// Kind of an artifact in a hash: an entry of an array of a JSON file.
const JSON_ENTRY: u8 = 2;

/// Resource that needs an approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustRequest {
    /// Resource.
    pub resource: ResourceId,
    /// Why it needs one.
    pub reason: TrustReason,
    /// What it runs or widens. It is never empty.
    pub grants: Vec<Grant>,
    /// Hash of everything that it generates.
    pub hash: ContentHash,
}

/// Why a resource needs an approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustReason {
    /// It never had one.
    New,
    /// It is not what was approved.
    Changed,
}

impl Approvals {
    /// Approval of everything that needs one in a state.
    pub fn of(desired: &DesiredState) -> Self {
        let mut hashers: BTreeMap<&ResourceId, FieldHasher> = desired
            .grants()
            .iter()
            .filter(|(_, grants)| !grants.is_empty())
            .map(|(id, _)| (id, FieldHasher::new("hydor-trust-v1")))
            .collect();
        for artifact in desired.artifacts() {
            if let Some(hasher) = hashers.get_mut(&artifact.resource) {
                let pointer = artifact.place().map(|place| place.pointer().to_string());
                let (kind, executable, bytes) = match &artifact.content {
                    Content::File { bytes, executable } => (WHOLE_FILE, *executable, bytes),
                    Content::JsonKey { value, .. } => {
                        (JSON_KEY, false, &value.to_string().into_bytes())
                    }
                    Content::JsonEntry { value, .. } => {
                        (JSON_ENTRY, false, &value.to_string().into_bytes())
                    }
                };
                hasher.byte(kind);
                hasher.field(artifact.path.as_str().as_bytes());
                hasher.field(pointer.unwrap_or_default().as_bytes());
                hasher.byte(u8::from(executable));
                hasher.field(bytes);
            }
        }
        let hashes = hashers.into_iter();
        let hashes = hashes.map(|(id, hasher)| (id.clone(), hasher.finish()));
        Self(hashes.collect())
    }

    /// Adds the ones of another target.
    pub fn extend(&mut self, other: &Self) {
        let other = other.0.iter();
        self.0.extend(other.map(|(id, hash)| (id.clone(), *hash)));
    }

    /// Whether nothing is approved.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many resources are approved.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Reads the file where they are stored.
    ///
    /// # Errors
    ///
    /// Fails if it is not valid or a later version of Hydor wrote it.
    pub fn parse(source: &SourceText) -> Result<Self, Diagnostic> {
        let invalid = |why: &dyn fmt::Display| {
            Diagnostic::error(
                STORE_INVALID,
                format!("`{}` no se entiende: {why}", source.file),
                "revísalo, o bórralo y vuelve a aprobar lo que pida `hydor sync`",
            )
        };
        let store: Store = serde_json::from_str(&source.text).map_err(|error| {
            let at = format!(
                "error en la línea {}, columna {}",
                error.line(),
                error.column()
            );
            invalid(&at)
        })?;
        if store.schema_version != 1 {
            return Err(invalid(&"lo escribió otra versión de Hydor"));
        }
        Ok(Self(store.approvals))
    }

    /// Text of the file, for the project at a path.
    ///
    /// # Errors
    ///
    /// Never fails in practice: every key is text.
    pub fn to_json(&self, project: &str) -> serde_json::Result<String> {
        let store = Store {
            schema_version: 1,
            project: project.to_owned(),
            approvals: self.0.clone(),
        };
        serde_json::to_string_pretty(&store).map(|text| text + "\n")
    }
}

impl TrustRequest {
    /// Explains that the approval is missing.
    pub fn diagnostic(&self) -> Diagnostic {
        let id = &self.resource;
        let (code, message) = match self.reason {
            TrustReason::New => (REQUIRED, format!("`{id}` necesita tu aprobación")),
            TrustReason::Changed => (CHANGED, format!("`{id}` cambió desde que lo aprobaste")),
        };
        let help = format!("revisa lo que pide y repite la orden con `--approve {id}`");
        let found = Diagnostic::error(code, message, help).with_resource(id.clone());
        match self.grants.first() {
            Some(grant) => found.at(grant.location.clone()),
            None => found,
        }
    }
}

/// Resources that need an approval that is missing or no longer valid.
pub fn pending(desired: &DesiredState, approvals: &Approvals) -> Vec<TrustRequest> {
    let needed = Approvals::of(desired).0.into_iter();
    let requests = needed.filter_map(|(resource, hash)| {
        let reason = match approvals.0.get(&resource) {
            Some(approved) if *approved == hash => return None,
            Some(_) => TrustReason::Changed,
            None => TrustReason::New,
        };
        let grants = desired.grants().get(&resource)?.clone();
        Some(TrustRequest {
            resource,
            reason,
            grants,
            hash,
        })
    });
    requests.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Location;
    use crate::id::RelPath;
    use crate::json::JsonPointer;
    use crate::target::{Artifact, GrantKind, Visibility};
    use proptest::prelude::*;

    fn id(name: &str) -> ResourceId {
        ResourceId::parse(&format!("p:skill/{name}")).unwrap()
    }

    /// File as `(resource, path, content, executable)`.
    type File = (&'static str, String, Vec<u8>, bool);

    /// State where every resource but `free` runs something.
    fn state(files: &[File]) -> DesiredState {
        let artifacts = files
            .iter()
            .map(|(name, path, bytes, executable)| Artifact {
                resource: id(name),
                visibility: Visibility::Private,
                path: RelPath::parse(path).unwrap(),
                source: Location::start("a"),
                content: Content::File {
                    bytes: bytes.clone(),
                    executable: *executable,
                },
            });
        let names = files.iter().map(|(name, ..)| *name);
        let grants = names.filter(|name| *name != "free").map(|name| {
            let grant = Grant {
                kind: GrantKind::RunsCommand,
                detail: "ls".to_owned(),
                context: None,
                location: Location::start("a"),
            };
            (id(name), vec![grant])
        });
        DesiredState::new("loose", artifacts.collect(), grants.collect()).unwrap()
    }

    fn file(name: &'static str, path: &str, text: &str) -> File {
        (name, path.to_owned(), text.as_bytes().to_vec(), false)
    }

    fn found(desired: &DesiredState, approvals: &Approvals) -> Vec<(String, TrustReason)> {
        let requests = pending(desired, approvals).into_iter();
        let requests = requests.map(|request| (request.resource.to_string(), request.reason));
        requests.collect()
    }

    #[test]
    fn asks_only_for_resources_with_grants() {
        let state = state(&[file("a", "x", "uno"), file("free", "y", "dos")]);
        let expected = [("p:skill/a".to_owned(), TrustReason::New)];
        assert_eq!(found(&state, &Approvals::default()), expected);
        assert_eq!(found(&state, &Approvals::of(&state)), []);
        assert_eq!(Approvals::of(&state).len(), 1);
    }

    #[test]
    fn only_what_changed_asks_again() {
        let approved = Approvals::of(&state(&[file("a", "x", "uno"), file("b", "y", "dos")]));
        let changed = state(&[file("a", "x", "uno"), file("b", "y", "tres")]);
        let expected = [("p:skill/b".to_owned(), TrustReason::Changed)];
        assert_eq!(found(&changed, &approved), expected);
        let free = state(&[
            file("a", "x", "uno"),
            file("b", "y", "dos"),
            file("free", "z", ""),
        ]);
        assert_eq!(found(&free, &approved), []);
    }

    #[test]
    fn hash_never_changes_by_accident() {
        let state = state(&[file("a", "x/y", "uno"), file("a", "z", "dos")]);
        let hash = Approvals::of(&state).0[&id("a")].to_string();
        assert_eq!(
            hash,
            "sha256:8d30d92a3df28ad2f2c1948cd33f72fd3100c7a2231784a93b3407e647850900"
        );
    }

    #[test]
    fn a_file_a_key_and_an_entry_never_have_the_same_hash() {
        let whole = state(&[file("a", "x", "1")]);
        let approved = |content| {
            let mut artifact = whole.artifacts()[0].clone();
            artifact.content = content;
            let state = DesiredState::new("loose", vec![artifact], whole.grants().clone());
            Approvals::of(&state.unwrap())
        };
        let pointer = JsonPointer::default;
        let key = approved(Content::JsonKey {
            pointer: pointer(),
            value: 1.into(),
        });
        let entry = approved(Content::JsonEntry {
            array: pointer(),
            value: 1.into(),
        });
        assert_ne!(key, entry);
        assert_ne!(key, Approvals::of(&whole));
        assert_ne!(entry, Approvals::of(&whole));
    }

    #[test]
    fn an_approval_belongs_to_one_resource() {
        let approved = Approvals::of(&state(&[file("a", "x", "uno")]));
        let expected = [("p:skill/b".to_owned(), TrustReason::New)];
        assert_eq!(found(&state(&[file("b", "x", "uno")]), &approved), expected);
    }

    #[test]
    fn moving_content_between_files_asks_again() {
        let approved = Approvals::of(&state(&[file("a", "x", "uno"), file("a", "y", "dos")]));
        let swapped = state(&[file("a", "x", "dos"), file("a", "y", "uno")]);
        assert_eq!(found(&swapped, &approved).len(), 1);
        let joined = state(&[file("a", "x", "unoydos")]);
        assert_eq!(found(&joined, &approved).len(), 1);
    }

    #[test]
    fn moving_an_entry_to_another_array_asks_again() {
        let entry = |array: &str, value: &str| {
            let mut artifact = state(&[file("a", "x", "")]).artifacts()[0].clone();
            artifact.content = Content::JsonEntry {
                array: JsonPointer::new([array]),
                value: value.into(),
            };
            let grants = state(&[file("a", "x", "")]).grants().clone();
            DesiredState::new("loose", vec![artifact], grants).unwrap()
        };
        let approved = Approvals::of(&entry("Stop", "ls"));
        assert_eq!(found(&entry("Stop", "ls"), &approved), []);
        for changed in [entry("Start", "ls"), entry("Stop", "rm")] {
            assert_eq!(found(&changed, &approved)[0].1, TrustReason::Changed);
        }
    }

    #[test]
    fn rejects_invalid_store() {
        for text in [
            "",
            "{}",
            r#"{"schema_version": 2, "project": "x", "approvals": {}}"#,
            r#"{"schema_version": 1, "project": "x", "approvals": {"a": "sha256:00"}}"#,
            r#"{"schema_version": 1, "project": "x", "approvals": {}, "extra": 1}"#,
        ] {
            let source = SourceText {
                file: "a.json".to_owned(),
                text: text.to_owned(),
            };
            let error = Approvals::parse(&source).unwrap_err();
            assert_eq!(error.code, STORE_INVALID, "{text}");
            assert!(error.message.contains("a.json"), "{}", error.message);
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1_000))]

        #[test]
        fn any_byte_invalidates_approval(
            bytes in proptest::collection::vec(any::<u8>(), 1..200),
            position in any::<proptest::sample::Index>(),
            flip in 1_u8..=255,
            change in 0..4,
        ) {
            let original = vec![("a", "x/a".to_owned(), bytes.clone(), false), file("a", "x/b", "z")];
            let mut changed = original.clone();
            match change {
                0 => changed[0].2[position.index(bytes.len())] ^= flip,
                1 => changed[0].1 = "x/a2".to_owned(),
                2 => changed[0].3 = true,
                _ => changed.truncate(1),
            }
            let approved = Approvals::of(&state(&original));
            prop_assert_eq!(found(&state(&original), &approved), []);
            prop_assert_eq!(found(&state(&changed), &approved)[0].1, TrustReason::Changed);
        }
    }
}
