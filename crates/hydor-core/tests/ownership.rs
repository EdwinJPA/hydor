//! Nothing that belongs to the user is lost, whatever happens in whatever order.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

use std::collections::{BTreeMap, BTreeSet};

use hydor_core::diagnostic::Location;
use hydor_core::id::{ContentHash, Name, RelPath, ResourceId, ResourceKind, TargetId};
use hydor_core::reconcile::{
    BlockReason, Current, FileOp, Force, Mode, Observation, Observed, reconcile,
};
use hydor_core::state::{Origin, Record};
use hydor_core::target::{Artifact, DesiredState, Visibility};
use hydor_core::trust::Approvals;
use proptest::prelude::*;

const PATHS: [&str; 6] = ["out/a", "out/a/c", "out/b", "out/d/e", "out/d/f", "out/d"];
const OWNERS: [&str; 2] = ["one", "two"];

#[derive(Debug, Clone)]
enum Step {
    /// The user writes a file. Small numbers are also contents of packs. Writing the same bytes
    /// that Hydor left is not an edit.
    Edit {
        path: usize,
        text: u8,
    },
    Delete {
        path: usize,
    },
    /// The state disappears.
    Forget,
    /// The pack wants these files.
    Sync {
        files: Vec<(usize, usize, u8)>,
    },
    Clean,
}

fn step() -> impl Strategy<Value = Step> {
    let path = 0..PATHS.len();
    prop_oneof![
        4 => (path.clone(), 0_u8..6).prop_map(|(path, text)| Step::Edit { path, text }),
        2 => path.clone().prop_map(|path| Step::Delete { path }),
        1 => Just(Step::Forget),
        6 => prop::collection::vec((path, 0..OWNERS.len(), 0_u8..3), 0..4)
            .prop_map(|files| Step::Sync { files }),
        2 => Just(Step::Clean),
    ]
}

#[derive(Debug, Clone, PartialEq)]
struct File {
    text: u8,
    /// Whether the last one to write it was the user.
    is_user: bool,
}

#[derive(Default)]
struct Project {
    disk: BTreeMap<RelPath, File>,
    records: BTreeMap<RelPath, Record>,
    folders: BTreeSet<RelPath>,
}

fn path(index: usize) -> RelPath {
    RelPath::parse(PATHS[index]).unwrap()
}

impl Project {
    fn is_free(&self, path: &RelPath) -> bool {
        let is_below = |other: &RelPath| other.parents().any(|parent| parent == *path);
        !path.parents().any(|parent| self.disk.contains_key(&parent))
            && !self.disk.keys().any(is_below)
    }

    fn look(&self, path: &RelPath) -> Observation {
        if let Some(file) = self.disk.get(path) {
            return Observation::Present(ContentHash::of(&[file.text]));
        }
        if let Some(parent) = path.parents().find(|parent| self.disk.contains_key(parent)) {
            return Observation::Blocked(BlockReason::ParentIsFile(parent));
        }
        let is_below = |other: &&RelPath| other.parents().any(|parent| parent == *path);
        let files: BTreeSet<RelPath> = self.disk.keys().filter(is_below).cloned().collect();
        if files.is_empty() {
            return Observation::Absent;
        }
        let folders = BTreeSet::from([path.clone()]);
        Observation::Blocked(BlockReason::IsFolder { files, folders })
    }

    fn run(&mut self, files: &[(usize, usize, u8)], mode: Mode) {
        let mut wanted: BTreeMap<RelPath, Artifact> = BTreeMap::new();
        for (index, owner, text) in files {
            let path = path(*index);
            let is_inside = |a: &RelPath, b: &RelPath| a.parents().any(|parent| parent == *b);
            if wanted
                .keys()
                .any(|other| is_inside(other, &path) || is_inside(&path, other))
            {
                continue;
            }
            let artifact = Artifact {
                resource: ResourceId {
                    pack: Name::parse("p").unwrap(),
                    kind: ResourceKind::Skill,
                    name: Name::parse(OWNERS[*owner]).unwrap(),
                },
                visibility: Visibility::Private,
                source: Location::start("p"),
                path: path.clone(),
                bytes: vec![*text],
                executable: false,
            };
            wanted.insert(path, artifact);
        }
        let artifacts = wanted.into_values().collect();
        let desired = DesiredState::new("test", artifacts, BTreeMap::new()).unwrap();
        let paths = desired.artifacts().iter().map(|artifact| &artifact.path);
        let paths = paths.chain(self.records.keys());
        let observed = Observed {
            files: paths.map(|path| (path.clone(), self.look(path))).collect(),
        };
        let current = Current {
            records: &self.records,
            folders: &self.folders,
            temps: &[],
            observed: &observed,
            mode,
            force: &Force::default(),
            approvals: &Approvals::default(),
        };
        let plan = reconcile(TargetId::new("test"), &desired, current);
        if !plan.blockers.is_empty() {
            return;
        }
        let operations = plan.changes.iter().flat_map(|change| &change.operations);
        let (writes, deletions): (Vec<&FileOp>, Vec<&FileOp>) =
            operations.partition(|operation| matches!(operation, FileOp::Write { .. }));
        for operation in deletions.into_iter().chain(writes) {
            let path = operation.path();
            let found = self
                .disk
                .get(path)
                .map(|file| ContentHash::of(&[file.text]));
            assert_eq!(found, operation.before(), "{path}");
            self.disk.remove(path);
            if let FileOp::Write { bytes, .. } = operation {
                assert!(self.is_free(path), "{path}");
                let text = bytes[0];
                self.disk.insert(
                    path.clone(),
                    File {
                        text,
                        is_user: false,
                    },
                );
                self.folders.extend(path.parents());
            }
        }
        self.records = plan.records;
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn foreign_content_survives(steps in prop::collection::vec(step(), 1..14)) {
        let mut project = Project::default();
        for step in &steps {
            let before = project.disk.clone();
            let adopted: BTreeSet<RelPath> = project
                .records
                .iter()
                .filter(|(_, record)| record.origin == Origin::Adopted)
                .filter(|(path, record)| {
                    before.get(path).is_some_and(|file| ContentHash::of(&[file.text]) == record.hash)
                })
                .map(|(path, _)| path.clone())
                .collect();
            match step {
                Step::Edit { path: index, text } => {
                    let path = path(*index);
                    if project.disk.contains_key(&path) || project.is_free(&path) {
                        let record = project.records.get(&path);
                        let is_same = record.is_some_and(|record| {
                            record.origin == Origin::Created
                                && record.hash == ContentHash::of(&[*text])
                        });
                        let file = File { text: *text, is_user: !is_same };
                        project.disk.insert(path, file);
                    }
                    continue;
                }
                Step::Delete { path: index } => {
                    project.disk.remove(&path(*index));
                    continue;
                }
                Step::Forget => {
                    project.records.clear();
                    project.folders.clear();
                    continue;
                }
                Step::Sync { files } => project.run(files, Mode::Sync),
                Step::Clean => project.run(&[], Mode::Clean),
            }
            for (path, file) in before.iter().filter(|(_, file)| file.is_user) {
                let after = project.disk.get(path);
                if adopted.contains(path) {
                    prop_assert!(after.is_some(), "{path} was adopted and then deleted");
                } else if after != Some(file) {
                    let is_ours = |text| Some(text) == after.map(|after| after.text);
                    prop_assert!(is_ours(file.text), "{path} was lost");
                }
            }
        }
    }
}
