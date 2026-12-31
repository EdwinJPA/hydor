//! `hydor plan`: what would change, without writing anything.

use std::collections::BTreeMap;
use std::path::Path;

use hydor_core::diagnostic::Checked;
use hydor_core::id::RelPath;
use hydor_core::json::{JsonEdit, JsonFile};
use hydor_core::reconcile::{FileOp, Force, Observation, Observed};
use hydor_fs::observe::observe_json;
use hydor_fs::store::read;
use serde_json::Value;

use super::project::{Project, Sources, prepare, read_manifest};
use super::{Exit, Outcome, Place};

/// A plan and, if the user asked for it, what it would replace.
#[derive(Debug)]
pub(crate) struct Report {
    pub(crate) project: Project,
    pub(crate) replaced: Option<Replaced>,
}

/// Content that the disk has now at the destinations of a plan.
#[derive(Debug, Default)]
pub(crate) struct Replaced {
    /// Whole files.
    pub(crate) files: BTreeMap<RelPath, Vec<u8>>,
    /// Content of the JSON files that the user also edits.
    json: BTreeMap<RelPath, JsonFile>,
}

impl Replaced {
    /// Key or entry before and after an edit, as JSON.
    pub(crate) fn entry(&self, operation: &FileOp) -> (Option<String>, Option<String>) {
        let FileOp::EditJson {
            path,
            pointer,
            edit,
            ..
        } = operation
        else {
            return (None, None);
        };
        let shown = |value: &Value| format!("{value:#}\n");
        let file = self.json.get(path);
        let old = |index: usize| file?.entries(pointer).get(index).map(shown);
        match edit {
            JsonEdit::Insert(value) => (None, Some(shown(value))),
            JsonEdit::Replace { index, value, .. } => (old(*index), Some(shown(value))),
            JsonEdit::Remove { index, .. } => (old(*index), None),
            JsonEdit::Set { value, .. } => {
                let old = file.and_then(|file| file.keys.get(pointer));
                (old.map(shown), Some(shown(value)))
            }
            JsonEdit::Unset { .. } => {
                let old = file.and_then(|file| file.keys.get(pointer));
                (old.map(shown), None)
            }
        }
    }
}

/// Plans the project in a folder.
pub(crate) fn run(place: &Place, check: bool, diff: bool) -> Outcome<Report> {
    let mut sources = Sources::default();
    let project = read_manifest(&place.root, &mut sources)
        .and_then(|manifest| prepare(place, manifest, &Force::default(), &mut sources));
    let mut outcome = match project {
        Ok(Checked { value, notes }) => {
            let blockers = value.plan.explain_blockers();
            let exit = if !blockers.is_empty() {
                Exit::Blocked
            } else if check && value.has_changes() {
                Exit::Changes
            } else {
                Exit::Success
            };
            let diagnostics = notes.into_iter().chain(blockers).collect();
            let replaced = diff.then(|| read_replaced(&place.root, &value));
            let report = Report {
                project: value,
                replaced,
            };
            Outcome::finished(report, diagnostics, exit)
        }
        Err(diagnostics) => Outcome::failed(diagnostics),
    };
    outcome.sources = sources.texts(&outcome.diagnostics);
    outcome
}

/// One that cannot be read anymore counts as absent: a plan writes nothing.
fn read_replaced(root: &Path, project: &Project) -> Replaced {
    let mut replaced = Replaced::default();
    let mut observed = Observed::default();
    let mut places = Vec::new();
    let changes = project.plan.targets.iter().flat_map(|plan| &plan.changes);
    for operation in changes.flat_map(|change| &change.operations) {
        let path = operation.path();
        if let FileOp::EditJson { .. } = operation {
            places.extend(operation.place().map(|place| (path, place)));
            let hash = operation.before().map(Observation::Present);
            observed.files.extend(hash.map(|hash| (path.clone(), hash)));
        } else if operation.before().is_some()
            && let Ok(Some(bytes)) = read(root, path.as_str())
        {
            replaced.files.insert(path.clone(), bytes);
        }
    }
    if observe_json(root, &mut observed, places).is_ok() {
        let files = observed.json.into_iter();
        replaced.json = files
            .filter_map(|(path, file)| Some((path, file.ok()?)))
            .collect();
    }
    replaced
}
