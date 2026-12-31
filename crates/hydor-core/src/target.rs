//! Targets: adapters that translate the neutral model for one tool.

use std::collections::BTreeMap;

use crate::diagnostic::{Checked, Code, Diagnostic, Diagnostics, Findings, Location};
use crate::id::{RelPath, ResourceId, TargetId};
use crate::ir::Ir;
use crate::json::{JsonPlace, JsonPointer};
use crate::manifest::TargetOptions;
use crate::reconcile::Destination;

use serde_json::Value;

/// Two resources would write to the same place.
pub const DESTINATION_COLLISION: Code = Code::new("target.destination_collision");

/// Every code of this module.
pub const CODES: &[Code] = &[DESTINATION_COLLISION];

/// Adapter of one tool. It is pure: it neither reads nor writes the disk.
pub trait Target {
    /// Identifier used in `hydor.toml`.
    fn id(&self) -> TargetId;

    /// Whether this target could generate that file. A state that registers any other is rejected.
    fn may_own(&self, path: &RelPath) -> bool;

    /// Whether this target could put something in that place of a JSON file.
    fn may_edit(&self, _file: &RelPath, _place: JsonPlace<'_>) -> bool {
        false
    }

    /// Translates the model into what must exist on disk.
    ///
    /// # Errors
    ///
    /// Returns every option, field or resource that the tool cannot represent.
    fn render(
        &self,
        ir: &Ir,
        options: &TargetOptions,
    ) -> Result<Checked<DesiredState>, Diagnostics>;
}

/// Everything that a target wants on disk, sorted by path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesiredState {
    mode: String,
    artifacts: Vec<Artifact>,
    grants: BTreeMap<ResourceId, Vec<Grant>>,
}

/// One piece of the desired state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    /// Resource that generates it.
    pub resource: ResourceId,
    /// Whether the team commits it.
    pub visibility: Visibility,
    /// Where it goes.
    pub path: RelPath,
    /// File of the pack that it comes from.
    pub source: Location,
    /// What goes there.
    pub content: Content,
}

/// What an artifact puts in its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// The whole file.
    File {
        /// Content.
        bytes: Vec<u8>,
        /// Whether it can be executed.
        executable: bool,
    },
    /// One key of an object of a JSON file that the user also edits.
    JsonKey {
        /// The key.
        pointer: JsonPointer,
        /// Its value.
        value: Value,
    },
    /// One entry of an array of a JSON file that the user also edits.
    JsonEntry {
        /// The array.
        array: JsonPointer,
        /// The entry.
        value: Value,
    },
}

impl Artifact {
    /// Where it goes.
    pub fn destination(&self) -> Destination {
        Destination {
            path: self.path.clone(),
            pointer: self.place().map(|place| place.pointer().clone()),
        }
    }

    /// Where it goes inside its file, unless it is the whole file.
    pub fn place(&self) -> Option<JsonPlace<'_>> {
        match &self.content {
            Content::File { .. } => None,
            Content::JsonKey { pointer, .. } => Some(JsonPlace::Key(pointer)),
            Content::JsonEntry { array, .. } => Some(JsonPlace::Array(array)),
        }
    }
}

/// Whether the team commits an artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    /// Generated on every machine and hidden from git.
    Private,
    /// Committed.
    Shared,
}

/// Something in a resource that runs a command or widens the permissions of the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    /// What it does.
    pub kind: GrantKind,
    /// The command or the permission, as it will be applied.
    pub detail: String,
    /// When and how it runs, if that is not obvious.
    pub context: Option<String>,
    /// Where the pack declares it.
    pub location: Location,
}

/// What a grant does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantKind {
    /// Runs a command.
    RunsCommand,
    /// Lets the agent do more without asking.
    WidensPermissions,
    /// Hydor does not know what the field does.
    UnknownField,
}

impl DesiredState {
    /// Builds the desired state. `mode` is how the target generated it.
    ///
    /// # Errors
    ///
    /// Fails if some file system cannot hold two of the paths at once.
    pub fn new(
        mode: impl Into<String>,
        mut artifacts: Vec<Artifact>,
        grants: BTreeMap<ResourceId, Vec<Grant>>,
    ) -> Result<Self, Diagnostics> {
        let place = |artifact: &Artifact| {
            let pointer = artifact.place().map(|place| place.pointer().clone());
            (artifact.path.clone(), pointer, artifact.resource.clone())
        };
        artifacts.sort_by_cached_key(place);
        let mut findings = Findings::default();
        let mut files: BTreeMap<String, &Artifact> = BTreeMap::new();
        let mut folders: BTreeMap<String, (RelPath, &Artifact)> = BTreeMap::new();
        for artifact in &artifacts {
            for folder in artifact.path.parents() {
                let key = folder.case_key();
                let (same, other) = folders.entry(key).or_insert((folder.clone(), artifact));
                if *same != folder {
                    findings.push(collision(other, artifact));
                }
            }
            if let Some(other) = files.insert(artifact.path.case_key(), artifact) {
                let share = other.place().is_some() && artifact.place().is_some();
                if !share || other.path != artifact.path {
                    findings.push(collision(other, artifact));
                }
            }
        }
        let mut keys: BTreeMap<(&RelPath, &JsonPointer), &Artifact> = BTreeMap::new();
        for artifact in &artifacts {
            if let Content::JsonKey { pointer, .. } = &artifact.content
                && let Some(other) = keys.insert((&artifact.path, pointer), artifact)
            {
                findings.push(collision(other, artifact));
            }
        }
        for (key, file) in &files {
            if let Some((_, other)) = folders.get(key) {
                findings.push(collision(file, other));
            }
        }
        findings.into_result(Some(()))?;
        Ok(Self {
            mode: mode.into(),
            artifacts,
            grants,
        })
    }

