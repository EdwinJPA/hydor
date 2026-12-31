//! Decides what to do by comparing what should exist with what exists.

use std::collections::BTreeMap;

use crate::diagnostic::{Code, Diagnostic};
use crate::id::{ContentHash, FieldHasher, RelPath, ResourceId, TargetId};
use crate::target::{DesiredState, Visibility};

/// A destination holds something that Hydor did not create.
pub const CONFLICT: Code = Code::new("fs.conflict");
/// A destination cannot be a regular file inside the project.
pub const BLOCKED_PATH: Code = Code::new("fs.blocked_path");

/// Every code of this module.
pub const CODES: &[Code] = &[CONFLICT, BLOCKED_PATH];

/// What the disk holds at the destinations that matter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Observed {
    /// State of each destination.
    pub files: BTreeMap<RelPath, Observation>,
}

/// What the disk holds at one destination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Observation {
    /// Nothing.
    Absent,
    /// A file with this content.
    Present(ContentHash),
    /// The file system finds it under a name that only differs in case.
    CaseAlias(RelPath),
    /// It cannot be written safely.
    Blocked(BlockReason),
}

/// Why a destination cannot be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockReason {
    /// It, or a folder above it, is a symbolic link.
    Symlink(RelPath),
    /// It is a folder.
    IsFolder,
    /// This path above it is a file.
    ParentIsFile(RelPath),
}

/// What to do in the project, for every target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Plan of each target, in the order of the manifest.
    pub targets: Vec<TargetPlan>,
}

/// What to do for one target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetPlan {
    /// Target.
    pub target: TargetId,
    /// How it generates its output.
    pub mode: String,
    /// Changes, sorted by resource.
    pub changes: Vec<Change>,
    /// Reasons why nothing can be applied.
    pub blockers: Vec<Blocker>,
}

/// Change of one resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Resource.
    pub resource: ResourceId,
    /// What happens to it.
    pub action: Action,
    /// What happens to its files.
    pub operations: Vec<FileOp>,
    /// Files that already hold the desired content.
    pub adopted: Vec<RelPath>,
}

/// What happens to a resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// It did not exist.
    Create,
    /// Some of its files already existed.
    Update,
    /// It existed with the desired content.
    Adopt,
}

/// Operation on one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileOp {
    /// Write the whole file.
    Write {
        /// Destination.
        path: RelPath,
        /// Content.
        bytes: Vec<u8>,
        /// Whether it can be executed.
        executable: bool,
        /// Whether the team commits it.
        visibility: Visibility,
    },
}

/// Destination that stops the whole plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocker {
    /// Resource that needs it.
    pub resource: ResourceId,
    /// Destination.
    pub path: RelPath,
    /// Why it stops the plan.
    pub reason: BlockerReason,
}

/// Why a destination stops the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockerReason {
    /// It holds something that Hydor did not create.
    Conflict,
    /// It cannot be written safely.
    Blocked(BlockReason),
}

/// Compares what a target wants with what the disk holds.
pub fn reconcile(target: TargetId, desired: &DesiredState, observed: &Observed) -> TargetPlan {
    let mut changes: BTreeMap<&ResourceId, Change> = BTreeMap::new();
    let mut blockers = Vec::new();
    for artifact in desired.artifacts() {
        let resource = &artifact.resource;
        let mut block = |reason| {
            blockers.push(Blocker {
                resource: resource.clone(),
                path: artifact.path.clone(),
                reason,
            });
        };
        let found = observed.files.get(&artifact.path);
        let is_new = match found.unwrap_or(&Observation::Absent) {
            Observation::Absent => true,
            Observation::Present(hash) if *hash == ContentHash::of(&artifact.bytes) => false,
            Observation::Present(_) | Observation::CaseAlias(_) => {
                block(BlockerReason::Conflict);
                continue;
            }
            Observation::Blocked(reason) => {
                block(BlockerReason::Blocked(reason.clone()));
                continue;
            }
        };
        let change = changes.entry(resource).or_insert_with(|| Change {
            resource: resource.clone(),
            action: Action::Adopt,
            operations: Vec::new(),
            adopted: Vec::new(),
        });
        if is_new {
            change.operations.push(FileOp::Write {
                path: artifact.path.clone(),
                bytes: artifact.bytes.clone(),
                executable: artifact.executable,
                visibility: artifact.visibility,
            });
        } else {
            change.adopted.push(artifact.path.clone());
        }
        change.action = match (change.operations.is_empty(), change.adopted.is_empty()) {
            (true, _) => Action::Adopt,
            (false, true) => Action::Create,
            (false, false) => Action::Update,
        };
    }
    TargetPlan {
        target,
        mode: desired.mode().to_owned(),
        changes: changes.into_values().collect(),
        blockers,
    }
}

