//! Results as JSON: the stable contract with other tools.

use std::io;

use hydor_core::blocks::{BlockEdit, lines_of};
use hydor_core::diagnostic::{Diagnostic, Severity};
use hydor_core::id::{ResourceId, is_invisible};
use hydor_core::json::JsonEdit;
use hydor_core::reconcile::{
    Action, Blocker, Change, Destination, FileOp, KeptReason, Plan, TargetPlan,
};
use hydor_core::target::GrantKind;
use hydor_core::trust::{TrustReason, TrustRequest};
use serde::Serialize;

use crate::app::Outcome;
use crate::app::add;
use crate::app::plan::{self, Replaced};
use crate::app::project::{MANIFEST_FILE, Project};
use crate::app::status::{self, Situation, situation};
use crate::app::sync::Report;
use crate::app::update;
use crate::ui::diff::as_text;

#[derive(Serialize)]
struct Envelope<'a, T> {
    schema_version: u32,
    hydor_version: &'static str,
    command: Option<&'a str>,
    ok: bool,
    data: Option<T>,
    diagnostics: Vec<DiagnosticView<'a>>,
}

#[derive(Serialize)]
struct DiagnosticView<'a> {
    severity: &'static str,
    code: &'static str,
    message: &'a str,
    help: Option<&'a str>,
    resource: Option<String>,
    location: Option<LocationView<'a>>,
}

#[derive(Serialize)]
struct LocationView<'a> {
    file: &'a str,
    line: u32,
    column: u32,
}

#[derive(Serialize)]
pub(crate) struct PlanView {
    plan_hash: String,
    lock_changed: bool,
    summary: Summary,
    targets: Vec<TargetView>,
    blocks: Vec<BlockView>,
}

#[derive(Serialize)]
struct BlockView {
    action: &'static str,
    path: &'static str,
    lines: Vec<String>,
}

#[derive(Serialize, Default)]
struct Summary {
    create: usize,
    update: usize,
    delete: usize,
    adopt: usize,
    requires_trust: usize,
    blocked: usize,
}

#[derive(Serialize)]
struct TargetView {
    target: &'static str,
    mode: String,
    changes: Vec<ChangeView>,
    blockers: Vec<BlockerView>,
}

#[derive(Serialize)]
struct ChangeView {
    action: &'static str,
    resource: String,
    resource_kind: &'static str,
    resource_name: String,
    pack: String,
    description: Option<String>,
    trust: Option<TrustView>,
    operations: Vec<OperationView>,
}

#[derive(Serialize)]
struct TrustView {
    reason: &'static str,
    grants: Vec<GrantView>,
}

#[derive(Serialize)]
struct GrantView {
    kind: &'static str,
    detail: String,
    context: Option<String>,
}

#[derive(Serialize)]
struct OperationView {
    op: &'static str,
    path: String,
    pointer: Option<String>,
    #[serde(flatten)]
    diff: Option<DiffView>,
}

#[derive(Serialize)]
struct DiffView {
    before: Option<String>,
    after: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct CleanView {
    removed: Vec<OperationView>,
    kept: Vec<KeptView>,
    blocks: Vec<BlockView>,
}

#[derive(Serialize)]
struct KeptView {
    path: String,
    pointer: Option<String>,
    reason: &'static str,
}

#[derive(Serialize)]
struct BlockerView {
    code: &'static str,
    resource: String,
    path: String,
    pointer: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct SyncView {
    #[serde(flatten)]
    plan: PlanView,
    applied: bool,
    failed_at: Option<usize>,
}

#[derive(Serialize)]
pub(crate) struct StatusView {
    profile: Option<String>,
    packs: Vec<PackView>,
    resources: Vec<ResourceView>,
}

#[derive(Serialize)]
struct PackView {
    name: String,
    source: String,
    version: Option<String>,
    kind: Option<String>,
    description: Option<String>,
    commit: Option<String>,
    update_available: Option<String>,
}

#[derive(Serialize)]
struct ResourceView {
    id: String,
    kind: &'static str,
    name: String,
    pack: String,
    description: Option<String>,
    included: bool,
    status: &'static str,
}

/// Document with the result of a command.
pub(crate) fn envelope<T, V: Serialize>(
    command: Option<&str>,
    outcome: &Outcome<T>,
    data: Option<V>,
) -> io::Result<String> {
    let envelope = Envelope {
        schema_version: 1,
        hydor_version: env!("CARGO_PKG_VERSION"),
        command,
        ok: outcome.exit.is_ok(),
        data,
        diagnostics: outcome.diagnostics.iter().map(diagnostic_view).collect(),
    };
    let text = serde_json::to_string_pretty(&envelope)?;
    Ok(escape_hidden(&text) + "\n")
}

/// Escapes what a terminal would hide. It only appears inside strings, where both forms are equal.
fn escape_hidden(json: &str) -> String {
    let mut text = String::with_capacity(json.len());
    for character in json.chars() {
        if is_invisible(character) || (character.is_control() && character != '\n') {
            let mut units = [0; 2];
            for unit in character.encode_utf16(&mut units) {
                text.push_str(&format!("\\u{unit:04x}"));
            }
        } else {
            text.push(character);
        }
    }
    text
}

fn diagnostic_view(found: &Diagnostic) -> DiagnosticView<'_> {
    DiagnosticView {
        severity: match found.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        },
        code: found.code.as_str(),
        message: &found.message,
        help: found.help.as_deref(),
        resource: found.resource.as_ref().map(ToString::to_string),
        location: found.location.as_ref().map(|location| LocationView {
            file: &location.file,
            line: location.line,
            column: location.column,
        }),
    }
}

