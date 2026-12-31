//! Targets: adapters that translate the neutral model for one tool.

use std::collections::BTreeMap;

use crate::diagnostic::{Checked, Code, Diagnostic, Diagnostics, Findings, Location};
use crate::id::{RelPath, ResourceId, TargetId};
use crate::ir::Ir;
use crate::manifest::TargetOptions;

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
    /// Whole content of the file.
    pub bytes: Vec<u8>,
    /// Whether it can be executed.
    pub executable: bool,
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
        artifacts.sort_by(|a, b| a.path.cmp(&b.path));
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
            bytes: Vec::new(),
            executable: false,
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
