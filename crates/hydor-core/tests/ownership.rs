//! Nothing that belongs to the user is lost, whatever happens in whatever order.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

use std::collections::{BTreeMap, BTreeSet};

use hydor_core::diagnostic::Location;
use hydor_core::id::{ContentHash, Name, RelPath, ResourceId, ResourceKind, TargetId};
use hydor_core::json::{self, JsonEdit, JsonFile, JsonPointer};
use hydor_core::reconcile::{
    BlockReason, Current, FileOp, Force, Mode, Observation, Observed, reconcile,
};
use hydor_core::state::{JsonRecord, Origin, Record, TargetState};
use hydor_core::target::{Artifact, Content, DesiredState, Visibility};
use hydor_core::trust::Approvals;
use proptest::prelude::*;
use serde_json::Value;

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
                content: Content::File {
                    bytes: vec![*text],
                    executable: false,
                },
            };
            wanted.insert(path, artifact);
        }
        let artifacts = wanted.into_values().collect();
        let desired = DesiredState::new("test", artifacts, BTreeMap::new()).unwrap();
        let paths = desired.artifacts().iter().map(|artifact| &artifact.path);
        let paths = paths.chain(self.records.keys());
        let observed = Observed {
            files: paths.map(|path| (path.clone(), self.look(path))).collect(),
            ..Observed::default()
        };
        let current = Current {
            known: &TargetState {
                files: self.records.clone(),
                ..TargetState::default()
            },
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
        self.records = plan.state.files;
    }
}

/// A step in a project whose user and packs share one array of a JSON file.
#[derive(Debug, Clone)]
enum EntryStep {
    Add(u8),
    Remove(usize),
    Change(usize, u8),
    Forget,
    Sync(Vec<(usize, u8)>),
    Clean,
}

fn entry_step() -> impl Strategy<Value = EntryStep> {
    let wanted = prop::collection::vec((0..OWNERS.len(), 0_u8..4), 0..3);
    prop_oneof![
        3 => (0_u8..6).prop_map(EntryStep::Add),
        2 => (0_usize..4).prop_map(EntryStep::Remove),
        2 => ((0_usize..4), 0_u8..6).prop_map(|(index, text)| EntryStep::Change(index, text)),
        1 => Just(EntryStep::Forget),
        6 => wanted.prop_map(EntryStep::Sync),
        2 => Just(EntryStep::Clean),
    ]
}

#[derive(Default)]
struct Shared {
    entries: Vec<Value>,
    records: Vec<JsonRecord>,
}

impl Shared {
    /// How many entries equal to a value there are and how many of them are registered.
    fn count(&self, value: &Value) -> (usize, usize) {
        let entries = self.entries.iter().filter(|entry| *entry == value).count();
        let hash = json::hash(value);
        let records = self.records.iter().filter(|record| record.hash == hash);
        (entries, records.count().min(entries))
    }

    fn run(&mut self, wanted: &[(usize, u8)], mode: Mode) {
        let file = RelPath::parse("s.json").unwrap();
        let array = JsonPointer::new(["x"]);
        let wanted: BTreeMap<usize, u8> = wanted.iter().copied().collect();
        let artifacts = wanted.into_iter().map(|(owner, text)| Artifact {
            resource: ResourceId {
                pack: Name::parse("p").unwrap(),
                kind: ResourceKind::Hook,
                name: Name::parse(OWNERS[owner]).unwrap(),
            },
            visibility: Visibility::Private,
            source: Location::start("p"),
            path: file.clone(),
            content: Content::JsonEntry {
                array: array.clone(),
                value: text.into(),
            },
        });
        let desired = DesiredState::new("test", artifacts.collect(), BTreeMap::new()).unwrap();
        let content = JsonFile {
            arrays: BTreeMap::from([(array, self.entries.clone())]),
            ..JsonFile::default()
        };
        let observed = Observed {
            files: BTreeMap::from([(file.clone(), Observation::Present(ContentHash::of(b"")))]),
            json: BTreeMap::from([(file, Ok(content))]),
            ..Observed::default()
        };
        let current = Current {
            known: &TargetState {
                json_entries: self.records.clone(),
                ..TargetState::default()
            },
            folders: &BTreeSet::new(),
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
        let mut kept: Vec<Option<Value>> = self.entries.iter().cloned().map(Some).collect();
        let mut added = Vec::new();
        for operation in plan.changes.iter().flat_map(|change| &change.operations) {
            let FileOp::EditJson { edit, .. } = operation else {
                unreachable!("there are no whole files")
            };
            match edit {
                JsonEdit::Insert(value) => added.push(value.clone()),
                JsonEdit::Replace { index, old, value } => {
                    assert_eq!(kept[*index].as_ref().map(json::hash), Some(*old));
                    kept[*index] = Some(value.clone());
                }
                JsonEdit::Remove { index, old } => {
                    assert_eq!(kept[*index].as_ref().map(json::hash), Some(*old));
                    kept[*index] = None;
                }
                JsonEdit::Set { .. } | JsonEdit::Unset { .. } => unreachable!("there are no keys"),
            }
        }
        self.entries = kept.into_iter().flatten().chain(added).collect();
        self.records = plan.state.json_entries;
        for record in &self.records {
            let is_there = self
                .entries
                .iter()
                .any(|entry| json::hash(entry) == record.hash);
            assert!(is_there || mode == Mode::Clean, "{record:?}");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn foreign_entries_survive(steps in prop::collection::vec(entry_step(), 1..14)) {
        let mut project = Shared::default();
        for step in &steps {
            let values: Vec<Value> = (0_u8..6).map(Value::from).collect();
            let foreign: Vec<usize> = values
                .iter()
                .map(|value| {
                    let (entries, records) = project.count(value);
                    entries - records
                })
                .collect();
            match step {
                EntryStep::Add(text) => project.entries.push((*text).into()),
                EntryStep::Remove(index) if *index < project.entries.len() => {
                    project.entries.remove(*index);
                }
                EntryStep::Change(index, text) if *index < project.entries.len() => {
                    project.entries[*index] = (*text).into();
                }
                EntryStep::Forget => project.records.clear(),
                EntryStep::Remove(_) | EntryStep::Change(..) => {}
                EntryStep::Sync(_) | EntryStep::Clean => {
                    match step {
                        EntryStep::Sync(wanted) => project.run(wanted, Mode::Sync),
                        _ => project.run(&[], Mode::Clean),
                    }
                    for (value, before) in values.iter().zip(foreign) {
                        prop_assert!(project.count(value).0 >= before, "{value} was lost");
                    }
                }
            }
        }
    }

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
