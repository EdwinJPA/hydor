//! Decides what to do by comparing what should exist, what Hydor registered and what exists.
//!
//! The rows are the ones of `docs/specs/lock-and-state.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde_json::Value;

use crate::blocks::{BlockFile, BlockPlan};
use crate::diagnostic::{Code, Diagnostic, Location};
use crate::entries::{self, Decision, Wanted, decide};
use crate::id::{ContentHash, FieldHasher, InvalidText, RelPath, ResourceId, TargetId};
use crate::json::{self, InvalidJson, JsonEdit, JsonFile, JsonPlace, JsonPointer};
use crate::state::{JsonRecord, Origin, Record, TargetState};
use crate::target::{Artifact, Content, DesiredState, Visibility};
use crate::trust::{Approvals, TrustRequest, pending};

/// A destination holds something that Hydor did not create.
pub const CONFLICT: Code = Code::new("fs.conflict");
/// Somebody edited something that Hydor generated.
pub const DRIFT: Code = Code::new("fs.drift");
/// A destination cannot be a regular file inside the project.
pub const BLOCKED_PATH: Code = Code::new("fs.blocked_path");
/// Something that existed before Hydor is no longer managed.
pub const KEPT_ADOPTED: Code = Code::new("fs.kept_adopted");
/// Something that the user edited is no longer managed.
pub const KEPT_EDITED: Code = Code::new("fs.kept_edited");
/// Something that cannot be deleted safely is no longer managed.
pub const KEPT_BLOCKED: Code = Code::new("fs.kept_blocked");
/// A JSON file that the user also edits cannot be understood.
pub const INVALID_JSON: Code = Code::new("fs.invalid_json");
/// An entry of Hydor is no longer in its array, and one of the others could be it.
pub const ENTRY_MISSING: Code = Code::new("fs.entry_missing");
/// The project changed after planning.
pub const PLAN_CHANGED: Code = Code::new("plan.changed");

/// Every code of this module.
pub const CODES: &[Code] = &[
    CONFLICT,
    DRIFT,
    BLOCKED_PATH,
    KEPT_ADOPTED,
    KEPT_EDITED,
    KEPT_BLOCKED,
    INVALID_JSON,
    ENTRY_MISSING,
    PLAN_CHANGED,
];

/// Place that an artifact takes: a file, or a key or an array inside a JSON file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Destination {
    /// File.
    pub path: RelPath,
    /// Position inside it, unless it is the whole file.
    pub pointer: Option<JsonPointer>,
}

impl Destination {
    /// Reads a destination as it is shown, such as `.mcp.json#/mcpServers/db`.
    ///
    /// # Errors
    ///
    /// Fails if the file or the position are not valid.
    pub fn parse(text: &str) -> Result<Self, InvalidText> {
        let parts = text.split_once('#');
        let parts =
            parts.filter(|(file, pointer)| file.ends_with(".json") && pointer.starts_with('/'));
        let (file, pointer) = match parts {
            Some((file, pointer)) => (file, Some(JsonPointer::parse(pointer)?)),
            None => (text, None),
        };
        Ok(Self {
            path: RelPath::parse(file).map_err(|_| InvalidText)?,
            pointer,
        })
    }
}

impl From<RelPath> for Destination {
    fn from(path: RelPath) -> Self {
        Self {
            path,
            pointer: None,
        }
    }
}

impl fmt::Display for Destination {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.pointer {
            None => write!(formatter, "{}", self.path),
            Some(pointer) => write!(formatter, "{}#{pointer}", self.path),
        }
    }
}

/// What the disk holds at the destinations that matter.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Observed {
    /// State of each destination.
    pub files: BTreeMap<RelPath, Observation>,
    /// Content of the JSON files that exist and that the user also edits.
    pub json: BTreeMap<RelPath, Result<JsonFile, InvalidJson>>,
    /// Text of the files that have a block of Hydor.
    pub blocks: BTreeMap<BlockFile, String>,
}

impl Observed {
    /// What the disk holds at a destination. One that was not observed counts as absent, and
    /// applying the plan checks it again before writing.
    pub fn at(&self, path: &RelPath) -> &Observation {
        self.files.get(path).unwrap_or(&Observation::Absent)
    }
}

/// What the disk holds at one destination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Observation {
    /// Nothing.
    Absent,
    /// A file with this content.
    Present(ContentHash),
    /// The file system finds it, or a folder above it, under a name that only differs in case.
    CaseAlias {
        /// First path with another name.
        real: RelPath,
        /// Everything at that path that is not a folder.
        files: BTreeSet<RelPath>,
        /// The folders at that path.
        folders: BTreeSet<RelPath>,
    },
    /// It cannot be written safely.
    Blocked(BlockReason),
}

/// Why a destination cannot be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockReason {
    /// It, or a folder above it, is a symbolic link.
    Symlink(RelPath),
    /// It is a folder with this content.
    IsFolder {
        /// Everything inside that is not a folder.
        files: BTreeSet<RelPath>,
        /// The folder and the ones inside.
        folders: BTreeSet<RelPath>,
    },
    /// This path above it is a file.
    ParentIsFile(RelPath),
}

/// What a plan is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Leave what the packs want.
    #[default]
    Sync,
    /// Leave the project as it was before Hydor.
    Clean,
}

/// What the user allows to lose.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Force {
    /// Everything that Hydor registered and somebody edited.
    pub managed: bool,
    /// These destinations, whoever they belong to.
    pub destinations: BTreeSet<Destination>,
}

impl Force {
    fn covers(&self, destination: &Destination) -> bool {
        self.managed || self.destinations.contains(destination)
    }
}

/// What Hydor knows about a project before planning.
#[derive(Debug, Clone, Copy)]
pub struct Current<'a> {
    /// What Hydor registered for the target.
    pub known: &'a TargetState,
    /// Folders that Hydor created.
    pub folders: &'a BTreeSet<RelPath>,
    /// Temporary files of an interrupted run, which are deleted before anything else.
    pub temps: &'a [RelPath],
    /// What the disk holds at the desired and registered destinations.
    pub observed: &'a Observed,
    /// What the plan is for.
    pub mode: Mode,
    /// What the user allows to lose.
    pub force: &'a Force,
    /// What the user approved.
    pub approvals: &'a Approvals,
}

/// What to do in the project, for every target.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// Plan of each target, in the order of the manifest.
    pub targets: Vec<TargetPlan>,
    /// What is hidden from git and goes to new worktrees.
    pub blocks: BlockPlan,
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
    /// Files that nobody wants and that are not deleted.
    pub kept: Vec<Kept>,
    /// Explains what is kept.
    pub notes: Vec<Diagnostic>,
    /// What will be registered once everything is applied.
    pub state: TargetState,
    /// What the user must have approved to apply it.
    pub approvals: Approvals,
}

/// Change of one resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Resource.
    pub resource: ResourceId,
    /// What happens to it.
    pub action: Action,
    /// What happens to its files, sorted by path.
    pub operations: Vec<FileOp>,
    /// Destinations that already hold the desired content.
    pub adopted: Vec<Destination>,
    /// Approval that it needs first.
    pub trust: Option<TrustRequest>,
}

/// Something that nobody wants and that is not deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// Where it is.
    pub destination: Destination,
    /// Resource that generated it.
    pub resource: ResourceId,
    /// Why its resource is kept.
    pub reason: KeptReason,
}

/// Why a resource that nobody wants is not deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeptReason {
    /// It cannot be deleted safely.
    Blocked,
    /// It existed before Hydor.
    Adopted,
    /// Somebody edited it.
    Edited,
    /// It is not there, and one of the entries that are not of Hydor could be it.
    Missing,
}

/// What happens to a resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// It did not exist.
    Create,
    /// Some of its files already existed.
    Update,
    /// It is no longer wanted.
    Delete,
    /// It existed with the desired content.
    Adopt,
    /// It is as it should be, and only needs an approval.
    Approve,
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
        /// Content that it must have now, or nothing.
        before: Option<ContentHash>,
    },
    /// Delete the file.
    Delete {
        /// Destination.
        path: RelPath,
        /// Content that it must have now.
        before: ContentHash,
    },
    /// Change one key or entry of a JSON file. All the ones of a file are done at once.
    EditJson {
        /// File.
        path: RelPath,
        /// The key, or the array of the entry.
        pointer: JsonPointer,
        /// What changes.
        edit: JsonEdit,
        /// Whether the team commits the file.
        visibility: Visibility,
        /// Content that the file must have now, or nothing.
        before: Option<ContentHash>,
    },
}

impl FileOp {
    /// File that it changes.
    pub fn path(&self) -> &RelPath {
        match self {
            Self::Write { path, .. } | Self::Delete { path, .. } | Self::EditJson { path, .. } => {
                path
            }
        }
    }

    /// Place that it changes, unless it is the whole file.
    pub fn place(&self) -> Option<JsonPlace<'_>> {
        match self {
            Self::Write { .. } | Self::Delete { .. } => None,
            Self::EditJson { pointer, edit, .. } => Some(match edit {
                JsonEdit::Set { .. } | JsonEdit::Unset { .. } => JsonPlace::Key(pointer),
                JsonEdit::Insert(_) | JsonEdit::Replace { .. } | JsonEdit::Remove { .. } => {
                    JsonPlace::Array(pointer)
                }
            }),
        }
    }

    /// Destination.
    pub fn destination(&self) -> Destination {
        Destination {
            path: self.path().clone(),
            pointer: match self {
                Self::Write { .. } | Self::Delete { .. } => None,
                Self::EditJson { pointer, .. } => Some(pointer.clone()),
            },
        }
    }

    /// Content that the file must have now, or nothing.
    pub fn before(&self) -> Option<ContentHash> {
        match self {
            Self::Write { before, .. } | Self::EditJson { before, .. } => *before,
            Self::Delete { before, .. } => Some(*before),
        }
    }
}

/// Destination that stops the whole plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocker {
    /// Resource that needs it.
    pub resource: ResourceId,
    /// Destination.
    pub destination: Destination,
    /// Why it stops the plan.
    pub reason: BlockerReason,
}

/// Why a destination stops the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockerReason {
    /// It holds something that Hydor did not create.
    Conflict,
    /// It exists under a name that only differs in case.
    OtherCase(RelPath),
    /// Somebody edited what Hydor generated.
    Drift,
    /// It cannot be written safely.
    Blocked(BlockReason),
    /// It is not the JSON that Hydor expects.
    InvalidJson(InvalidJson),
    /// The entry of Hydor is missing, and one of these could be it.
    EntryMissing(String),
}