impl Plan {
    /// Hash that identifies exactly what this plan would do.
    pub fn hash(&self) -> ContentHash {
        let mut hasher = FieldHasher::new("hydor-plan-v1");
        for plan in &self.targets {
            hasher.field(plan.target.as_str().as_bytes());
            hasher.field(plan.mode.as_bytes());
            for change in &plan.changes {
                hasher.field(format!("change {}", change.resource).as_bytes());
                for FileOp::Write {
                    path,
                    bytes,
                    executable,
                    visibility: _,
                } in &change.operations
                {
                    hasher.field(format!("write {path}").as_bytes());
                    hasher.field(bytes);
                    hasher.field(&[u8::from(*executable)]);
                }
                for path in &change.adopted {
                    hasher.field(format!("adopt {path}").as_bytes());
                }
            }
            for blocker in &plan.blockers {
                hasher.field(format!("block {} {:?}", blocker.path, blocker.reason).as_bytes());
            }
        }
        hasher.finish()
    }

    /// Whether applying it would change something. In a project without state, what each machine
    /// generates for itself does not count.
    pub fn has_changes(&self, has_state: bool) -> bool {
        self.targets
            .iter()
            .flat_map(|plan| &plan.changes)
            .flat_map(|change| &change.operations)
            .any(|FileOp::Write { visibility, .. }| has_state || *visibility == Visibility::Shared)
    }
}

