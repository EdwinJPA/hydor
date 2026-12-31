//! Decides what to do by comparing what should exist, what Hydor registered and what exists.
//!
//! The rows are the ones of `docs/specs/lock-and-state.md`.

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostic::{Code, Diagnostic};
use crate::id::{ContentHash, FieldHasher, RelPath, ResourceId, TargetId};
use crate::state::{Origin, Record};
use crate::target::{Artifact, DesiredState, Visibility};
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
    PLAN_CHANGED,
];

/// What the disk holds at the destinations that matter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Observed {
    /// State of each destination.
    pub files: BTreeMap<RelPath, Observation>,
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
    pub destinations: BTreeSet<RelPath>,
}

impl Force {
    fn covers(&self, path: &RelPath) -> bool {
        self.managed || self.destinations.contains(path)
    }
}

/// What Hydor knows about a project before planning.
#[derive(Debug, Clone, Copy)]
pub struct Current<'a> {
    /// Files of the target that Hydor registered.
    pub records: &'a BTreeMap<RelPath, Record>,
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
    /// Files that nobody wants and that are not deleted.
    pub kept: Vec<Kept>,
    /// Explains what is kept.
    pub notes: Vec<Diagnostic>,
    /// What will be registered once everything is applied.
    pub records: BTreeMap<RelPath, Record>,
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
    /// Files that already hold the desired content.
    pub adopted: Vec<RelPath>,
    /// Approval that it needs first.
    pub trust: Option<TrustRequest>,
}

/// File that nobody wants and that is not deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// File.
    pub path: RelPath,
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
}

impl FileOp {
    /// Destination.
    pub fn path(&self) -> &RelPath {
        match self {
            Self::Write { path, .. } | Self::Delete { path, .. } => path,
        }
    }

    /// Content that the destination must have now, or nothing.
    pub fn before(&self) -> Option<ContentHash> {
        match self {
            Self::Write { before, .. } => *before,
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
    pub path: RelPath,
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
            records: BTreeMap::new(),
            approvals: Approvals::of(desired),
        },
        changes: BTreeMap::new(),
        deleted: current.temps.iter().cloned().collect(),
    };
    draft.release(desired);
    for artifact in desired.artifacts() {
        draft.want(artifact);
    }
    draft.finish(pending(desired, current.approvals))
}

/// What happens to a registered file that nobody wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    Gone,
    Delete(ContentHash),
    Keep(KeptReason),
}

#[derive(Default)]
struct Progress {
    operations: Vec<FileOp>,
    adopted: Vec<RelPath>,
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

impl Draft<'_> {
    /// Rows 8 to 11 and 14: what is registered and no longer wanted.
    fn release(&mut self, desired: &DesiredState) {
        let wanted_paths: BTreeSet<&RelPath> = desired
            .artifacts()
            .iter()
            .map(|artifact| &artifact.path)
            .collect();
        let wanted_resources: BTreeSet<&ResourceId> = desired
            .artifacts()
            .iter()
            .map(|artifact| &artifact.resource)
            .collect();
        let mut released: BTreeMap<&ResourceId, Vec<(&RelPath, Fate)>> = BTreeMap::new();
        for (path, record) in self.current.records {
            if !wanted_paths.contains(path) {
                let fate = self.fate(path, record);
                released
                    .entry(&record.resource)
                    .or_default()
                    .push((path, fate));
            }
        }
        for (resource, files) in released {
            let reasons = files.iter().filter_map(|(_, fate)| match fate {
                Fate::Keep(reason) => Some(*reason),
                Fate::Gone | Fate::Delete(_) => None,
            });
            let kept = reasons.max();
            let keeps_all = kept.is_some() && !wanted_resources.contains(resource);
            for (path, fate) in &files {
                if let Fate::Delete(before) = *fate
                    && !keeps_all
                {
                    self.deleted.insert((*path).clone());
                    let progress = self.changes.entry(resource.clone()).or_default();
                    progress.operations.push(FileOp::Delete {
                        path: (*path).clone(),
                        before,
                    });
                }
            }
            if let Some(reason) = kept {
                let is_kept = |fate: &Fate| match fate {
                    Fate::Gone => false,
                    Fate::Delete(_) => keeps_all,
                    Fate::Keep(_) => true,
                };
                let paths = files.iter().filter(|(_, fate)| is_kept(fate));
                let paths: Vec<&RelPath> = paths.map(|(path, _)| *path).collect();
                self.keep(resource, reason, &paths);
            }
        }
    }