/// Result of `hydor plan`.
pub(crate) fn plan(report: &plan::Report) -> PlanView {
    plan_view(&report.project, report.replaced.as_ref())
}

fn plan_view(project: &Project, replaced: Option<&Replaced>) -> PlanView {
    let mut summary = Summary {
        blocked: project.plan.blocks.blockers.len(),
        ..Summary::default()
    };
    for plan in &project.plan.targets {
        summary.blocked += plan.blockers.len();
        for change in &plan.changes {
            match change.action {
                Action::Create => summary.create += 1,
                Action::Update => summary.update += 1,
                Action::Delete => summary.delete += 1,
                Action::Adopt => summary.adopt += 1,
                Action::Approve => {}
            }
            summary.requires_trust += usize::from(change.trust.is_some());
        }
    }
    let targets = project.plan.targets.iter();
    PlanView {
        plan_hash: project.plan.hash().to_string(),
        lock_changed: project.lock_changed,
        summary,
        targets: targets
            .map(|plan| target_view(plan, project, replaced))
            .collect(),
        blocks: block_views(&project.plan),
    }
}

fn block_views(plan: &Plan) -> Vec<BlockView> {
    let edits = plan.blocks.edits.iter().map(|edit| BlockView {
        action: block_action(edit),
        path: edit.block.file.as_str(),
        lines: edit.block.lines.iter().cloned().collect(),
    });
    edits.collect()
}

/// What happens to a block.
pub(super) fn block_action(edit: &BlockEdit) -> &'static str {
    if edit.after.record.is_none() {
        "delete"
    } else if edit
        .before
        .as_deref()
        .and_then(|text| lines_of(text, &edit.block.id))
        .is_none()
    {
        "create"
    } else {
        "update"
    }
}

fn target_view(plan: &TargetPlan, project: &Project, replaced: Option<&Replaced>) -> TargetView {
    let changes = plan.changes.iter();
    TargetView {
        target: plan.target.as_str(),
        mode: plan.mode.clone(),
        changes: changes
            .map(|change| change_view(change, project, replaced))
            .collect(),
        blockers: plan.blockers.iter().map(blocker_view).collect(),
    }
}

fn change_view(change: &Change, project: &Project, replaced: Option<&Replaced>) -> ChangeView {
    let operations = change.operations.iter();
    ChangeView {
        action: match change.action {
            Action::Create => "create",
            Action::Update => "update",
            Action::Delete => "delete",
            Action::Adopt => "adopt",
            Action::Approve => "approve",
        },
        resource: change.resource.to_string(),
        resource_kind: change.resource.kind.as_str(),
        resource_name: change.resource.name.to_string(),
        pack: change.resource.pack.to_string(),
        description: project.resources.get(&change.resource).cloned().flatten(),
        trust: change.trust.as_ref().map(trust_view),
        operations: operations
            .map(|operation| operation_view(operation, replaced))
            .collect(),
    }
}

fn trust_view(request: &TrustRequest) -> TrustView {
    let grants = request.grants.iter().map(|grant| GrantView {
        kind: match grant.kind {
            GrantKind::RunsCommand => "runs_command",
            GrantKind::WidensPermissions => "widens_permissions",
            GrantKind::UnknownField => "unknown_field",
        },
        detail: grant.detail.clone(),
        context: grant.context.clone(),
    });
    TrustView {
        reason: match request.reason {
            TrustReason::New => "new",
            TrustReason::Changed => "changed",
        },
        grants: grants.collect(),
    }
}

fn operation_view(operation: &FileOp, replaced: Option<&Replaced>) -> OperationView {
    let text = |bytes: &Vec<u8>| as_text(bytes).map(str::to_owned);
    let diff = replaced.map(|replaced| match operation {
        FileOp::Write { path, bytes, .. } => DiffView {
            before: replaced.files.get(path).and_then(text),
            after: text(bytes),
        },
        FileOp::Delete { path, .. } => DiffView {
            before: replaced.files.get(path).and_then(text),
            after: None,
        },
        FileOp::EditJson { .. } => {
            let (before, after) = replaced.entry(operation);
            DiffView { before, after }
        }
    });
    let destination = operation.destination();
    OperationView {
        op: match operation {
            FileOp::Write { .. } => "write",
            FileOp::Delete { .. } => "delete",
            FileOp::EditJson {
                edit: JsonEdit::Remove { .. } | JsonEdit::Unset { .. },
                ..
            } => "remove_json",
            FileOp::EditJson { .. } => "merge_json",
        },
        path: destination.path.to_string(),
        pointer: destination.pointer.map(|pointer| pointer.to_string()),
        diff,
    }
}

