//! Results as text.

use hydor_core::blocks::BlockFile;
use hydor_core::git::CommitId;
use hydor_core::json::JsonEdit;
use hydor_core::reconcile::{FileOp, Plan, TargetPlan};
use hydor_core::trust::TrustRequest;

use super::json::block_action;
use super::style::{Color, paint, safe};
use super::{diff, trust};
use crate::app::add;
use crate::app::plan;
use crate::app::project::{MANIFEST_FILE, Project};
use crate::app::status::{self, Situation, situation};
use crate::app::sync::Report;
use crate::app::update;

/// A plan and, if the user asked for it, its differences.
pub(crate) fn plan(report: &plan::Report, color: bool) -> String {
    let mut text = summary(&report.project, true, color);
    if let Some(replaced) = &report.replaced {
        text.push_str(&diff::render(&report.project.plan, replaced, color));
    }
    text
}

/// A plan, grouped by target and file, and the approvals that it needs if they are still missing.
fn summary(project: &Project, asks: bool, color: bool) -> String {
    let mut text = String::new();
    let mut changes = 0;
    let mut blocked = 0;
    for target in &project.plan.targets {
        let lines = lines(target);
        text.push_str(&format!("{} ({})\n", target.target, target.mode));
        text.push_str(&table(&lines, color));
        changes += lines.iter().filter(|line| line.is_change).count();
        blocked += target.blockers.len();
    }
    let blocks = block_lines(&project.plan);
    if !blocks.is_empty() {
        text.push_str("git\n");
        text.push_str(&table(&blocks, color));
    }
    changes += project.plan.blocks.edits.len();
    blocked += project.plan.blocks.blockers.len();
    let requests: Vec<&TrustRequest> = project.plan.requests().filter(|_| asks).collect();
    if !requests.is_empty() {
        text.push_str("\nNecesitan tu aprobación\n");
        text.extend(
            requests
                .iter()
                .map(|request| trust::request(request, color)),
        );
    }
    text.push('\n');
    text.push_str(&match changes {
        0 => "Sin cambios".to_owned(),
        1 => "1 cambio".to_owned(),
        _ => format!("{changes} cambios"),
    });
    if project.lock_changed {
        text.push_str("; hydor.lock se actualiza");
    }
    text.push_str(&match requests.len() {
        0 => String::new(),
        1 => "; 1 recurso necesita tu aprobación".to_owned(),
        many => format!("; {many} recursos necesitan tu aprobación"),
    });
    text.push_str(match blocked {
        0 => "\n",
        1 => "; 1 destino bloqueado impide aplicar el plan\n",
        _ => "; hay destinos bloqueados que impiden aplicar el plan\n",
    });
    text
}

/// A plan and whether it was applied.
pub(crate) fn sync(report: &Report, color: bool) -> String {
    let mut text = summary(&report.project, !report.applied && !report.was_asked, color);
    if report.applied && report.project.has_changes() {
        text.push_str("Aplicado\n");
    }
    let approved = report.project.plan.requests().count();
    if report.applied && approved > 0 {
        text.push_str(&format!("Recursos aprobados: {approved}\n"));
    }
    text
}

/// What was deleted and what stays.
pub(crate) fn clean(plan: &Plan, color: bool) -> String {
    let mut lines = Vec::new();
    for target in &plan.targets {
        lines.extend(self::lines(target));
        lines.extend(target.kept.iter().map(|kept| Line {
            path: kept.destination.to_string(),
            sign: "=",
            color: Color::Blue,
            note: format!("{}  (se conserva)", kept.resource),
            is_change: false,
        }));
    }
    lines.extend(block_lines(plan));
    if lines.is_empty() {
        return "No hay nada que limpiar\n".to_owned();
    }
    lines.sort_by(|a, b| a.path.cmp(&b.path));
    let deleted = lines.iter().filter(|line| line.is_change).count();
    let kept = lines.len() - deleted;
    let table = table(&lines, color);
    format!("{table}\nBorrados: {deleted}. Conservados: {kept}.\n")
}

/// Packs and situation of each resource.
pub(crate) fn status(report: &status::Report, color: bool) -> String {
    let project = &report.project;
    let mut text = "Packs\n".to_owned();
    let width = project.packs.keys().map(|name| name.as_str().len()).max();
    let width = width.unwrap_or_default();
    for (name, pack) in &project.packs {
        let version = pack.info.version.as_deref().unwrap_or("sin versión");
        let commit = pack.commit.as_ref();
        let commit = commit.map_or_else(String::new, |commit| format!("  {}", commit.short()));
        let line = format!(
            "  {:width$}  {version}  {}{commit}",
            name.as_str(),
            pack.source
        );
        text.push_str(&safe(&line));
        if let Some(update) = report.updates.get(name) {
            let note = format!("  hay otra versión: {}", update.short());
            text.push_str(&paint(&note, Color::Yellow, color));
        }
        text.push('\n');
        if let Some(description) = &pack.info.description {
            text.push_str(&format!("  {:width$}  {}\n", "", safe(description)));
        }
    }
    text.push_str(&match &project.profile {
        Some(profile) => format!("\nRecursos del perfil {profile}\n"),
        None => "\nRecursos\n".to_owned(),
    });
    for resource in project.resources.keys() {
        let (label, tone) = match situation(project, resource) {
            Situation::Applied => ("aplicado", Color::Green),
            Situation::Pending => ("pendiente", Color::Yellow),
            Situation::Drift => ("editado", Color::Red),
            Situation::Conflict => ("en conflicto", Color::Red),
        };
        let label = paint(&format!("{label:12}"), tone, color);
        text.push_str(&format!("  {label}  {resource}\n"));
    }
    for resource in project.excluded.keys() {
        text.push_str(&format!("  {:12}  {resource}\n", "no incluido"));
    }
    text
}