    fn fate(&self, path: &RelPath, record: &Record) -> Fate {
        let force = self.current.force;
        match (self.current.observed.at(path), record.origin) {
            (Observation::Absent, _) => Fate::Gone,
            (Observation::Blocked(_) | Observation::CaseAlias { .. }, _) => {
                Fate::Keep(KeptReason::Blocked)
            }
            (Observation::Present(hash), Origin::Adopted) => match self.current.mode {
                Mode::Clean if force.managed => Fate::Delete(*hash),
                Mode::Clean | Mode::Sync => Fate::Keep(KeptReason::Adopted),
            },
            (Observation::Present(hash), Origin::Created) => {
                if *hash == record.hash || force.covers(path) {
                    Fate::Delete(*hash)
                } else {
                    Fate::Keep(KeptReason::Edited)
                }
            }
        }
    }

    fn keep(&mut self, resource: &ResourceId, reason: KeptReason, paths: &[&RelPath]) {
        self.plan
            .notes
            .push(kept_note(resource, reason, paths, self.current.mode));
        for path in paths {
            self.plan.kept.push(Kept {
                path: (*path).clone(),
                resource: resource.clone(),
                reason,
            });
            if self.current.mode == Mode::Clean
                && let Some(record) = self.current.records.get(*path)
            {
                self.plan.records.insert((*path).clone(), record.clone());
            }
        }
    }

    /// Rows 1 to 7 and 12: what is wanted.
    fn want(&mut self, artifact: &Artifact) {
        let path = &artifact.path;
        let hash = ContentHash::of(&artifact.bytes);
        let record = self.current.records.get(path);
        let progress = self.changes.entry(artifact.resource.clone()).or_default();
        progress.is_wanted = true;
        progress.is_known |= record.is_some();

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
        let origin = record.map_or(Origin::Created, |record| record.origin);
        let (before, origin) = match (record, found) {
            (_, Observation::Absent) => (Some(None), Origin::Created),
            (None, Observation::Present(found)) if *found == hash => {
                progress.adopted.push(path.clone());
                (None, Origin::Adopted)
            }
            (Some(record), Observation::Present(found)) if *found == hash => {
                let is_ours = record.hash == hash;
                (None, if is_ours { origin } else { Origin::Adopted })
            }
            (Some(record), Observation::Present(found))
                if *found == record.hash || self.current.force.covers(path) =>
            {
                (Some(Some(*found)), origin)
            }
            (None, Observation::Present(found))
                if self.current.force.destinations.contains(path) =>
            {
                (Some(Some(*found)), Origin::Created)
            }
            (record, found) => {
                progress.is_blocked = true;
                self.plan.blockers.push(Blocker {
                    resource: artifact.resource.clone(),
                    path: path.clone(),
                    reason: match found {
                        Observation::Blocked(reason) => BlockerReason::Blocked(reason.clone()),
                        Observation::CaseAlias { real, .. } => {
                            BlockerReason::OtherCase(real.clone())
                        }
                        _ if record.is_some() => BlockerReason::Drift,
                        _ => BlockerReason::Conflict,
                    },
                });
                return;
            }
        };
        if let Some(before) = before {
            progress.operations.push(FileOp::Write {
                path: path.clone(),
                bytes: artifact.bytes.clone(),
                executable: artifact.executable,
                visibility: artifact.visibility,
                before,
            });
        }
        let record = Record {
            hash,
            resource: artifact.resource.clone(),
            origin,
        };
        self.plan.records.insert(path.clone(), record);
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

fn kept_note(
    resource: &ResourceId,
    reason: KeptReason,
    paths: &[&RelPath],
    mode: Mode,
) -> Diagnostic {
    let (code, why) = match reason {
        KeptReason::Adopted => (KEPT_ADOPTED, "ya existía antes de Hydor"),
        KeptReason::Blocked => (KEPT_BLOCKED, "no se puede borrar sin riesgo"),
        KeptReason::Edited => (KEPT_EDITED, "alguien lo editó"),
    };
    let paths: Vec<String> = paths.iter().map(|path| format!("`{path}`")).collect();
    let paths = paths.join(", ");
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
    Diagnostic::warning(code, message, help).with_resource(resource.clone())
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
                    let before = operation.before();
                    let after = match operation {
                        FileOp::Write {
                            bytes, executable, ..
                        } => format!("{} {executable}", ContentHash::of(bytes)),
                        FileOp::Delete { .. } => "nothing".to_owned(),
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
                field(format!("block {} {code}", blocker.path));
            }
        }
        hasher.finish()
    }