impl Blocker {
    /// Explains the blocker to the user.
    pub fn diagnostic(&self) -> Diagnostic {
        let path = &self.path;
        let found = match &self.reason {
            BlockerReason::Conflict => Diagnostic::error(
                CONFLICT,
                format!("`{path}` ya existe y no lo creó Hydor"),
                "muévelo o bórralo, o quita el recurso del pack",
            ),
            BlockerReason::Blocked(BlockReason::Symlink(link)) => Diagnostic::error(
                BLOCKED_PATH,
                format!("`{path}` pasa por el enlace simbólico `{link}`"),
                "sustituye el enlace por una carpeta o un archivo real",
            ),
            BlockerReason::Blocked(BlockReason::IsFolder) => Diagnostic::error(
                BLOCKED_PATH,
                format!("`{path}` es una carpeta y Hydor necesita un archivo"),
                "mueve o borra esa carpeta",
            ),
            BlockerReason::Blocked(BlockReason::ParentIsFile(parent)) => Diagnostic::error(
                BLOCKED_PATH,
                format!("`{path}` no se puede crear: `{parent}` es un archivo"),
                "mueve o borra ese archivo",
            ),
        };
        found.with_resource(self.resource.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::{Name, ResourceKind};
    use crate::target::Artifact;

    fn path(text: &str) -> RelPath {
        RelPath::parse(text).unwrap()
    }

    fn resource(name: &str) -> ResourceId {
        ResourceId {
            pack: Name::parse("p").unwrap(),
            kind: ResourceKind::Skill,
            name: Name::parse(name).unwrap(),
        }
    }

    fn desired(files: &[(&str, &str, &str)]) -> DesiredState {
        let artifacts = files.iter().map(|(name, file, text)| Artifact {
            resource: resource(name),
            visibility: Visibility::Private,
            path: path(file),
            bytes: text.as_bytes().to_vec(),
            executable: false,
        });
        DesiredState::new("loose", artifacts.collect(), BTreeMap::new()).unwrap()
    }

    fn observed(files: &[(&str, Observation)]) -> Observed {
        Observed {
            files: files
                .iter()
                .map(|(file, found)| (path(file), found.clone()))
                .collect(),
        }
    }

    fn present(text: &str) -> Observation {
        Observation::Present(ContentHash::of(text.as_bytes()))
    }

    fn run(desired: &DesiredState, observed: &Observed) -> TargetPlan {
        reconcile(TargetId::new("claude"), desired, observed)
    }

    fn written(change: &Change) -> Vec<&str> {
        let FileOp::Write { path, .. } = &change.operations[0];
        assert_eq!(change.operations.len(), 1);
        vec![path.as_str()]
    }

    #[test]
    fn row_01_creates() {
        let plan = run(
            &desired(&[("a", "x", "uno")]),
            &observed(&[("x", Observation::Absent)]),
        );
        let [change] = plan.changes.as_slice() else {
            panic!("expected one change: {plan:?}")
        };
        assert_eq!(
            (change.action, written(change)),
            (Action::Create, vec!["x"])
        );
        assert!(plan.blockers.is_empty());
    }

    #[test]
    fn row_02_adopts() {
        let plan = run(
            &desired(&[("a", "x", "uno")]),
            &observed(&[("x", present("uno"))]),
        );
        let change = &plan.changes[0];
        assert_eq!(change.action, Action::Adopt);
        assert!(change.operations.is_empty());
        assert_eq!(change.adopted, [path("x")]);
    }

    #[test]
    fn row_03_reports_conflict() {
        for found in [present("otro"), Observation::CaseAlias(path("X"))] {
            let plan = run(&desired(&[("a", "x", "uno")]), &observed(&[("x", found)]));
            assert!(plan.changes.is_empty());
            assert_eq!(plan.blockers[0].reason, BlockerReason::Conflict);
            assert_eq!(plan.blockers[0].diagnostic().code, CONFLICT);
        }
    }

    #[test]
    fn row_12_blocks() {
        for reason in [
            BlockReason::Symlink(path("x")),
            BlockReason::IsFolder,
            BlockReason::ParentIsFile(path("x")),
        ] {
            let plan = run(
                &desired(&[("a", "x/y", "uno")]),
                &observed(&[("x/y", Observation::Blocked(reason.clone()))]),
            );
            assert_eq!(plan.blockers[0].reason, BlockerReason::Blocked(reason));
            let found = plan.blockers[0].diagnostic();
            assert_eq!(found.code, BLOCKED_PATH);
            assert_eq!(found.resource.as_deref(), Some(&resource("a")));
        }
    }

    #[test]
    fn joins_files_of_a_resource_in_one_change() {
        let wanted = desired(&[("b", "b/1", "uno"), ("a", "z", "tres"), ("b", "b/2", "dos")]);
        let found = observed(&[
            ("b/1", present("uno")),
            ("b/2", Observation::Absent),
            ("z", Observation::Absent),
        ]);
        let plan = run(&wanted, &found);
        let summary: Vec<_> = plan
            .changes
            .iter()
            .map(|change| {
                (
                    change.resource.name.as_str(),
                    change.action,
                    written(change),
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                ("a", Action::Create, vec!["z"]),
                ("b", Action::Update, vec!["b/2"])
            ]
        );
    }

    #[test]
    fn hash_identifies_the_plan() {
        let plan = |text: &str, found| Plan {
            targets: vec![run(
                &desired(&[("a", "x", text)]),
                &observed(&[("x", found)]),
            )],
        };
        let create = plan("uno", Observation::Absent);
        let mut executable = create.clone();
        for FileOp::Write { executable, .. } in &mut executable.targets[0].changes[0].operations {
            *executable = true;
        }
        assert_ne!(create.hash(), executable.hash());
        assert_eq!(create.hash(), plan("uno", Observation::Absent).hash());
        for other in [
            plan("dos", Observation::Absent),
            plan("uno", present("uno")),
            plan("uno", present("dos")),
        ] {
            assert_ne!(create.hash(), other.hash());
        }
    }

    #[test]
    fn private_files_only_count_with_state() {
        let plan = |found| Plan {
            targets: vec![run(
                &desired(&[("a", "x", "uno")]),
                &observed(&[("x", found)]),
            )],
        };
        let create = plan(Observation::Absent);
        assert!(create.has_changes(true));
        assert!(!create.has_changes(false));
        assert!(!plan(present("uno")).has_changes(true));
    }
}