/// What to do after creating the manifest.
pub(crate) fn init() -> String {
    format!(
        "{MANIFEST_FILE} creado\n\nAñade un pack:\n  hydor add ../mi-pack\n  hydor add https://example.com/mi-pack.git --tag v1.0.0\n"
    )
}

/// Pack that was added and what it brings.
pub(crate) fn add(report: &add::Report, _color: bool) -> String {
    let source = safe(&report.source);
    let mut text = format!("{} añadido a {MANIFEST_FILE}: {source}\n", report.name);
    for resource in &report.resources {
        text.push_str(&format!("  {resource}\n"));
    }
    text.push_str("\nMira qué cambia con `hydor plan` y aplícalo con `hydor sync`\n");
    text
}

/// Versions of the packs before and after.
pub(crate) fn update(report: &update::Report, color: bool) -> String {
    let mut text = String::new();
    let width = report
        .packs
        .iter()
        .map(|pack| pack.name.as_str().len())
        .max();
    let width = width.unwrap_or_default();
    for pack in &report.packs {
        let short = |commit: &Option<CommitId>| match commit {
            Some(commit) => commit.short().to_owned(),
            None => "nuevo".to_owned(),
        };
        let change = match (pack.has_changes, &pack.after) {
            (false, _) => "sin cambios".to_owned(),
            (true, None) => "contenido nuevo".to_owned(),
            (true, after) => format!("{} → {}", short(&pack.before), short(after)),
        };
        let tone = if pack.has_changes {
            Color::Yellow
        } else {
            Color::Green
        };
        let change = paint(&change, tone, color);
        text.push_str(&format!("  {:width$}  {change}\n", pack.name.as_str()));
    }
    text.push_str(if report.lock_changed {
        "\nhydor.lock actualizado; revisa los cambios con `hydor plan`\n"
    } else {
        "\nhydor.lock ya estaba al día\n"
    });
    text
}

struct Line {
    path: String,
    sign: &'static str,
    color: Color,
    note: String,
    is_change: bool,
}

fn table(lines: &[Line], color: bool) -> String {
    let width = lines.iter().map(|line| line.path.chars().count()).max();
    let width = width.unwrap_or_default();
    let lines = lines.iter().map(|line| {
        let sign = paint(line.sign, line.color, color);
        format!("  {sign} {:width$}  {}\n", line.path, line.note)
    });
    lines.collect()
}

/// What happens to the blocks of Hydor in files of git.
fn block_lines(plan: &Plan) -> Vec<Line> {
    let edits = plan.blocks.edits.iter().map(|edit| {
        let (sign, color) = match block_action(edit) {
            "create" => ("+", Color::Green),
            "delete" => ("-", Color::Red),
            _ => ("~", Color::Yellow),
        };
        let note = match edit.block.file {
            BlockFile::Exclude => "lo que git no muestra",
            BlockFile::WorktreeInclude => "lo que se copia a un worktree nuevo",
        };
        Line {
            path: edit.block.file.as_str().to_owned(),
            sign,
            color,
            note: note.to_owned(),
            is_change: true,
        }
    });
    edits.collect()
}

fn lines(target: &TargetPlan) -> Vec<Line> {
    let mut lines = Vec::new();
    for change in &target.changes {
        let resource = change.resource.to_string();
        lines.extend(change.operations.iter().map(|operation| {
            let (sign, color) = match operation {
                FileOp::Write { before: None, .. } => ("+", Color::Green),
                FileOp::Write { .. } => ("~", Color::Yellow),
                FileOp::Delete { .. } => ("-", Color::Red),
                FileOp::EditJson { edit, .. } => match edit {
                    JsonEdit::Insert(_) | JsonEdit::Set { old: None, .. } => ("+", Color::Green),
                    JsonEdit::Replace { .. } | JsonEdit::Set { .. } => ("~", Color::Yellow),
                    JsonEdit::Remove { .. } | JsonEdit::Unset { .. } => ("-", Color::Red),
                },
            };
            Line {
                path: operation.destination().to_string(),
                sign,
                color,
                note: resource.clone(),
                is_change: true,
            }
        }));
        lines.extend(change.adopted.iter().map(|path| Line {
            path: path.to_string(),
            sign: "=",
            color: Color::Blue,
            note: format!("{resource}  (ya estaba)"),
            is_change: false,
        }));
    }
    lines.extend(target.blockers.iter().map(|blocker| Line {
        path: blocker.destination.to_string(),
        sign: "!",
        color: Color::Red,
        note: blocker.resource.to_string(),
        is_change: false,
    }));
    lines.sort_by(|a, b| a.path.cmp(&b.path));
    lines
}