    /// Whether applying it would change something. In a project without state, what each machine
    /// generates for itself does not count.
    pub fn has_changes(&self, has_state: bool) -> bool {
        let changes = self.targets.iter().flat_map(|plan| &plan.changes);
        let mut operations = changes.flat_map(|change| &change.operations);
        operations.any(|operation| match operation {
            FileOp::Write { visibility, .. } => has_state || *visibility == Visibility::Shared,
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

    /// Whether something stops it.
    pub fn is_blocked(&self) -> bool {
        self.targets.iter().any(|plan| !plan.blockers.is_empty())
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
                format!(
                    "para usar la versión del pack: `hydor sync --force={path}`; para conservar la tuya, quita el recurso del pack"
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
                    "para usar la versión del pack: `hydor sync --force={path}`; para conservar la tuya, quita el recurso del pack"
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
        };
        found.with_resource(self.resource.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Location;
    use crate::id::{Name, ResourceKind};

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
    #[derive(Default)]
    struct Case {
        desired: Vec<(&'static str, &'static str, &'static str)>,
        records: BTreeMap<RelPath, Record>,
        folders: BTreeSet<RelPath>,
        temps: Vec<RelPath>,
        observed: Observed,
        mode: Mode,
        force: Force,
    }

    impl Case {
        fn wants(mut self, owner: &'static str, file: &'static str, text: &'static str) -> Self {
            self.desired.push((owner, file, text));
            self
        }

        fn knows(mut self, file: &str, record: Record) -> Self {
            self.records.insert(path(file), record);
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

        fn cleans(mut self) -> Self {
            self.mode = Mode::Clean;
            self
        }

        fn forces(mut self, file: Option<&str>) -> Self {
            self.force.managed = file.is_none();
            self.force.destinations.extend(file.map(path));
            self
        }

        fn plan(&self) -> TargetPlan {
            let artifacts = self.desired.iter().map(|(owner, file, text)| Artifact {
                resource: resource(owner),
                visibility: Visibility::Private,
                path: path(file),
                source: Location::start(*file),
                bytes: text.as_bytes().to_vec(),
                executable: false,
            });
            let desired = DesiredState::new("loose", artifacts.collect(), BTreeMap::new());
            let current = Current {
                records: &self.records,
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
        assert!(plan.records.is_empty() && plan.blockers.is_empty());
        plan.notes[0].code
    }

    #[test]
    fn row_01_creates() {
        let plan = Case::default().wants("a", "x", "uno").plan();
        assert_eq!(operations(&plan), ["+x"]);
        assert_eq!(plan.changes[0].action, Action::Create);
        assert_eq!(
            plan.records[&path("x")],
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
        assert_eq!(plan.changes[0].adopted, [path("x")]);
        assert_eq!(
            plan.records[&path("x")],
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
                plan.records[&path("x")],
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
            assert_eq!(plan.records[&path("x")], record("a", "uno", expected));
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
            assert_eq!(plan.records[&path("x")], record("a", "dos", origin));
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
        assert!(plan.records.is_empty() && plan.changes.is_empty());
    }

    #[test]
    fn row_09_deletes() {
        let plan = Case::default()
            .created("x", "uno")
            .sees("x", present("uno"))
            .plan();
        assert_eq!(operations(&plan), ["-x"]);
        assert_eq!(plan.changes[0].action, Action::Delete);
        assert!(plan.records.is_empty());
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
            plan.records[&path("x")],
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
            let files: Vec<&str> = plan.kept.iter().map(|kept| kept.path.as_str()).collect();
            assert_eq!(files, ["s/same", "s/x"]);
            assert!(plan.kept.iter().all(|kept| kept.reason == reason));
            let records: Vec<&str> = plan.records.keys().map(RelPath::as_str).collect();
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
        assert!(plan.kept.is_empty() && plan.records.is_empty());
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
            plan.records[&path("x")],
            record("b", "uno", Origin::Created)
        );

        let other = Case::default().wants("b", "x", "dos").created("x", "uno");
        let plan = other.sees("x", present("uno")).plan();
        assert_eq!(operations(&plan), ["~x"]);
        assert_eq!(
            plan.records[&path("x")],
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