/// Result of `hydor clean`.
pub(crate) fn clean(plan: &Plan) -> CleanView {
    let changes = plan.targets.iter().flat_map(|plan| &plan.changes);
    let operations = changes.flat_map(|change| &change.operations);
    let kept = plan.targets.iter().flat_map(|plan| &plan.kept);
    let kept = kept.map(|kept| KeptView {
        path: kept.destination.path.to_string(),
        pointer: pointer(&kept.destination),
        reason: match kept.reason {
            KeptReason::Edited | KeptReason::Missing => "edited",
            KeptReason::Adopted => "adopted",
            KeptReason::Blocked => "blocked",
        },
    });
    CleanView {
        removed: operations
            .map(|operation| operation_view(operation, None))
            .collect(),
        kept: kept.collect(),
        blocks: block_views(plan),
    }
}

fn blocker_view(blocker: &Blocker) -> BlockerView {
    BlockerView {
        code: blocker.diagnostic().code.as_str(),
        resource: blocker.resource.to_string(),
        path: blocker.destination.path.to_string(),
        pointer: pointer(&blocker.destination),
    }
}

fn pointer(destination: &Destination) -> Option<String> {
    destination.pointer.as_ref().map(ToString::to_string)
}

/// Result of `hydor sync`.
pub(crate) fn sync(report: &Report) -> SyncView {
    SyncView {
        plan: plan_view(&report.project, None),
        applied: report.applied,
        failed_at: report.failed_at,
    }
}

#[derive(Serialize)]
pub(crate) struct InitView {
    path: &'static str,
}

/// Result of `hydor init`.
pub(crate) fn init() -> InitView {
    InitView {
        path: MANIFEST_FILE,
    }
}

#[derive(Serialize)]
pub(crate) struct AddView {
    name: String,
    source: String,
    commit: Option<String>,
    resources: Vec<String>,
}

/// Result of `hydor add`.
pub(crate) fn add(report: &add::Report) -> AddView {
    AddView {
        name: report.name.to_string(),
        source: report.source.clone(),
        commit: report.commit.as_ref().map(ToString::to_string),
        resources: report.resources.iter().map(ToString::to_string).collect(),
    }
}

#[derive(Serialize)]
pub(crate) struct UpdateView {
    lock_changed: bool,
    packs: Vec<UpdatedView>,
}

#[derive(Serialize)]
struct UpdatedView {
    name: String,
    source: String,
    commit_before: Option<String>,
    commit_after: Option<String>,
    has_changes: bool,
}

/// Result of `hydor update`.
pub(crate) fn update(report: &update::Report) -> UpdateView {
    let packs = report.packs.iter().map(|pack| UpdatedView {
        name: pack.name.to_string(),
        source: pack.source.clone(),
        commit_before: pack.before.as_ref().map(ToString::to_string),
        commit_after: pack.after.as_ref().map(ToString::to_string),
        has_changes: pack.has_changes,
    });
    UpdateView {
        lock_changed: report.lock_changed,
        packs: packs.collect(),
    }
}

/// Status of a resource that the profile leaves out.
const NOT_INCLUDED: &str = "not_included";

/// Result of `hydor status`.
pub(crate) fn status(report: &status::Report) -> StatusView {
    let project = &report.project;
    let packs = project.packs.iter().map(|(name, pack)| PackView {
        name: name.to_string(),
        source: pack.source.clone(),
        version: pack.info.version.clone(),
        kind: pack.info.kind.clone(),
        description: pack.info.description.clone(),
        commit: pack.commit.as_ref().map(ToString::to_string),
        update_available: report.updates.get(name).map(ToString::to_string),
    });
    let view = |id: &ResourceId, description: &Option<String>, status| ResourceView {
        id: id.to_string(),
        kind: id.kind.as_str(),
        name: id.name.to_string(),
        pack: id.pack.to_string(),
        description: description.clone(),
        included: status != NOT_INCLUDED,
        status,
    };
    let resources = project.resources.iter().map(|(id, description)| {
        let status = match situation(project, id) {
            Situation::Applied => "applied",
            Situation::Pending => "pending",
            Situation::Drift => "drift",
            Situation::Conflict => "conflict",
        };
        view(id, description, status)
    });
    let excluded = project.excluded.iter();
    let excluded = excluded.map(|(id, description)| view(id, description, NOT_INCLUDED));
    StatusView {
        profile: project.profile.clone(),
        packs: packs.collect(),
        resources: resources.chain(excluded).collect(),
    }
}