/// Compares what a target wants with what Hydor registered and what the disk holds.
pub fn reconcile(target: TargetId, desired: &DesiredState, current: Current<'_>) -> TargetPlan {
    let mut draft = Draft {
        current,
        plan: TargetPlan {
            target,
            mode: desired.mode().to_owned(),
            changes: Vec::new(),
            blockers: Vec::new(),
            kept: Vec::new(),
            notes: Vec::new(),
            state: TargetState::default(),
            approvals: Approvals::of(desired),
        },
        changes: BTreeMap::new(),
        deleted: current.temps.iter().cloned().collect(),
    };
    let known = current.known.files.values().map(|record| &record.resource);
    let inside = current
        .known
        .json_keys
        .iter()
        .chain(&current.known.json_entries);
    let known = known.chain(inside.map(|record| &record.resource));
    let known: BTreeSet<&ResourceId> = known.collect();
    let arrays = draft.arrays(desired);
    draft.release(desired, &arrays);
    for artifact in desired.artifacts() {
        match &artifact.content {
            Content::File { bytes, executable } => draft.want(artifact, bytes, *executable),
            Content::JsonKey { pointer, value } => draft.want_key(artifact, pointer, value),
            Content::JsonEntry { .. } => {}
        }
    }
    for array in &arrays {
        draft.want_entries(array);
    }
    for (resource, progress) in &mut draft.changes {
        progress.is_known |= known.contains(resource);
    }
    draft.plan.state.json_keys.sort();
    draft.plan.state.json_entries.sort();
    draft.finish(pending(desired, current.approvals))
}

/// What happens to something that is wanted, a file or a key, if nothing stops it.
struct Wish {
    /// Whether it has to be written.
    writes: bool,
    /// Whether it was already there and Hydor did not know it.
    adopts: bool,
    origin: Origin,
}

/// Rows 1 to 7. Without an answer it cannot be touched.
fn wish(
    wanted: ContentHash,
    record: Option<(ContentHash, Origin)>,
    found: Option<ContentHash>,
    force: &Force,
    destination: &Destination,
) -> Option<Wish> {
    let wish = |writes, origin| Wish {
        writes,
        adopts: !writes && record.is_none(),
        origin,
    };
    let Some(found) = found else {
        return Some(wish(true, Origin::Created));
    };
    match record {
        None if found == wanted => Some(wish(false, Origin::Adopted)),
        None => {
            let is_named = force.destinations.contains(destination);
            is_named.then(|| wish(true, Origin::Created))
        }
        Some((old, origin)) if found == wanted => {
            let is_ours = old == wanted;
            Some(wish(false, if is_ours { origin } else { Origin::Adopted }))
        }
        Some((old, origin)) => {
            let is_free = found == old || force.covers(destination);
            is_free.then(|| wish(true, origin))
        }
    }
}

/// What happens to a registered file or key that nobody wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    Gone,
    Delete(ContentHash),
    Keep(KeptReason),
}

#[derive(Default)]
struct Progress {
    operations: Vec<FileOp>,
    adopted: Vec<Destination>,
    is_known: bool,
    is_wanted: bool,
    is_blocked: bool,
}

struct Draft<'a> {
    current: Current<'a>,
    plan: TargetPlan,
    changes: BTreeMap<ResourceId, Progress>,
    deleted: BTreeSet<RelPath>,
}

/// One array of a JSON file, with everything that is decided about it.
struct Array<'a> {
    destination: Destination,
    /// Content of the file, unless it does not exist.
    before: Option<ContentHash>,
    artifacts: Vec<(&'a Artifact, &'a Value)>,
    /// Decision, or why nothing can be done.
    decision: Result<Decision<'a>, BlockerReason>,
    records: Vec<&'a JsonRecord>,
    /// Entries that are not of Hydor, for people. Empty if nobody has to know.
    others: String,
}

/// Something registered that nobody wants, and what deletes it.
struct Released {
    destination: Destination,
    fate: Fate,
    delete: Option<FileOp>,
}

impl Released {
    fn new(
        destination: Destination,
        fate: Fate,
        delete: impl FnOnce(ContentHash) -> FileOp,
    ) -> Self {
        Self {
            destination,
            fate,
            delete: match fate {
                Fate::Delete(before) => Some(delete(before)),
                Fate::Gone | Fate::Keep(_) => None,
            },
        }
    }
}

