//! `hydor plan`: what would change, without writing anything.

use std::collections::BTreeMap;
use std::path::Path;

use hydor_core::diagnostic::Checked;
use hydor_core::id::RelPath;
use hydor_core::reconcile::Force;
use hydor_fs::store::read;

use super::project::{Project, Sources, prepare, read_manifest};
use super::{Exit, Outcome, Place};

/// A plan and, if the user asked for it, what it would replace.
#[derive(Debug)]
pub(crate) struct Report {
    pub(crate) project: Project,
    pub(crate) replaced: Option<Replaced>,
}

/// Content that the disk has now at the destinations of a plan.
pub(crate) type Replaced = BTreeMap<RelPath, Vec<u8>>;

/// Plans the project in a folder.
pub(crate) fn run(place: &Place, check: bool, diff: bool) -> Outcome<Report> {
    let mut sources = Sources::default();
    let project = read_manifest(&place.root, &mut sources)
        .and_then(|manifest| prepare(place, manifest, &Force::default(), &mut sources));
    let mut outcome = match project {
        Ok(Checked { value, notes }) => {
            let blockers = value.blockers();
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
    let changes = project.plan.targets.iter().flat_map(|plan| &plan.changes);
    let operations = changes.flat_map(|change| &change.operations);
    let existing = operations.filter(|operation| operation.before().is_some());
    let contents = existing.filter_map(|operation| {
        let path = operation.path();
        let bytes = read(root, path.as_str()).ok().flatten()?;
        Some((path.clone(), bytes))
    });
    contents.collect()
}