    /// How the target generated it.
    pub fn mode(&self) -> &str {
        &self.mode
    }

    /// Artifacts, sorted by path.
    pub fn artifacts(&self) -> &[Artifact] {
        &self.artifacts
    }

    /// Grants of each resource that has them.
    pub fn grants(&self) -> &BTreeMap<ResourceId, Vec<Grant>> {
        &self.grants
    }
}

fn collision(first: &Artifact, second: &Artifact) -> Diagnostic {
    let message = if first.resource == second.resource {
        format!(
            "`{}` genera `{}` y `{}`, que no pueden convivir",
            first.resource, first.path, second.path
        )
    } else {
        format!(
            "`{}` y `{}` no pueden convivir: generan `{}` y `{}`",
            first.resource, second.resource, first.path, second.path
        )
    };
    Diagnostic::error(
        DESTINATION_COLLISION,
        message,
        "cambia el nombre de uno de los dos en su pack",
    )
    .with_resource(second.resource.clone())
    .at(second.source.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::{Name, ResourceKind};

    fn artifact(resource: &str, path: &str) -> Artifact {
        Artifact {
            resource: ResourceId {
                pack: Name::parse("p").unwrap(),
                kind: ResourceKind::Skill,
                name: Name::parse(resource).unwrap(),
            },
            visibility: Visibility::Private,
            path: RelPath::parse(path).unwrap(),
            source: Location::start(path),
            content: Content::File {
                bytes: Vec::new(),
                executable: false,
            },
        }
    }

    fn state(paths: &[(&str, &str)]) -> Result<DesiredState, Diagnostics> {
        let artifacts = paths.iter().map(|(name, path)| artifact(name, path));
        DesiredState::new("loose", artifacts.collect(), BTreeMap::new())
    }

    #[test]
    fn sorts_artifacts_by_path() {
        let state = state(&[("b", "z"), ("a", "m/x"), ("a", "a")]).unwrap();
        let paths: Vec<&str> = state.artifacts().iter().map(|a| a.path.as_str()).collect();
        assert_eq!(paths, ["a", "m/x", "z"]);
    }

    #[test]
    fn entries_share_a_file_and_nothing_else() {
        let entry = |name: &str, path: &str| Artifact {
            content: Content::JsonEntry {
                array: JsonPointer::new(["a"]),
                value: name.into(),
            },
            ..artifact(name, path)
        };
        let state = |artifacts| DesiredState::new("loose", artifacts, BTreeMap::new());
        let shared = state(vec![entry("b", "s.json"), entry("a", "s.json")]).unwrap();
        let names = shared
            .artifacts()
            .iter()
            .map(|one| one.resource.name.as_str());
        assert_eq!(names.collect::<Vec<_>>(), ["a", "b"]);
        let key = |name: &str, key: &str| Artifact {
            content: Content::JsonKey {
                pointer: JsonPointer::new(["x", key]),
                value: name.into(),
            },
            ..artifact(name, "s.json")
        };
        assert!(state(vec![key("a", "a"), key("b", "b"), entry("c", "s.json")]).is_ok());
        assert!(state(vec![key("a", "a"), key("b", "a")]).is_err());
        assert!(state(vec![entry("a", "s.json"), artifact("b", "s.json")]).is_err());
        assert!(state(vec![entry("a", "s.json"), entry("b", "S.json")]).is_err());
    }

    #[test]
    fn rejects_destinations_that_differ_in_case() {
        let error = state(&[("a", "x/Guía.md"), ("b", "x/guÍa.md")]).unwrap_err();
        let [found] = error.as_slice() else {
            panic!("expected one error: {error}")
        };
        assert_eq!(found.code, DESTINATION_COLLISION);
        assert!(found.message.contains("p:skill/a") && found.message.contains("p:skill/b"));
        assert!(found.message.contains("x/Guía.md") && found.message.contains("x/guÍa.md"));
    }

    #[test]
    fn rejects_file_that_is_also_a_folder() {
        assert!(state(&[("a", "x/Docs"), ("a", "x/docs/a.md")]).is_err());
        assert!(state(&[("a", "x/docs"), ("a", "x/docs-b"), ("a", "x/docs.md")]).is_ok());
    }

    #[test]
    fn rejects_folders_that_differ_in_case() {
        assert!(state(&[("a", "x/Docs/a"), ("a", "x/docs/b")]).is_err());
        assert!(state(&[("a", "x/Docs/a"), ("a", "x/Docs/b")]).is_ok());
    }
}