impl<'a> Draft<'a> {
    /// Every array where Hydor has or wants something.
    fn arrays(&self, desired: &'a DesiredState) -> Vec<Array<'a>> {
        let mut groups: BTreeMap<Destination, (Vec<_>, Vec<_>)> = BTreeMap::new();
        for artifact in desired.artifacts() {
            if let Content::JsonEntry { array, value } = &artifact.content {
                let destination = Destination {
                    path: artifact.path.clone(),
                    pointer: Some(array.clone()),
                };
                let (artifacts, _) = groups.entry(destination).or_default();
                artifacts.push((artifact, value));
            }
        }
        for record in &self.current.known.json_entries {
            let destination = Destination {
                path: record.file.clone(),
                pointer: Some(record.pointer.clone()),
            };
            groups.entry(destination).or_default().1.push(record);
        }
        let groups = groups.into_iter();
        let arrays = groups.map(|(destination, (artifacts, records))| {
            let wanted = artifacts.iter().map(|(artifact, value)| Wanted {
                resource: &artifact.resource,
                value,
            });
            let wanted: Vec<Wanted<'_>> = wanted.collect();
            let (before, entries) = self.entries(&destination);
            let decision = entries.map(|entries| {
                decide(&wanted, &records, entries, &|index| {
                    self.is_commented(&destination, Some(index))
                })
            });
            let others = decision.as_ref().map(|decision| {
                let missing = |fate: &entries::Fate| *fate == entries::Fate::Missing;
                let is_missing = decision.wanted.iter().any(missing)
                    || decision.released.iter().any(|(_, index)| index.is_none());
                if is_missing {
                    shown(&decision.unowned)
                } else {
                    String::new()
                }
            });
            Array {
                others: others.unwrap_or_default(),
                decision,
                destination,
                before,
                artifacts,
                records,
            }
        });
        arrays.collect()
    }

    /// Whether replacing a key, or an entry of an array, would lose a comment that nobody allowed to
    /// lose.
    fn is_commented(&self, place: &Destination, index: Option<usize>) -> bool {
        let file = self.current.observed.json.get(&place.path);
        let commented = file.and_then(|file| Some(&file.as_ref().ok()?.commented));
        let pointer = place.pointer.clone().unwrap_or_default();
        commented.is_some_and(|commented| commented.contains(&(pointer, index)))
            && !self.current.force.covers(place)
    }

    /// Hash of a JSON file and entries of one of its arrays, or why they cannot be known.
    fn entries(
        &self,
        array: &Destination,
    ) -> (Option<ContentHash>, Result<&'a [Value], BlockerReason>) {
        let (before, file) = self.json(&array.path);
        let entries = file.map(|file| match (file, &array.pointer) {
            (Some(file), Some(pointer)) => file.entries(pointer),
            _ => &[],
        });
        (before, entries)
    }

    /// Hash and content of a JSON file if it exists, or why it cannot be used.
    fn json(
        &self,
        path: &RelPath,
    ) -> (
        Option<ContentHash>,
        Result<Option<&'a JsonFile>, BlockerReason>,
    ) {
        let observed = self.current.observed;
        match observed.at(path) {
            Observation::Absent => (None, Ok(None)),
            Observation::Blocked(reason) => (None, Err(BlockerReason::Blocked(reason.clone()))),
            Observation::CaseAlias { real, .. } => {
                (None, Err(BlockerReason::OtherCase(real.clone())))
            }
            Observation::Present(hash) => {
                let file = observed.json.get(path).map(Result::as_ref).transpose();
                let file = file.map_err(|error| BlockerReason::InvalidJson(error.clone()));
                (Some(*hash), file)
            }
        }
    }

    /// Rows 8 to 11, 13 and 14, and A9 to A11: what is registered and no longer wanted.
    fn release(&mut self, desired: &DesiredState, arrays: &[Array<'_>]) {
        let artifacts = desired.artifacts().iter();
        let wanted_resources: BTreeSet<&ResourceId> = artifacts
            .clone()
            .map(|artifact| &artifact.resource)
            .collect();
        let wanted: BTreeSet<Destination> = artifacts.map(Artifact::destination).collect();
        let mut released: BTreeMap<ResourceId, Vec<Released>> = BTreeMap::new();
        for (path, record) in &self.current.known.files {
            let destination = Destination::from(path.clone());
            if wanted.contains(&destination) {
                continue;
            }
            let fate = match self.current.observed.at(path) {
                Observation::Absent => Fate::Gone,
                Observation::Blocked(_) | Observation::CaseAlias { .. } => {
                    Fate::Keep(KeptReason::Blocked)
                }
                Observation::Present(found) => {
                    self.fate(*found, record.hash, record.origin, &destination)
                }
            };
            let delete = |before| FileOp::Delete {
                path: path.clone(),
                before,
            };
            let files = released.entry(record.resource.clone()).or_default();
            files.push(Released::new(destination, fate, delete));
        }
        for record in &self.current.known.json_keys {
            let destination = Destination {
                path: record.file.clone(),
                pointer: Some(record.pointer.clone()),
            };
            if wanted.contains(&destination) {
                continue;
            }
            let (before, found) = self.key(&destination);
            let fate = match found {
                Ok(None) => Fate::Gone,
                Ok(Some(found)) => {
                    match self.fate(found, record.hash, record.origin, &destination) {
                        Fate::Delete(_) if self.is_commented(&destination, None) => {
                            Fate::Keep(KeptReason::Edited)
                        }
                        fate => fate,
                    }
                }
                Err(reason @ BlockerReason::InvalidJson(_)) => {
                    self.block(&record.resource, &destination, reason);
                    continue;
                }
                Err(_) => Fate::Keep(KeptReason::Blocked),
            };
            let delete = |old| FileOp::EditJson {
                path: record.file.clone(),
                pointer: record.pointer.clone(),
                edit: JsonEdit::Unset { old },
                visibility: Visibility::Shared,
                before,
            };
            let keys = released.entry(record.resource.clone()).or_default();
            keys.push(Released::new(destination, fate, delete));
        }
        for array in arrays {
            for (resource, entry) in self.release_entries(array) {
                released.entry(resource).or_default().push(entry);
            }
        }
        for (resource, all) in released {
            let reasons = all.iter().filter_map(|one| match one.fate {
                Fate::Keep(reason) => Some(reason),
                Fate::Gone | Fate::Delete(_) => None,
            });
            let kept = reasons.max();
            let keeps_all = kept.is_some() && !wanted_resources.contains(&resource);
            let mut kept_ones = Vec::new();
            for one in all {
                match (one.fate, one.delete) {
                    (Fate::Delete(_), Some(delete)) if !keeps_all => {
                        if one.destination.pointer.is_none() {
                            self.deleted.insert(one.destination.path);
                        }
                        let progress = self.changes.entry(resource.clone()).or_default();
                        progress.operations.push(delete);
                    }
                    (Fate::Gone, _) => {}
                    _ => kept_ones.push(one.destination),
                }
            }
            if let Some(reason) = kept {
                self.keep(&resource, reason, kept_ones, arrays);
            }
        }
    }

    /// What happens to the entries of an array that nobody wants.
    fn release_entries(&mut self, array: &Array<'_>) -> Vec<(ResourceId, Released)> {
        let lifts_all = self.current.mode == Mode::Clean && self.current.force.managed;
        let released = |record: &JsonRecord, fate, delete| {
            let one = Released {
                destination: array.destination.clone(),
                fate,
                delete,
            };
            (record.resource.clone(), one)
        };
        let decision = match &array.decision {
            Ok(decision) => decision,
            Err(BlockerReason::InvalidJson(invalid)) => {
                for record in &array.records {
                    self.block(
                        &record.resource,
                        &array.destination,
                        BlockerReason::InvalidJson(invalid.clone()),
                    );
                }
                return Vec::new();
            }
            Err(_) => {
                let is_wanted = |record: &&&JsonRecord| {
                    let mut artifacts = array.artifacts.iter();
                    artifacts.any(|(artifact, _)| artifact.resource == record.resource)
                };
                let unwanted = array.records.iter().filter(|record| !is_wanted(record));
                let kept = Fate::Keep(KeptReason::Blocked);
                return unwanted
                    .map(|record| released(record, kept, None))
                    .collect();
            }
        };
        let mut all = Vec::new();
        for (record, index) in &decision.released {
            all.push(match index {
                Some(index) if record.origin == Origin::Created || lifts_all => {
                    let delete = FileOp::EditJson {
                        path: array.destination.path.clone(),
                        pointer: record.pointer.clone(),
                        edit: JsonEdit::Remove {
                            index: *index,
                            old: record.hash,
                        },
                        visibility: Visibility::Shared,
                        before: array.before,
                    };
                    released(record, Fate::Delete(record.hash), Some(delete))
                }
                Some(_) => released(record, Fate::Keep(KeptReason::Adopted), None),
                None if decision.unowned.is_empty() => released(record, Fate::Gone, None),
                None if lifts_all => {
                    let note = missing_note(&record.resource, array);
                    self.plan.notes.push(note);
                    released(record, Fate::Gone, None)
                }
                None => released(record, Fate::Keep(KeptReason::Missing), None),
            });
        }
        all
    }

    /// Rows 9 to 11: a file or a key that is there and nobody wants.
    fn fate(
        &self,
        found: ContentHash,
        registered: ContentHash,
        origin: Origin,
        destination: &Destination,
    ) -> Fate {
        let force = self.current.force;
        match origin {
            Origin::Adopted => match self.current.mode {
                Mode::Clean if force.managed => Fate::Delete(found),
                Mode::Clean | Mode::Sync => Fate::Keep(KeptReason::Adopted),
            },
            Origin::Created if found == registered || force.covers(destination) => {
                Fate::Delete(found)
            }
            Origin::Created => Fate::Keep(KeptReason::Edited),
        }
    }

    /// Hash of a JSON file and of one of its keys, or why it cannot be known.
    fn key(
        &self,
        key: &Destination,
    ) -> (
        Option<ContentHash>,
        Result<Option<ContentHash>, BlockerReason>,
    ) {
        let (before, file) = self.json(&key.path);
        let value = file.map(|file| {
            let pointer = key.pointer.as_ref()?;
            file?.keys.get(pointer).map(json::hash)
        });
        (before, value)
    }

    fn keep(
        &mut self,
        resource: &ResourceId,
        reason: KeptReason,
        destinations: Vec<Destination>,
        arrays: &[Array<'_>],
    ) {
        let missing = arrays.iter().filter(|_| reason == KeptReason::Missing);
        for array in missing.filter(|array| destinations.contains(&array.destination)) {
            self.plan.notes.push(missing_note(resource, array));
        }
        let mode = self.current.mode;
        let note = kept_note(resource, reason, &destinations, mode);
        self.plan.notes.extend(note);
        for destination in destinations {
            if mode == Mode::Clean {
                let is_kept = |record: &&JsonRecord| {
                    record.resource == *resource
                        && record.file == destination.path
                        && Some(&record.pointer) == destination.pointer.as_ref()
                };
                let keys = self.current.known.json_keys.iter().filter(is_kept);
                self.plan.state.json_keys.extend(keys.cloned());
                let entries = self.current.known.json_entries.iter().filter(is_kept);
                self.plan.state.json_entries.extend(entries.cloned());
                let record = self.current.known.files.get(&destination.path);
                let record = record.filter(|_| destination.pointer.is_none());
                let record = record.map(|record| (destination.path.clone(), record.clone()));
                self.plan.state.files.extend(record);
            }
            self.plan.kept.push(Kept {
                destination,
                resource: resource.clone(),
                reason,
            });
        }
    }

    /// Stops the plan.
    fn block(&mut self, resource: &ResourceId, destination: &Destination, reason: BlockerReason) {
        self.changes.entry(resource.clone()).or_default().is_blocked = true;
        let blocker = Blocker {
            resource: resource.clone(),
            destination: destination.clone(),
            reason,
        };
        if !self.plan.blockers.contains(&blocker) {
            self.plan.blockers.push(blocker);
        }
    }

    /// Rows A1 to A8, 12 and 13: the entries of an array that are wanted.
    fn want_entries(&mut self, array: &Array<'_>) {
        let decision = match &array.decision {
            Ok(decision) => decision,
            Err(reason) => {
                for (artifact, _) in &array.artifacts {
                    self.block(&artifact.resource, &array.destination, reason.clone());
                }
                return;
            }
        };
        for ((artifact, value), fate) in array.artifacts.iter().zip(&decision.wanted) {
            let value = *value;
            let is_forced = self.current.force.covers(&array.destination);
            let progress = self.changes.entry(artifact.resource.clone()).or_default();
            progress.is_wanted = true;
            let insert = || JsonEdit::Insert(value.clone());
            let (edit, origin) = match fate {
                entries::Fate::Keep(origin) => (None, *origin),
                entries::Fate::Adopt => {
                    progress.adopted.push(array.destination.clone());
                    (None, Origin::Adopted)
                }
                entries::Fate::Create => (Some(insert()), Origin::Created),
                entries::Fate::Missing if is_forced => (Some(insert()), Origin::Created),
                entries::Fate::Replace(index, old, origin) => {
                    let (index, old, value) = (*index, *old, value.clone());
                    (Some(JsonEdit::Replace { index, old, value }), *origin)
                }
                entries::Fate::Swap(index, old) => {
                    let (index, old) = (*index, *old);
                    (Some(JsonEdit::Remove { index, old }), Origin::Adopted)
                }
                entries::Fate::Missing => {
                    let reason = BlockerReason::EntryMissing(array.others.clone());
                    self.block(&artifact.resource, &array.destination, reason);
                    continue;
                }
            };
            let pointer = array.destination.pointer.clone().unwrap_or_default();
            if let Some(edit) = edit {
                progress.operations.push(FileOp::EditJson {
                    path: artifact.path.clone(),
                    pointer: pointer.clone(),
                    edit,
                    visibility: artifact.visibility,
                    before: array.before,
                });
            }
            self.plan.state.json_entries.push(JsonRecord {
                file: artifact.path.clone(),
                pointer,
                hash: json::hash(value),
                resource: artifact.resource.clone(),
                origin,
            });
        }
    }

    /// Rows 1 to 7 and 12: what is wanted.
    fn want(&mut self, artifact: &Artifact, bytes: &[u8], executable: bool) {
        let path = &artifact.path;
        let destination = Destination::from(path.clone());
        let hash = ContentHash::of(bytes);
        let record = self.current.known.files.get(path);
        let progress = self.changes.entry(artifact.resource.clone()).or_default();
        progress.is_wanted = true;

        let deleted = &self.deleted;
        let disappears = |files: &BTreeSet<RelPath>, folders: &BTreeSet<RelPath>| {
            files.is_subset(deleted) && folders.is_subset(self.current.folders)
        };
        let is_cleared = |reason: &BlockReason| match reason {
            BlockReason::Symlink(_) => false,
            BlockReason::ParentIsFile(parent) => deleted.contains(parent),
            BlockReason::IsFolder { files, folders } => disappears(files, folders),
        };
        let found = match self.current.observed.at(path) {
            Observation::CaseAlias { files, folders, .. } if disappears(files, folders) => {
                &Observation::Absent
            }
            Observation::Blocked(reason) if is_cleared(reason) => &Observation::Absent,
            found => found,
        };
        let found = match found {
            Observation::Absent => Ok(None),
            Observation::Present(found) => Ok(Some(*found)),
            Observation::Blocked(reason) => Err(BlockerReason::Blocked(reason.clone())),
            Observation::CaseAlias { real, .. } => Err(BlockerReason::OtherCase(real.clone())),
        };
        let known = record.map(|record| (record.hash, record.origin));
        let Some((wish, before)) = self.grant(artifact, &destination, hash, known, found) else {
            return;
        };
        if wish.writes {
            let progress = self.changes.entry(artifact.resource.clone()).or_default();
            progress.operations.push(FileOp::Write {
                path: path.clone(),
                bytes: bytes.to_vec(),
                executable,
                visibility: artifact.visibility,
                before,
            });
        }
        let record = Record {
            hash,
            resource: artifact.resource.clone(),
            origin: wish.origin,
        };
        self.plan.state.files.insert(path.clone(), record);
    }

    /// Rows 1 to 7, 12 and 13 for a key of a JSON file.
    fn want_key(&mut self, artifact: &Artifact, pointer: &JsonPointer, value: &Value) {
        let destination = artifact.destination();
        let hash = json::hash(value);
        let mut keys = self.current.known.json_keys.iter();
        let record = keys.find(|key| key.file == artifact.path && key.pointer == *pointer);
        let known = record.map(|record| (record.hash, record.origin));
        let progress = self.changes.entry(artifact.resource.clone()).or_default();
        progress.is_wanted = true;
        let (before, found) = self.key(&destination);
        let is_other = found != Ok(Some(hash));
        if is_other && record.is_some() && self.is_commented(&destination, None) {
            self.block(&artifact.resource, &destination, BlockerReason::Drift);
            return;
        }
        let Some((wish, old)) = self.grant(artifact, &destination, hash, known, found) else {
            return;
        };
        if wish.writes {
            let progress = self.changes.entry(artifact.resource.clone()).or_default();
            progress.operations.push(FileOp::EditJson {
                path: artifact.path.clone(),
                pointer: pointer.clone(),
                edit: JsonEdit::Set {
                    old,
                    value: value.clone(),
                },
                visibility: artifact.visibility,
                before,
            });
        }
        self.plan.state.json_keys.push(JsonRecord {
            file: artifact.path.clone(),
            pointer: pointer.clone(),
            hash,
            resource: artifact.resource.clone(),
            origin: wish.origin,
        });
    }

    /// What to do with something wanted and what is there now, unless it stops the plan.
    fn grant(
        &mut self,
        artifact: &Artifact,
        destination: &Destination,
        wanted: ContentHash,
        known: Option<(ContentHash, Origin)>,
        found: Result<Option<ContentHash>, BlockerReason>,
    ) -> Option<(Wish, Option<ContentHash>)> {
        let force = self.current.force;
        let wish = found.and_then(|found| {
            let wish = wish(wanted, known, found, force, destination);
            let wish = wish.map(|wish| (wish, found));
            wish.ok_or(if known.is_some() {
                BlockerReason::Drift
            } else {
                BlockerReason::Conflict
            })
        });
        match wish {
            Ok((wish, found)) => {
                if wish.adopts {
                    let progress = self.changes.entry(artifact.resource.clone()).or_default();
                    progress.adopted.push(destination.clone());
                }
                Some((wish, found))
            }
            Err(reason) => {
                self.block(&artifact.resource, destination, reason);
                None
            }
        }
    }

    fn finish(mut self, requests: Vec<TrustRequest>) -> TargetPlan {
        let requests = requests.into_iter();
        let mut requests: BTreeMap<ResourceId, TrustRequest> = requests
            .map(|request| (request.resource.clone(), request))
            .collect();
        for (resource, mut progress) in self.changes {
            let trust = requests.remove(&resource);
            let action = match (progress.operations.is_empty(), progress.adopted.is_empty()) {
                (true, true) if trust.is_some() && !progress.is_blocked => Action::Approve,
                (true, true) => continue,
                (true, false) => Action::Adopt,
                _ if !progress.is_wanted => Action::Delete,
                (false, true) if !progress.is_known => Action::Create,
                _ => Action::Update,
            };
            progress.operations.sort_by(|a, b| a.path().cmp(b.path()));
            self.plan.changes.push(Change {
                resource,
                action,
                operations: progress.operations,
                adopted: progress.adopted,
                trust,
            });
        }
        self.plan
    }
}

/// Entries that a person could recognize, as JSON.
fn shown(entries: &[&Value]) -> String {
    const MOST: usize = 5;
    const LONGEST: usize = 200;
    let shown = entries.iter().take(MOST).map(|entry| {
        let text = entry.to_string();
        let start: String = text.chars().take(LONGEST).collect();
        let end = if start.len() < text.len() { "…" } else { "" };
        format!("`{start}{end}`")
    });
    let mut shown: Vec<String> = shown.collect();
    if entries.len() > MOST {
        shown.push(format!("y {} más", entries.len() - MOST));
    }
    shown.join(", ")
}

fn missing_note(resource: &ResourceId, array: &Array<'_>) -> Diagnostic {
    let (destination, others) = (&array.destination, &array.others);
    Diagnostic::warning(
        ENTRY_MISSING,
        format!("la entrada de `{resource}` ya no está en `{destination}`, y puede ser una de estas, editada: {others}"),
        "si es una de ellas, sigue activa: quítala a mano cuando ya no la quieras",
    )
    .with_resource(resource.clone())
}

fn kept_note(
    resource: &ResourceId,
    reason: KeptReason,
    destinations: &[Destination],
    mode: Mode,
) -> Option<Diagnostic> {
    let (code, why) = match reason {
        KeptReason::Adopted => (KEPT_ADOPTED, "ya existía antes de Hydor"),
        KeptReason::Blocked => (KEPT_BLOCKED, "no se puede borrar sin riesgo"),
        KeptReason::Edited => (KEPT_EDITED, "alguien lo editó"),
        KeptReason::Missing => return None,
    };
    let paths: Vec<String> = destinations.iter().map(|one| format!("`{one}`")).collect();
    let is_active = destinations.iter().any(|one| one.pointer.is_some());
    let active = if is_active { "; sigue activo" } else { "" };
    let paths = format!("{}{active}", paths.join(", "));
    let (message, help) = match mode {
        Mode::Sync => (
            format!("Hydor deja de gestionar `{resource}` y lo conserva, porque {why}: {paths}"),
            "bórralo a mano si ya no lo quieres",
        ),
        Mode::Clean => (
            format!("se conserva `{resource}`, porque {why}: {paths}"),
            match reason {
                KeptReason::Blocked => {
                    "si es un enlace, una carpeta o cambió de mayúsculas, deshazlo y repite la orden"
                }
                _ => "ejecuta `hydor clean --force` para borrarlo también",
            },
        ),
    };
    Some(Diagnostic::warning(code, message, help).with_resource(resource.clone()))
}

/// Edit without its position, which depends on what the user has in the file.
fn describe(edit: &JsonEdit) -> String {
    match edit {
        JsonEdit::Insert(value) => format!("nothing {}", json::hash(value)),
        JsonEdit::Replace { old, value, .. } => format!("{old} {}", json::hash(value)),
        JsonEdit::Remove { old, .. } | JsonEdit::Unset { old } => format!("{old} nothing"),
        JsonEdit::Set { old, value } => {
            let old = old.map_or_else(|| "nothing".to_owned(), |old| old.to_string());
            format!("{old} {}", json::hash(value))
        }
    }
}

impl Plan {
    /// Hash that identifies exactly what this plan would do.
    pub fn hash(&self) -> ContentHash {
        let mut hasher = FieldHasher::new("hydor-plan-v1");
        let mut field = |text: String| hasher.field(text.as_bytes());
        for plan in &self.targets {
            field(format!("target {} {}", plan.target, plan.mode));
            for change in &plan.changes {
                field(format!("change {}", change.resource));
                if let Some(request) = &change.trust {
                    field(format!("approve {}", request.hash));
                }
                for operation in &change.operations {
                    if let FileOp::EditJson { edit, .. } = operation {
                        field(format!(
                            "json {} {}",
                            operation.destination(),
                            describe(edit)
                        ));
                        continue;
                    }
                    let before = operation.before();
                    let after = match operation {
                        FileOp::Write {
                            bytes, executable, ..
                        } => format!("{} {executable}", ContentHash::of(bytes)),
                        FileOp::Delete { .. } | FileOp::EditJson { .. } => "nothing".to_owned(),
                    };
                    let before =
                        before.map_or_else(|| "nothing".to_owned(), |hash| hash.to_string());
                    field(format!("file {} {before} {after}", operation.path()));
                }
                for path in &change.adopted {
                    field(format!("adopt {path}"));
                }
            }
            for blocker in &plan.blockers {
                let code = blocker.diagnostic().code;
                field(format!("block {} {code}", blocker.destination));
            }
        }
        for edit in &self.blocks.edits {
            let (file, id) = (edit.block.file.as_str(), &edit.block.id);
            let lines: Vec<&str> = edit.block.lines.iter().map(String::as_str).collect();
            field(format!("lines {file} {id} {}", lines.join("\n")));
        }
        for blocker in &self.blocks.blockers {
            field(format!("block {} {}", blocker.code, blocker.message));
        }
        hasher.finish()
    }

    /// Whether applying it would change something. In a project without state, what each machine
    /// generates for itself does not count.
    pub fn has_changes(&self, has_state: bool) -> bool {
        if has_state && !self.blocks.edits.is_empty() {
            return true;
        }
        let changes = self.targets.iter().flat_map(|plan| &plan.changes);
        let mut operations = changes.flat_map(|change| &change.operations);
        operations.any(|operation| match operation {
            FileOp::Write { visibility, .. } | FileOp::EditJson { visibility, .. } => {
                has_state || *visibility == Visibility::Shared
            }
            FileOp::Delete { .. } => true,
        })
    }

    /// Approvals that are missing.
    pub fn requests(&self) -> impl Iterator<Item = &TrustRequest> {
        let changes = self.targets.iter().flat_map(|plan| &plan.changes);
        changes.filter_map(|change| change.trust.as_ref())
    }

    /// What the user must have approved to apply it.
    pub fn approvals(&self) -> Approvals {
        let mut approvals = Approvals::default();
        for plan in &self.targets {
            approvals.extend(&plan.approvals);
        }
        approvals
    }

    /// Explains what stops it. A file that is not valid is explained once, not once per resource.
    pub fn explain_blockers(&self) -> Vec<Diagnostic> {
        let mut invalid = BTreeSet::new();
        let blockers = self.targets.iter().flat_map(|plan| &plan.blockers);
        let blockers = blockers.filter(|blocker| {
            !matches!(blocker.reason, BlockerReason::InvalidJson(_))
                || invalid.insert(&blocker.destination.path)
        });
        let blockers = blockers.map(Blocker::diagnostic);
        blockers
            .chain(self.blocks.blockers.iter().cloned())
            .collect()
    }

    /// Explains what is kept or not done as the user could expect.
    pub fn notes(&self) -> impl Iterator<Item = &Diagnostic> {
        let targets = self.targets.iter().flat_map(|plan| &plan.notes);
        targets.chain(&self.blocks.notes)
    }

    /// Whether something stops it.
    pub fn is_blocked(&self) -> bool {
        !self.blocks.blockers.is_empty()
            || self.targets.iter().any(|plan| !plan.blockers.is_empty())
    }
}

impl Blocker {
    /// Explains the blocker to the user.
    pub fn diagnostic(&self) -> Diagnostic {
        let path = &self.destination;
        let found = match &self.reason {
            BlockerReason::Conflict => Diagnostic::error(
                CONFLICT,
                format!("`{path}` ya existe y no lo creó Hydor"),
                format!(
                    "para usar la versión del pack: `hydor sync --force={path}`; para conservar la tuya, excluye `{}` en el perfil",
                    self.resource
                ),
            ),
            BlockerReason::OtherCase(other) => Diagnostic::error(
                CONFLICT,
                format!("`{path}` ya existe con otras mayúsculas: `{other}`"),
                "cambia el nombre de ese archivo o muévelo",
            ),
            BlockerReason::Drift => Diagnostic::error(
                DRIFT,
                format!("`{path}` cambió desde el último sync"),
                format!(
                    "para usar la versión del pack: `hydor sync --force={path}`; para conservar la tuya, excluye `{}` en el perfil",
                    self.resource
                ),
            ),
            BlockerReason::Blocked(BlockReason::Symlink(link)) => Diagnostic::error(
                BLOCKED_PATH,
                format!("`{path}` pasa por el enlace simbólico `{link}`"),
                "sustituye el enlace por una carpeta o un archivo real",
            ),
            BlockerReason::Blocked(BlockReason::IsFolder { .. }) => Diagnostic::error(
                BLOCKED_PATH,
                format!("`{path}` es una carpeta y Hydor necesita un archivo"),
                "mueve o borra esa carpeta",
            ),
            BlockerReason::Blocked(BlockReason::ParentIsFile(parent)) => Diagnostic::error(
                BLOCKED_PATH,
                format!("`{path}` no se puede crear: `{parent}` es un archivo"),
                "mueve o borra ese archivo",
            ),
            BlockerReason::InvalidJson(invalid) => Diagnostic::error(
                INVALID_JSON,
                format!("`{}`: {}", path.path, invalid.message),
                "corrígelo y repite la orden; si está vacío, escribe `{}` o bórralo",
            )
            .at(Location {
                file: path.path.to_string(),
                line: invalid.line,
                column: invalid.column,
            }),
            BlockerReason::EntryMissing(others) => Diagnostic::error(
                ENTRY_MISSING,
                format!(
                    "la entrada de `{}` ya no está en `{path}`, y puede ser una de estas, editada: {}",
                    self.resource, others
                ),
                format!(
                    "si no lo es, añádela otra vez con `hydor sync --force={path}`; para conservar tu versión, excluye `{}` en el perfil",
                    self.resource
                ),
            ),
        };
        found.with_resource(self.resource.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Location;
    use crate::id::{Name, ResourceKind};
    use crate::target::{Grant, GrantKind};
    use serde_json::json;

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

    fn hash(text: &str) -> ContentHash {
        ContentHash::of(text.as_bytes())
    }

    fn present(text: &str) -> Observation {
        Observation::Present(hash(text))
    }

    fn record(owner: &str, text: &str, origin: Origin) -> Record {
        Record {
            hash: hash(text),
            resource: resource(owner),
            origin,
        }
    }

    /// Project where every file belongs to the resource `a` unless it says otherwise.
    const SETTINGS: &str = "s.json";

    #[derive(Default)]
    struct Case {
        desired: Vec<(&'static str, &'static str, &'static str)>,
        known: TargetState,
        wanted_keys: Vec<(&'static str, &'static str, &'static str)>,
        wanted_entries: Vec<(&'static str, &'static str, &'static str)>,
        folders: BTreeSet<RelPath>,
        temps: Vec<RelPath>,
        observed: Observed,
        mode: Mode,
        force: Force,
        /// Whether every resource runs something.
        is_risky: bool,
    }

    impl Case {
        fn runs_something(mut self) -> Self {
            self.is_risky = true;
            self
        }

        fn wants(mut self, owner: &'static str, file: &'static str, text: &'static str) -> Self {
            self.desired.push((owner, file, text));
            self
        }

        fn knows(mut self, file: &str, record: Record) -> Self {
            self.known.files.insert(path(file), record);
            self
        }

        fn created(self, file: &str, text: &str) -> Self {
            self.knows(file, record("a", text, Origin::Created))
        }

        fn adopted(self, file: &str, text: &str) -> Self {
            self.knows(file, record("a", text, Origin::Adopted))
        }

        fn sees(mut self, file: &str, found: Observation) -> Self {
            self.observed.files.insert(path(file), found);
            self
        }

        /// Wants an entry in an array of the JSON file.
        fn wants_entry(
            mut self,
            owner: &'static str,
            array: &'static str,
            text: &'static str,
        ) -> Self {
            self.wanted_entries.push((owner, array, text));
            self
        }

        fn knows_entry(mut self, owner: &str, array: &str, text: &str, origin: Origin) -> Self {
            self.known.json_entries.push(JsonRecord {
                file: path(SETTINGS),
                pointer: JsonPointer::new([array]),
                hash: json::hash(&json!(text)),
                resource: resource(owner),
                origin,
            });
            self
        }

        /// The JSON file has these entries in the array `x` and none in the others.
        fn sees_entries(mut self, entries: &[&str]) -> Self {
            let values = entries.iter().map(|text| json!(text)).collect();
            let file = JsonFile {
                arrays: BTreeMap::from([(JsonPointer::new(["x"]), values)]),
                ..JsonFile::default()
            };
            self.observed.json.insert(path(SETTINGS), Ok(file));
            self.sees(SETTINGS, present("json"))
        }

        fn cleans(mut self) -> Self {
            self.mode = Mode::Clean;
            self
        }

        fn forces(mut self, file: Option<&str>) -> Self {
            self.force.managed = file.is_none();
            let file = file.map(|file| Destination::parse(file).unwrap());
            self.force.destinations.extend(file);
            self
        }

        fn plan(&self) -> TargetPlan {
            let artifacts = self.desired.iter().map(|(owner, file, text)| Artifact {
                resource: resource(owner),
                visibility: Visibility::Private,
                path: path(file),
                source: Location::start(*file),
                content: Content::File {
                    bytes: text.as_bytes().to_vec(),
                    executable: false,
                },
            });
            let entries = self.wanted_entries.iter();
            let entries = entries.map(|(owner, array, text)| Artifact {
                resource: resource(owner),
                visibility: Visibility::Private,
                path: path(SETTINGS),
                source: Location::start(SETTINGS),
                content: Content::JsonEntry {
                    array: JsonPointer::new([*array]),
                    value: json!(text),
                },
            });
            let keys = self.wanted_keys.iter();
            let keys = keys.map(|(owner, key, text)| Artifact {
                resource: resource(owner),
                visibility: Visibility::Shared,
                path: path(SETTINGS),
                source: Location::start(SETTINGS),
                content: Content::JsonKey {
                    pointer: JsonPointer::new(["k", *key]),
                    value: json!(text),
                },
            });
            let artifacts = artifacts.chain(entries).chain(keys);
            let owners = self.desired.iter().filter(|_| self.is_risky);
            let grants = owners.map(|(owner, ..)| {
                let grant = Grant {
                    kind: GrantKind::RunsCommand,
                    detail: "ls".to_owned(),
                    context: None,
                    location: Location::start("a"),
                };
                (resource(owner), vec![grant])
            });
            let desired = DesiredState::new("loose", artifacts.collect(), grants.collect());
            let current = Current {
                known: &self.known,
                folders: &self.folders,
                temps: &self.temps,
                observed: &self.observed,
                mode: self.mode,
                force: &self.force,
                approvals: &Approvals::default(),
            };
            reconcile(TargetId::new("claude"), &desired.unwrap(), current)
        }
    }

    /// Operations as text: `+x` creates, `~x` replaces and `-x` deletes.
    fn operations(plan: &TargetPlan) -> Vec<String> {
        let operations = plan.changes.iter().flat_map(|change| &change.operations);
        operations
            .map(|operation| match operation {
                FileOp::Write { path, before, .. } => {
                    format!("{}{path}", if before.is_some() { "~" } else { "+" })
                }
                FileOp::Delete { path, .. } => format!("-{path}"),
                FileOp::EditJson { edit, .. } => {
                    let place = operation.destination();
                    match edit {
                        JsonEdit::Insert(value) => format!("+{place} {value}"),
                        JsonEdit::Replace { index, value, .. } => {
                            format!("~{place}[{index}] {value}")
                        }
                        JsonEdit::Remove { index, .. } => format!("-{place}[{index}]"),
                        JsonEdit::Set { old, value } => {
                            let sign = if old.is_some() { "~" } else { "+" };
                            format!("{sign}{place} {value}")
                        }
                        JsonEdit::Unset { .. } => format!("-{place}"),
                    }
                }
            })
            .collect()
    }

    fn assert_nothing(plan: &TargetPlan) {
        assert_eq!(operations(plan), Vec::<String>::new());
        assert_eq!((plan.blockers.len(), plan.notes.len()), (0, 0));
    }

    fn blocked_by(plan: &TargetPlan) -> BlockerReason {
        assert_eq!(
            (plan.changes.len(), plan.blockers.len()),
            (0, 1),
            "{plan:?}"
        );
        plan.blockers[0].reason.clone()
    }

    fn kept(plan: &TargetPlan) -> Code {
        assert_eq!(
            (operations(plan).len(), plan.notes.len()),
            (0, 1),
            "{plan:?}"
        );
        assert!(plan.state.files.is_empty() && plan.blockers.is_empty());
        plan.notes[0].code
    }

    #[test]
    fn row_01_creates() {
        let plan = Case::default().wants("a", "x", "uno").plan();
        assert_eq!(operations(&plan), ["+x"]);
        assert_eq!(plan.changes[0].action, Action::Create);
        assert_eq!(
            plan.state.files[&path("x")],
            record("a", "uno", Origin::Created)
        );
    }

    #[test]
    fn row_02_adopts() {
        let plan = Case::default()
            .wants("a", "x", "uno")
            .sees("x", present("uno"))
            .plan();
        assert_nothing(&plan);
        assert_eq!(plan.changes[0].action, Action::Adopt);
        assert_eq!(plan.changes[0].adopted, [path("x").into()]);
        assert_eq!(
            plan.state.files[&path("x")],
            record("a", "uno", Origin::Adopted)
        );
    }

    #[test]
    fn row_03_reports_conflict() {
        let case = Case::default()
            .wants("a", "x", "uno")
            .sees("x", present("mío"));
        assert_eq!(blocked_by(&case.plan()), BlockerReason::Conflict);
    }

    #[test]
    fn row_04_restores() {
        for origin in [Origin::Created, Origin::Adopted] {
            let case = Case::default()
                .wants("a", "x", "uno")
                .knows("x", record("a", "uno", origin));
            let plan = case.plan();
            assert_eq!(operations(&plan), ["+x"]);
            assert_eq!(plan.changes[0].action, Action::Update);
            assert_eq!(
                plan.state.files[&path("x")],
                record("a", "uno", Origin::Created)
            );
        }
    }

    #[test]
    fn row_05_does_nothing() {
        for (origin, old, expected) in [
            (Origin::Created, "uno", Origin::Created),
            (Origin::Adopted, "uno", Origin::Adopted),
            (Origin::Created, "viejo", Origin::Adopted),
        ] {
            let known = record("a", old, origin);
            let case = Case::default().wants("a", "x", "uno").knows("x", known);
            let plan = case.sees("x", present("uno")).plan();
            assert_nothing(&plan);
            assert!(plan.changes.is_empty());
            assert_eq!(plan.state.files[&path("x")], record("a", "uno", expected));
        }
    }

    #[test]
    fn row_06_updates_and_keeps_origin() {
        for origin in [Origin::Created, Origin::Adopted] {
            let case = Case::default()
                .wants("a", "x", "dos")
                .knows("x", record("a", "uno", origin));
            let plan = case.sees("x", present("uno")).plan();
            assert_eq!(operations(&plan), ["~x"]);
            assert_eq!(plan.changes[0].operations[0].before(), Some(hash("uno")));
            assert_eq!(plan.state.files[&path("x")], record("a", "dos", origin));
        }
    }

    #[test]
    fn row_07_reports_drift() {
        let case = Case::default().wants("a", "x", "dos").created("x", "uno");
        let plan = case.sees("x", present("editado")).plan();
        assert_eq!(blocked_by(&plan), BlockerReason::Drift);
        assert_eq!(plan.blockers[0].diagnostic().code, DRIFT);
    }

    #[test]
    fn row_08_forgets() {
        let plan = Case::default().created("x", "uno").plan();
        assert_nothing(&plan);
        assert!(plan.state.files.is_empty() && plan.changes.is_empty());
    }

    #[test]
    fn row_09_deletes() {
        let plan = Case::default()
            .created("x", "uno")
            .sees("x", present("uno"))
            .plan();
        assert_eq!(operations(&plan), ["-x"]);
        assert_eq!(plan.changes[0].action, Action::Delete);
        assert!(plan.state.files.is_empty());
    }

    #[test]
    fn row_10_keeps_edited() {
        let case = Case::default().created("x", "uno");
        assert_eq!(
            kept(&case.sees("x", present("editado")).plan()),
            KEPT_EDITED
        );
    }

    #[test]
    fn row_11_keeps_adopted() {
        for found in ["uno", "editado"] {
            let case = Case::default()
                .adopted("x", "uno")
                .sees("x", present(found));
            assert_eq!(kept(&case.plan()), KEPT_ADOPTED);
        }
    }

    #[test]
    fn row_12_blocks() {
        let folder = BlockReason::IsFolder {
            files: BTreeSet::from([path("x/mío")]),
            folders: BTreeSet::from([path("x")]),
        };
        for reason in [
            BlockReason::Symlink(path("x")),
            folder,
            BlockReason::ParentIsFile(path("y")),
        ] {
            let blocked = Observation::Blocked(reason.clone());
            let new = Case::default()
                .wants("a", "x", "uno")
                .sees("x", blocked.clone());
            let known = Case::default().wants("a", "x", "uno").created("x", "uno");
            for case in [new, known.sees("x", blocked)] {
                let plan = case.plan();
                assert_eq!(blocked_by(&plan), BlockerReason::Blocked(reason.clone()));
                assert_eq!(plan.blockers[0].diagnostic().code, BLOCKED_PATH);
            }
        }
    }

    #[test]
    fn folder_with_something_else_is_never_replaced() {
        let folder = Observation::Blocked(BlockReason::IsFolder {
            files: BTreeSet::from([path("docs/a"), path("docs/mío")]),
            folders: BTreeSet::from([path("docs")]),
        });
        let mut case = Case::default()
            .wants("a", "docs", "dos")
            .created("docs/a", "uno");
        case.folders.insert(path("docs"));
        let case = case.sees("docs/a", present("uno")).sees("docs", folder);
        assert_eq!(case.plan().blockers.len(), 1);
    }

    #[test]
    fn leftover_temporaries_do_not_block() {
        let folder = Observation::Blocked(BlockReason::IsFolder {
            files: BTreeSet::from([path("docs/.hydor-0001.tmp")]),
            folders: BTreeSet::from([path("docs")]),
        });
        let mut case = Case::default()
            .wants("a", "docs", "dos")
            .sees("docs", folder);
        case.folders.insert(path("docs"));
        assert_eq!(case.plan().blockers.len(), 1);
        case.temps.push(path("docs/.hydor-0001.tmp"));
        assert_eq!(operations(&case.plan()), ["+docs"]);
    }

    #[test]
    fn row_14_forgets_blocked() {
        let link = Observation::Blocked(BlockReason::Symlink(path("x")));
        let plan = Case::default()
            .created("x/y", "uno")
            .sees("x/y", link)
            .plan();
        assert_eq!(kept(&plan), KEPT_BLOCKED);
    }

    #[test]
    fn forced_row_03() {
        let case = || {
            Case::default()
                .wants("a", "x", "uno")
                .sees("x", present("mío"))
        };
        let plan = case().forces(Some("x")).plan();
        assert_eq!(operations(&plan), ["~x"]);
        assert_eq!(plan.changes[0].operations[0].before(), Some(hash("mío")));
        assert_eq!(
            plan.state.files[&path("x")],
            record("a", "uno", Origin::Created)
        );
        assert_eq!(
            blocked_by(&case().forces(Some("y")).plan()),
            BlockerReason::Conflict
        );
        assert_eq!(
            blocked_by(&case().forces(None).plan()),
            BlockerReason::Conflict
        );
    }

    #[test]
    fn forced_row_07() {
        let case = || {
            let case = Case::default().wants("a", "x", "dos").created("x", "uno");
            case.sees("x", present("editado"))
        };
        for file in [None, Some("x")] {
            let plan = case().forces(file).plan();
            assert_eq!(operations(&plan), ["~x"]);
            assert_eq!(
                plan.changes[0].operations[0].before(),
                Some(hash("editado"))
            );
        }
        assert_eq!(
            blocked_by(&case().forces(Some("y")).plan()),
            BlockerReason::Drift
        );
    }

    #[test]
    fn forced_row_10() {
        let case = || {
            Case::default()
                .created("x", "uno")
                .sees("x", present("editado"))
        };
        for file in [None, Some("x")] {
            let plan = case().forces(file).plan();
            assert_eq!(operations(&plan), ["-x"]);
            assert_eq!(
                plan.changes[0].operations[0].before(),
                Some(hash("editado"))
            );
            assert!(plan.kept.is_empty() && plan.notes.is_empty());
        }
    }

    #[test]
    fn sync_force_keeps_adopted() {
        for file in [None, Some("x")] {
            let case = Case::default()
                .adopted("x", "uno")
                .sees("x", present("uno"));
            assert_eq!(kept(&case.forces(file).plan()), KEPT_ADOPTED);
        }
    }

    #[test]
    fn force_never_lifts_blocked_paths_or_other_case() {
        let link = Observation::Blocked(BlockReason::Symlink(path("x")));
        for found in [link, alias("X")] {
            let case = Case::default()
                .wants("a", "x", "uno")
                .sees("x", found.clone());
            let mut case = case.forces(Some("x"));
            case.force.managed = true;
            assert_eq!(case.plan().blockers.len(), 1, "{found:?}");
            let case = Case::default()
                .created("x", "uno")
                .sees("x", found.clone())
                .forces(None);
            assert_eq!(operations(&case.plan()), Vec::<String>::new(), "{found:?}");
        }
    }

    #[test]
    fn clean_keeps_the_record_of_what_it_keeps() {
        let link = Observation::Blocked(BlockReason::Symlink(path("s")));
        for (origin, found, reason) in [
            (Origin::Created, present("editado"), KeptReason::Edited),
            (Origin::Adopted, present("uno"), KeptReason::Adopted),
            (Origin::Created, link, KeptReason::Blocked),
        ] {
            let case = Case::default()
                .knows("s/x", record("a", "uno", origin))
                .cleans();
            let case = case.created("s/same", "dos").created("s/gone", "tres");
            let plan = case
                .sees("s/x", found)
                .sees("s/same", present("dos"))
                .plan();
            assert_eq!(operations(&plan), Vec::<String>::new());
            let files: Vec<&str> = plan
                .kept
                .iter()
                .map(|kept| kept.destination.path.as_str())
                .collect();
            assert_eq!(files, ["s/same", "s/x"]);
            assert!(plan.kept.iter().all(|kept| kept.reason == reason));
            let records: Vec<&str> = plan.state.files.keys().map(RelPath::as_str).collect();
            assert_eq!(records, ["s/same", "s/x"]);
        }
    }

    #[test]
    fn clean_force_deletes_everything_it_can() {
        let case = Case::default()
            .created("s/x", "uno")
            .adopted("s/y", "dos")
            .sees("s/x", present("editado"))
            .sees("s/y", present("dos"));
        let plan = case.cleans().forces(None).plan();
        assert_eq!(operations(&plan), ["-s/x", "-s/y"]);
        assert!(plan.kept.is_empty() && plan.state.files.is_empty());
    }

    #[test]
    fn kept_artifact_keeps_whole_resource() {
        let case = Case::default()
            .created("s/edited", "uno")
            .created("s/same", "dos")
            .sees("s/edited", present("editado"))
            .sees("s/same", present("dos"));
        let plan = case.plan();
        assert_eq!(kept(&plan), KEPT_EDITED);
        let message = &plan.notes[0].message;
        assert!(message.contains("p:skill/a"), "{message}");
    }

    #[test]
    fn dropped_file_of_a_wanted_resource_is_deleted_alone() {
        let case = Case::default()
            .wants("a", "s/main", "uno")
            .created("s/main", "uno")
            .created("s/edited", "x")
            .created("s/old", "dos")
            .sees("s/main", present("uno"))
            .sees("s/edited", present("editado"))
            .sees("s/old", present("dos"));
        let plan = case.plan();
        assert_eq!(operations(&plan), ["-s/old"]);
        assert_eq!(plan.changes[0].action, Action::Update);
        assert_eq!(plan.notes[0].code, KEPT_EDITED);
    }

    /// The disk has a file whose name only differs in case.
    fn alias(real: &str) -> Observation {
        alias_with(real, &[real], &[])
    }

    fn alias_with(real: &str, files: &[&str], folders: &[&str]) -> Observation {
        Observation::CaseAlias {
            real: path(real),
            files: files.iter().map(|file| path(file)).collect(),
            folders: folders.iter().map(|folder| path(folder)).collect(),
        }
    }

    #[test]
    fn renames_a_folder_only_if_all_of_it_disappears() {
        let found = |files: &[&str]| alias_with("Docs", files, &["Docs"]);
        let case = || {
            let case = Case::default().wants("a", "docs/b", "dos");
            case.created("Docs/a", "uno").sees("Docs/a", present("uno"))
        };
        let mut whole = case().sees("docs/b", found(&["Docs/a"]));
        whole.folders.insert(path("Docs"));
        assert_eq!(operations(&whole.plan()), ["-Docs/a", "+docs/b"]);
        let mut shared = case().sees("docs/b", found(&["Docs/a", "Docs/mine"]));
        shared.folders.insert(path("Docs"));
        let blocked = BlockerReason::OtherCase(path("Docs"));
        assert_eq!(shared.plan().blockers[0].reason, blocked);
        let foreign = case().sees("docs/b", found(&["Docs/a"]));
        assert_eq!(foreign.plan().blockers[0].reason, blocked);
    }

    #[test]
    fn asks_for_what_is_already_there() {
        let case = Case::default().wants("a", "x", "uno").created("x", "uno");
        let case = case.sees("x", present("uno"));
        assert_nothing(&case.plan());
        let plan = case.runs_something().plan();
        assert_eq!(plan.changes[0].action, Action::Approve);
        assert!(plan.changes[0].trust.is_some());
    }

    #[test]
    fn a_blocked_resource_does_not_only_need_an_approval() {
        let case = Case::default().wants("a", "x", "uno");
        let case = case.sees("x", present("mío")).runs_something();
        let plan = case.plan();
        assert_eq!((plan.changes.len(), plan.blockers.len()), (0, 1));
    }

    #[test]
    fn plan_hash_covers_what_is_approved() {
        let hash = |text| {
            let case = Case::default().wants("a", "x", text).runs_something();
            let targets = vec![case.sees("x", present(text)).plan()];
            Plan {
                targets,
                ..Plan::default()
            }
            .hash()
        };
        assert_eq!(hash("uno"), hash("uno"));
        assert_ne!(hash("uno"), hash("dos"));
    }

    /// One row for a key: what is wanted, registered and there, what is forced and the result.
    type KeyRow<'a> = (
        Option<&'static str>,
        Option<(&'a str, Origin)>,
        Option<&'a str>,
        Option<Option<&'a str>>,
        Result<(&'a [&'a str], Option<Origin>), Code>,
    );

    #[test]
    fn json_key_rows() {
        use Origin::{Adopted, Created};
        const KEY: &str = "s.json#/k/a";
        let rows: &[KeyRow<'_>] = &[
            (
                Some("D"),
                None,
                None,
                None,
                Ok((&["+s.json#/k/a \"D\""], Some(Created))),
            ),
            (Some("D"), None, Some("D"), None, Ok((&[], Some(Adopted)))),
            (Some("D"), None, Some("x"), None, Err(CONFLICT)),
            (Some("D"), None, Some("x"), Some(None), Err(CONFLICT)),
            (
                Some("D"),
                None,
                Some("x"),
                Some(Some(KEY)),
                Ok((&["~s.json#/k/a \"D\""], Some(Created))),
            ),
            (
                Some("D"),
                Some(("D", Created)),
                None,
                None,
                Ok((&["+s.json#/k/a \"D\""], Some(Created))),
            ),
            (
                Some("D"),
                Some(("D", Created)),
                Some("D"),
                None,
                Ok((&[], Some(Created))),
            ),
            (
                Some("D"),
                Some(("S", Created)),
                Some("D"),
                None,
                Ok((&[], Some(Adopted))),
            ),
            (
                Some("D"),
                Some(("S", Adopted)),
                Some("S"),
                None,
                Ok((&["~s.json#/k/a \"D\""], Some(Adopted))),
            ),
            (Some("D"), Some(("S", Created)), Some("x"), None, Err(DRIFT)),
            (
                Some("D"),
                Some(("S", Created)),
                Some("x"),
                Some(None),
                Ok((&["~s.json#/k/a \"D\""], Some(Created))),
            ),
            (None, Some(("S", Created)), None, None, Ok((&[], None))),
            (
                None,
                Some(("S", Created)),
                Some("S"),
                None,
                Ok((&["-s.json#/k/a"], None)),
            ),
            (
                None,
                Some(("S", Created)),
                Some("x"),
                None,
                Err(KEPT_EDITED),
            ),
            (
                None,
                Some(("S", Created)),
                Some("x"),
                Some(None),
                Ok((&["-s.json#/k/a"], None)),
            ),
            (
                None,
                Some(("S", Adopted)),
                Some("S"),
                None,
                Err(KEPT_ADOPTED),
            ),
        ];
        for (index, (wanted, known, found, force, expected)) in rows.iter().enumerate() {
            let mut case = Case::default().sees_entries(&[]);
            case.wanted_keys.extend(wanted.map(|text| ("a", "a", text)));
            case.known
                .json_keys
                .extend(known.map(|(text, origin)| JsonRecord {
                    file: path(SETTINGS),
                    pointer: JsonPointer::new(["k", "a"]),
                    hash: json::hash(&json!(text)),
                    resource: resource("a"),
                    origin,
                }));
            if let Some(Ok(file)) = case.observed.json.get_mut(&path(SETTINGS)) {
                let value = found.map(|text| (JsonPointer::new(["k", "a"]), json!(text)));
                file.keys.extend(value);
            }
            if let Some(force) = force {
                case = case.forces(*force);
            }
            let plan = case.plan();
            match expected {
                Ok((written, origin)) => {
                    assert_eq!(operations(&plan), *written, "row {index}");
                    let found = plan.state.json_keys.first().map(|key| key.origin);
                    assert_eq!(
                        (found, plan.blockers.len(), plan.kept.len()),
                        (*origin, 0, 0)
                    );
                }
                Err(code) => {
                    let blockers = plan
                        .blockers
                        .iter()
                        .map(|blocker| blocker.diagnostic().code);
                    let notes = plan.notes.iter().map(|note| note.code);
                    let codes: Vec<Code> = blockers.chain(notes).collect();
                    assert_eq!(
                        (codes, operations(&plan)),
                        (vec![*code], Vec::new()),
                        "row {index}"
                    );
                }
            }
        }
    }

    #[test]
    fn keys_of_a_file_that_cannot_be_used() {
        let link = Observation::Blocked(BlockReason::Symlink(path(SETTINGS)));
        let mut case = Case::default().sees(SETTINGS, link);
        case.wanted_keys.push(("a", "a", "D"));
        assert_eq!(case.plan().blockers[0].diagnostic().code, BLOCKED_PATH);
        let mut case = Case::default().sees(SETTINGS, present("json"));
        case.wanted_keys.extend([("a", "a", "D"), ("b", "b", "D")]);
        let invalid = InvalidJson {
            line: 1,
            column: 1,
            message: "roto".to_owned(),
        };
        case.observed.json.insert(path(SETTINGS), Err(invalid));
        let plan = whole(&case);
        assert_eq!(plan.targets[0].blockers.len(), 2);
        let explained = plan.explain_blockers();
        assert_eq!((explained.len(), explained[0].code), (1, INVALID_JSON));
    }

    fn known_key(owner: &str, text: &str, origin: Origin) -> JsonRecord {
        JsonRecord {
            file: path(SETTINGS),
            pointer: JsonPointer::new(["k", owner]),
            hash: json::hash(&json!(text)),
            resource: resource(owner),
            origin,
        }
    }

    /// Case where Hydor knows the key of `a` with the value `S`, which is there.
    fn with_key(origin: Origin) -> Case {
        let mut case = Case::default().sees_entries(&[]);
        case.known.json_keys.push(known_key("a", "S", origin));
        let file = case.observed.json.get_mut(&path(SETTINGS)).unwrap();
        let file = file.as_mut().unwrap();
        file.keys.insert(JsonPointer::new(["k", "a"]), json!("S"));
        case
    }

    #[test]
    fn a_key_with_a_comment_counts_as_edited() {
        let case = |wanted: Option<&'static str>| {
            let mut case = with_key(Origin::Created);
            case.wanted_keys.extend(wanted.map(|text| ("a", "a", text)));
            let file = case.observed.json.get_mut(&path(SETTINGS)).unwrap();
            let commented = &mut file.as_mut().unwrap().commented;
            commented.insert((JsonPointer::new(["k", "a"]), None));
            case
        };
        assert_nothing(&case(Some("S")).plan());
        assert_eq!(blocked_by(&case(Some("D")).plan()), BlockerReason::Drift);
        assert_eq!(kept(&case(None).plan()), KEPT_EDITED);
        let forced = case(Some("D")).forces(Some("s.json#/k/a")).plan();
        assert_eq!(operations(&forced), ["~s.json#/k/a \"D\""]);
        let forced = case(None).cleans().forces(None).plan();
        assert_eq!(operations(&forced), ["-s.json#/k/a"]);
    }

    #[test]
    fn forcing_replaces_an_entry_with_a_comment() {
        let case = || {
            let case = Case::default().sees_entries(&["mío", "S"]);
            let case = case.wants_entry("a", "x", "D");
            let mut case = case.knows_entry("a", "x", "S", Origin::Created);
            let file = case.observed.json.get_mut(&path(SETTINGS)).unwrap();
            let commented = &mut file.as_mut().unwrap().commented;
            commented.insert((JsonPointer::new(["x"]), Some(1)));
            case
        };
        let reason = blocked_by(&case().plan());
        assert!(matches!(reason, BlockerReason::EntryMissing(_)));
        let forced = case().forces(None).plan();
        assert_eq!(operations(&forced), ["~s.json#/x[1] \"D\""]);
    }

    #[test]
    fn cleaning_keeps_adopted_keys_unless_forced() {
        let plan = with_key(Origin::Adopted).cleans().plan();
        assert_eq!(
            (operations(&plan), plan.state.json_keys.len()),
            (Vec::new(), 1)
        );
        let forced = with_key(Origin::Adopted).cleans().forces(None).plan();
        assert_eq!(operations(&forced), ["-s.json#/k/a"]);
        assert!(forced.state.is_empty());
    }

    #[test]
    fn rows_13_and_14_apply_to_keys_that_nobody_wants() {
        let mut case = with_key(Origin::Created);
        let invalid = InvalidJson {
            line: 1,
            column: 1,
            message: "roto".to_owned(),
        };
        case.observed.json.insert(path(SETTINGS), Err(invalid));
        assert_eq!(case.plan().blockers[0].diagnostic().code, INVALID_JSON);
        let link = Observation::Blocked(BlockReason::Symlink(path(SETTINGS)));
        let case = with_key(Origin::Created).sees(SETTINGS, link);
        assert_eq!(kept(&case.plan()), KEPT_BLOCKED);
    }

    #[test]
    fn what_the_team_commits_counts_without_state() {
        let mut case = Case::default().sees_entries(&[]);
        case.wanted_keys.push(("a", "a", "D"));
        assert!(whole(&case).has_changes(false));
    }

    #[test]
    fn entries_are_added_changed_and_removed() {
        let case = || Case::default().sees_entries(&["mío", "S", "T"]);
        let known = |case: Case| {
            let case = case.knows_entry("a", "x", "S", Origin::Created);
            case.knows_entry("b", "x", "T", Origin::Created)
        };
        let plan = case().wants_entry("a", "x", "D").plan();
        assert_eq!(operations(&plan), ["+s.json#/x \"D\""]);
        assert_eq!(plan.changes[0].action, Action::Create);
        let plan = known(case().wants_entry("a", "x", "D")).plan();
        assert_eq!(operations(&plan), ["~s.json#/x[1] \"D\"", "-s.json#/x[2]"]);
        let actions: Vec<Action> = plan.changes.iter().map(|change| change.action).collect();
        assert_eq!(actions, [Action::Update, Action::Delete]);
        assert_eq!(plan.state.json_entries.len(), 1);
        assert_nothing(&known(case().wants_entry("a", "x", "S").wants_entry("b", "x", "T")).plan());
        let mut other = known(case().wants_entry("a", "x", "D"));
        let hash = |case: &Case| {
            Plan {
                targets: vec![case.plan()],
                ..Plan::default()
            }
            .hash()
        };
        let before = hash(&other);
        other = other.sees_entries(&["mío", "otra", "S", "T"]);
        assert_eq!(hash(&other), before);
    }

    #[test]
    fn entries_in_a_new_file_have_nothing_before() {
        let plan = Case::default().wants_entry("a", "x", "D").plan();
        assert_eq!(plan.changes[0].operations[0].before(), None);
        let whole = Plan {
            targets: vec![plan],
            ..Plan::default()
        };
        assert!(whole.has_changes(true) && !whole.has_changes(false));
    }

    #[test]
    fn event_change_moves_entry() {
        let case = Case::default()
            .sees_entries(&["S"])
            .wants_entry("a", "y", "S");
        let plan = case.knows_entry("a", "x", "S", Origin::Created).plan();
        assert_eq!(operations(&plan), ["-s.json#/x[0]", "+s.json#/y \"S\""]);
        assert_eq!(plan.changes[0].action, Action::Update);
    }

    #[test]
    fn row_a01_registers_as_adopted() {
        let plan = Case::default()
            .sees_entries(&["D"])
            .wants_entry("a", "x", "D")
            .plan();
        assert_eq!(plan.changes[0].action, Action::Adopt);
        assert_eq!(plan.state.json_entries[0].origin, Origin::Adopted);
        assert!(
            !Plan {
                targets: vec![plan],
                ..Plan::default()
            }
            .has_changes(true)
        );
    }

    #[test]
    fn row_a07_leaves_the_one_of_the_user() {
        let case = Case::default().sees_entries(&["D", "S"]);
        let case = case.wants_entry("a", "x", "D");
        let plan = case.knows_entry("a", "x", "S", Origin::Created).plan();
        assert_eq!(operations(&plan), ["-s.json#/x[1]"]);
        assert_eq!(plan.state.json_entries[0].origin, Origin::Adopted);
    }

    #[test]
    fn row_a08_blocks_unless_forced() {
        let case = || {
            let case = Case::default()
                .sees_entries(&["mío"])
                .wants_entry("a", "x", "D");
            case.knows_entry("a", "x", "D", Origin::Created)
        };
        let plan = case().plan();
        let expected = BlockerReason::EntryMissing("`\"mío\"`".to_owned());
        assert_eq!(blocked_by(&plan), expected);
        let found = plan.blockers[0].diagnostic();
        assert_eq!(found.code, ENTRY_MISSING);
        assert!(found.message.contains("\"mío\""), "{}", found.message);
        for force in [None, Some("s.json#/x")] {
            assert_eq!(
                operations(&case().forces(force).plan()),
                ["+s.json#/x \"D\""]
            );
        }
        assert_eq!(case().forces(Some("s.json#/y")).plan().blockers.len(), 1);
    }

    #[test]
    fn other_entries_are_shown_in_short() {
        let long = "x".repeat(10_000);
        let entries = [long.as_str(), "b", "c", "d", "e", "f", "g"];
        let case = Case::default().sees_entries(&entries);
        let plan = case.knows_entry("a", "x", "S", Origin::Created).plan();
        let message = &plan.notes[0].message;
        assert!(
            message.len() < 600 && message.contains("…") && message.contains("y 2 más"),
            "{message}"
        );
    }

    #[test]
    fn row_a10_keeps_the_whole_resource() {
        let case = || {
            let case = Case::default()
                .sees_entries(&["S"])
                .created("script", "uno");
            let case = case.sees("script", present("uno"));
            case.knows_entry("a", "x", "S", Origin::Adopted)
        };
        let plan = case().plan();
        assert_eq!((operations(&plan), kept(&plan)), (Vec::new(), KEPT_ADOPTED));
        assert_eq!(
            (
                plan.kept.len(),
                plan.state.json_entries.len(),
                plan.state.files.len()
            ),
            (2, 0, 0)
        );
        assert!(plan.notes[0].message.contains("sigue activo"));
        let plan = case().cleans().plan();
        assert_eq!(
            (plan.state.json_entries.len(), plan.state.files.len()),
            (1, 1)
        );
        let forced = case().cleans().forces(None).plan();
        assert_eq!(operations(&forced), ["-s.json#/x[0]", "-script"]);
        assert_eq!(kept(&case().forces(None).plan()), KEPT_ADOPTED);
    }

    #[test]
    fn row_a11_keeps_what_an_edited_entry_could_use() {
        let case = |entries| {
            let case = Case::default()
                .sees_entries(entries)
                .created("script", "uno");
            let case = case.sees("script", present("uno"));
            case.knows_entry("a", "x", "S", Origin::Created)
        };
        assert_eq!(operations(&case(&[]).plan()), ["-script"]);
        let plan = case(&["editada"]).plan();
        assert_eq!((operations(&plan), plan.kept.len()), (Vec::new(), 2));
        assert_eq!((plan.notes.len(), plan.notes[0].code), (1, ENTRY_MISSING));
        let forced = case(&["editada"]).cleans().forces(None).plan();
        assert_eq!(operations(&forced), ["-script"]);
        assert_eq!(
            (forced.notes.len(), forced.notes[0].code),
            (1, ENTRY_MISSING)
        );
        assert_eq!(forced.state.json_entries, []);
    }

    #[test]
    fn row_13_blocks_once_per_file() {
        let invalid = InvalidJson {
            line: 2,
            column: 3,
            message: "roto".to_owned(),
        };
        let case = Case::default()
            .wants_entry("a", "x", "D")
            .wants_entry("b", "y", "D");
        let mut case = case.knows_entry("c", "x", "S", Origin::Created);
        case.observed
            .json
            .insert(path(SETTINGS), Err(invalid.clone()));
        let case = case.sees(SETTINGS, present("json")).forces(None);
        let plan = whole(&case);
        let blockers = &plan.targets[0].blockers;
        let owners = blockers
            .iter()
            .map(|blocker| blocker.resource.name.as_str());
        assert_eq!(owners.collect::<Vec<_>>(), ["c", "a", "b"]);
        assert_eq!(blockers[0].reason, BlockerReason::InvalidJson(invalid));
        assert_eq!(plan.explain_blockers().len(), 1);
        let at = plan.explain_blockers()[0].location.clone().unwrap();
        assert_eq!((at.file.as_str(), at.line, at.column), (SETTINGS, 2, 3));
        assert_eq!(whole(&case.cleans()).explain_blockers().len(), 1);
    }

    #[test]
    fn rows_12_and_14_apply_to_json_files() {
        let link = || Observation::Blocked(BlockReason::Symlink(path(SETTINGS)));
        let case = Case::default()
            .wants_entry("a", "x", "D")
            .sees(SETTINGS, link());
        let plan = case.plan();
        assert_eq!(plan.blockers[0].diagnostic().code, BLOCKED_PATH);
        let case = Case::default().knows_entry("a", "x", "S", Origin::Created);
        assert_eq!(kept(&case.sees(SETTINGS, link()).plan()), KEPT_BLOCKED);
        let same = Case::default()
            .wants_entry("a", "x", "S")
            .sees(SETTINGS, link());
        let plan = same.knows_entry("a", "x", "S", Origin::Created).plan();
        assert_eq!((plan.blockers.len(), plan.kept.len()), (1, 0));
    }

    #[test]
    fn destinations_read_what_they_write() {
        for text in [
            "a/b.md",
            "s.json",
            "s.json#/hooks/Stop",
            "a#/b.md",
            "s.json#a",
        ] {
            assert_eq!(Destination::parse(text).unwrap().to_string(), text);
        }
        assert_eq!(Destination::parse("a#/b.md").unwrap().pointer, None);
        for text in ["", "../s.json#/a"] {
            assert!(Destination::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn renames_when_only_case_changes() {
        let alias = alias("Guide");
        let case = Case::default()
            .wants("a", "guide", "dos")
            .sees("guide", alias.clone());
        assert_eq!(
            blocked_by(&case.plan()),
            BlockerReason::OtherCase(path("Guide"))
        );
        let case = case.created("Guide", "uno").sees("Guide", present("uno"));
        assert_eq!(operations(&case.plan()), ["-Guide", "+guide"]);
    }

    #[test]
    fn file_becomes_folder() {
        let below = Observation::Blocked(BlockReason::ParentIsFile(path("docs")));
        let case = Case::default()
            .wants("a", "docs/a", "dos")
            .created("docs", "uno")
            .sees("docs", present("uno"))
            .sees("docs/a", below);
        assert_eq!(operations(&case.plan()), ["-docs", "+docs/a"]);
    }

    #[test]
    fn folder_becomes_file() {
        let folder = Observation::Blocked(BlockReason::IsFolder {
            files: BTreeSet::from([path("docs/a")]),
            folders: BTreeSet::from([path("docs")]),
        });
        let mut case = Case::default()
            .wants("a", "docs", "dos")
            .created("docs/a", "uno")
            .sees("docs/a", present("uno"))
            .sees("docs", folder);
        assert!(matches!(
            case.plan().blockers[0].reason,
            BlockerReason::Blocked(BlockReason::IsFolder { .. })
        ));
        case.folders.insert(path("docs"));
        assert_eq!(operations(&case.plan()), ["+docs", "-docs/a"]);
    }

    #[test]
    fn owner_moves_to_other_pack() {
        let same = Case::default().wants("b", "x", "uno").created("x", "uno");
        let plan = same.sees("x", present("uno")).plan();
        assert_nothing(&plan);
        assert_eq!(
            plan.state.files[&path("x")],
            record("b", "uno", Origin::Created)
        );

        let other = Case::default().wants("b", "x", "dos").created("x", "uno");
        let plan = other.sees("x", present("uno")).plan();
        assert_eq!(operations(&plan), ["~x"]);
        assert_eq!(
            plan.state.files[&path("x")],
            record("b", "dos", Origin::Created)
        );
    }

    #[test]
    fn joins_files_of_a_resource_in_one_change() {
        let case = Case::default()
            .wants("b", "b/1", "uno")
            .wants("a", "z", "tres")
            .wants("b", "b/2", "dos")
            .sees("b/1", present("uno"));
        let plan = case.plan();
        let summary = plan.changes.iter().map(|change| {
            (
                change.resource.name.as_str(),
                change.action,
                change.operations.len(),
            )
        });
        let summary: Vec<_> = summary.collect();
        assert_eq!(
            summary,
            [("a", Action::Create, 1), ("b", Action::Update, 1)]
        );
    }

    fn whole(case: &Case) -> Plan {
        Plan {
            targets: vec![case.plan()],
            ..Plan::default()
        }
    }

    #[test]
    fn hash_identifies_the_plan() {
        let create = || Case::default().wants("a", "x", "uno");
        let plan = whole(&create());
        assert_eq!(plan.hash(), whole(&create()).hash());
        let mut executable = plan.clone();
        for operation in &mut executable.targets[0].changes[0].operations {
            if let FileOp::Write { executable, .. } = operation {
                *executable = true;
            }
        }
        let others = [
            executable,
            whole(&Case::default().wants("a", "x", "dos")),
            whole(&Case::default().wants("a", "y", "uno")),
            whole(&create().sees("x", present("uno"))),
            whole(&create().sees("x", present("mío"))),
            whole(&create().created("x", "viejo").sees("x", present("viejo"))),
            whole(
                &Case::default()
                    .created("x", "uno")
                    .sees("x", present("uno")),
            ),
        ];
        let hashes: BTreeSet<ContentHash> = others.iter().map(Plan::hash).collect();
        assert_eq!(hashes.len(), others.len());
        assert!(!hashes.contains(&plan.hash()));
    }

    #[test]
    fn private_files_only_count_with_state() {
        let create = whole(&Case::default().wants("a", "x", "uno"));
        assert!(create.has_changes(true));
        assert!(!create.has_changes(false));
        let adopt = Case::default()
            .wants("a", "x", "uno")
            .sees("x", present("uno"));
        assert!(!whole(&adopt).has_changes(true));
        let delete = Case::default()
            .created("x", "uno")
            .sees("x", present("uno"));
        assert!(whole(&delete).has_changes(true));
    }
}
