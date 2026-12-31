//! `hydor status`: packs and situation of each resource.

use std::collections::BTreeMap;

use hydor_core::diagnostic::{Diagnostic, Diagnostics, Severity};
use hydor_core::git::CommitId;
use hydor_core::id::{Name, ResourceId};
use hydor_core::reconcile::{BlockerReason, Force, TargetPlan};

use super::project::{Project, Sources, latest_commit, prepare, read_manifest, system_git};
use super::{Exit, Outcome, Place};

/// Situation of a resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Situation {
    Applied,
    Pending,
    Drift,
    Conflict,
}

/// Situation of a project, and the versions that its packs could have.
#[derive(Debug)]
pub(crate) struct Report {
    pub(crate) project: Project,
    /// Newer commit of each pack that has one, if the user asked for it.
    pub(crate) updates: BTreeMap<Name, CommitId>,
}

/// Reads the situation of the project in a folder.
pub(crate) fn run(place: &Place, check_updates: bool) -> Outcome<Report> {
    let mut sources = Sources::default();
    let mut outcome = match read(place, check_updates, &mut sources) {
        Ok((report, notes)) => {
            let has_error = notes.iter().any(|note| note.severity == Severity::Error);
            let exit = if has_error {
                Exit::Failure
            } else {
                Exit::Success
            };
            Outcome::finished(report, notes, exit)
        }
        Err(diagnostics) => Outcome::failed(diagnostics),
    };
    outcome.sources = sources.texts(&outcome.diagnostics);
    outcome
}

fn read(
    place: &Place,
    check_updates: bool,
    sources: &mut Sources,
) -> Result<(Report, Vec<Diagnostic>), Diagnostics> {
    let manifest = read_manifest(place, sources)?;
    let packs = manifest.value.sources.clone();
    let project = prepare(place, manifest, &Force::default(), sources)?;
    let mut notes = project.notes;
    let project = project.value;
    let mut updates = BTreeMap::new();
    let git = system_git(place);
    for (name, source) in packs.iter().filter(|_| check_updates) {
        let current = project
            .packs
            .get(name)
            .and_then(|pack| pack.commit.as_ref());
        match latest_commit(place, &git, name, source) {
            Ok(Some(latest)) if Some(&latest) != current => {
                updates.insert(name.clone(), latest);
            }
            Ok(_) => {}
            Err(error) => notes.push(error),
        }
    }
    Ok((Report { project, updates }, notes))
}

/// Situation of one resource in every target.
pub(crate) fn situation(project: &Project, resource: &ResourceId) -> Situation {
    let plans = &project.plan.targets;
    let blockers = plans.iter().flat_map(|plan: &TargetPlan| &plan.blockers);
    let mut blockers = blockers
        .filter(|blocker| blocker.resource == *resource)
        .peekable();
    if blockers.peek().is_some() {
        let is_drift = |reason: &BlockerReason| {
            matches!(
                reason,
                BlockerReason::Drift | BlockerReason::EntryMissing(_)
            )
        };
        return if blockers.all(|blocker| is_drift(&blocker.reason)) {
            Situation::Drift
        } else {
            Situation::Conflict
        };
    }
    let mut changes = plans.iter().flat_map(|plan| &plan.changes);
    if changes.any(|change| change.resource == *resource) {
        Situation::Pending
    } else {
        Situation::Applied
    }
}
