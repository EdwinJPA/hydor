//! `hydor add`: checks a pack and adds it to the manifest.

use std::path::{Component, Path, PathBuf};

use hydor_core::diagnostic::{Checked, Diagnostic, Diagnostics, Location};
use hydor_core::git::{CommitId, GitRef, GitUrl};
use hydor_core::id::{Name, RelPath, ResourceId};
use hydor_core::manifest::{self, Manifest, Source, url_error};
use hydor_core::pack::parse_pack;
use hydor_core::reconcile::PLAN_CHANGED;
use hydor_core::select::assemble;
use hydor_fs::manifest_edit::add_source;
use hydor_fs::store::{ProjectLock, write_manifest};

use super::project::{
    MANIFEST_FILE, Sources, last_tags, read_manifest, read_source, read_text, system_git,
};
use super::{Exit, Outcome, Place};
use crate::{INVALID_NAME, MISSING_REFERENCE, USAGE};

/// Pack that the user wants.
#[derive(Debug, Clone)]
pub(crate) struct Request {
    /// Folder or address.
    pub(crate) source: String,
    /// Name, unless it is the one of the folder or the repository.
    pub(crate) name: Option<String>,
    /// Version of a repository: the key of the manifest and its value.
    pub(crate) reference: Option<(&'static str, String)>,
    /// Folder of the pack inside the repository.
    pub(crate) subdir: Option<String>,
}

/// Pack that was added.
#[derive(Debug)]
pub(crate) struct Report {
    pub(crate) name: Name,
    pub(crate) source: String,
    pub(crate) commit: Option<CommitId>,
    pub(crate) resources: Vec<ResourceId>,
}

/// Adds a pack to the project.
pub(crate) fn run(place: &Place, request: &Request) -> Outcome<Report> {
    let mut sources = Sources::default();
    let mut outcome = match locked(place, request, &mut sources) {
        Ok(Checked { value, notes }) => Outcome::finished(value, notes, Exit::Success),
        Err(diagnostics) => Outcome::failed(diagnostics),
    };
    outcome.sources = sources.texts(&outcome.diagnostics);
    outcome
}

fn locked(
    place: &Place,
    request: &Request,
    sources: &mut Sources,
) -> Result<Checked<Report>, Diagnostics> {
    let manifest = read_manifest(place, sources)?.value;
    let guard = ProjectLock::acquire(&place.root)?;
    let result = add(place, request, &manifest, sources);
    guard.release(&place.root);
    result
}

fn add(
    place: &Place,
    request: &Request,
    manifest: &Manifest,
    sources: &mut Sources,
) -> Result<Checked<Report>, Diagnostics> {
    let before = read_text(&place.root, MANIFEST_FILE)?;
    let (source, mut notes) = read_request(place, request)?;
    let name = name(request)?;
    if manifest.sources.contains_key(&name) {
        return Err(duplicate(&name).into());
    }
    let read = read_source(place, &system_git(place), &name, &source, None);
    let (tree, locked) = read.map_err(|errors| errors.without_positions_in(MANIFEST_FILE))?;
    let pack = parse_pack(&name, &tree);
    sources.keep_pack(tree);
    let pack = pack?;
    notes.extend(pack.notes);
    let selection = assemble(vec![pack.value], None)?;
    let resources = selection.value.ir.metas().map(|meta| meta.id.clone());
    let report = Report {
        name: name.clone(),
        source: locked.source,
        commit: locked.commit,
        resources: resources.collect(),
    };

    let now = read_text(&place.root, MANIFEST_FILE)?;
    let text = now.filter(|now| before.as_ref() == Some(now));
    let edited = text.and_then(|now| add_source(&now.text, &name, &source).ok());
    let edited = edited.ok_or_else(|| {
        Diagnostic::error(
            PLAN_CHANGED,
            format!("`{MANIFEST_FILE}` cambió mientras Hydor leía el pack"),
            "repite la orden: tu versión sigue ahí",
        )
    })?;
    write_manifest(&place.root, &edited)?;
    Ok(Checked {
        value: report,
        notes,
    })
}

/// Name of the pack: the one that the user says, or else the last part of its source.
fn name(request: &Request) -> Result<Name, Diagnostic> {
    let text = match &request.name {
        Some(name) => name.clone(),
        None => {
            let source = request.source.trim_end_matches(['/', '\\']);
            let last = source.rsplit(['/', '\\', ':']).next().unwrap_or_default();
            let last = last.strip_suffix(".git").unwrap_or(last).to_lowercase();
            last.replace(['_', '.', ' '], "-")
        }
    };
    Name::parse(&text).map_err(|_| {
        Diagnostic::error(
            INVALID_NAME,
            format!("`{text}` no puede ser el nombre de un pack"),
            "dale uno con `--name`, con minúsculas, números y guiones, por ejemplo `--name mi-pack`",
        )
    })
}

fn duplicate(name: &Name) -> Diagnostic {
    Diagnostic::error(
        manifest::DUPLICATE_SOURCE,
        format!("ya hay una fuente `{name}` en `{MANIFEST_FILE}`"),
        "dale otro nombre con `--name`",
    )
}

/// Source for the manifest, and what the user should know about it.
fn read_request(place: &Place, request: &Request) -> Result<(Source, Vec<Diagnostic>), Diagnostic> {
    let location = Location::start(MANIFEST_FILE);
    let text = request.source.as_str();
    let url = GitUrl::parse(text);
    if !text.contains("://") && url.is_err() {
        if request.reference.is_some() || request.subdir.is_some() {
            return Err(Diagnostic::error(
                USAGE,
                "`--tag`, `--rev`, `--branch` y `--subdir` solo valen para un repositorio",
                "para una carpeta basta con `hydor add <carpeta>`",
            ));
        }
        Source::folder(text, location.clone()).map_err(without_position)?;
        if !Path::new(text).is_dir() {
            return Err(Diagnostic::error(
                manifest::PATH_NOT_FOUND,
                format!("la carpeta `{text}` no existe"),
                "corrige la ruta; es relativa a la carpeta donde ejecutas la orden",
            ));
        }
        let (path, is_absolute) = relative(&place.root, text);
        let notes = is_absolute.then(|| {
            Diagnostic::warning(
                manifest::ABSOLUTE_PATH,
                format!("`{path}` está en otra unidad y se guarda como ruta completa"),
                "en otra máquina no existirá: usa una carpeta de la misma unidad o un repositorio",
            )
        });
        let source = Source::Path { path, location };
        return Ok((source, notes.into_iter().collect()));
    }
    let url = url.map_err(url_error)?;
    let Some((key, value)) = &request.reference else {
        return Err(missing_reference(place, &url));
    };
    let reference = GitRef::parse(key, value).ok_or_else(|| {
        Diagnostic::error(
            USAGE,
            format!("`{value}` no puede ser `{key}`"),
            "usa el nombre tal como aparece en el repositorio; un commit, con al menos 7 cifras",
        )
    })?;
    let subdir = request.subdir.as_deref().map(RelPath::parse).transpose();
    let subdir = subdir.map_err(|_| {
        Diagnostic::error(
            USAGE,
            "`--subdir` no es una carpeta del repositorio",
            "escribe la ruta desde la raíz del repositorio, con `/` y sin `..`",
        )
    })?;
    let source = Source::Git {
        url,
        reference,
        subdir,
        location,
    };
    Ok((source, Vec::new()))
}

/// The source is not in the manifest yet, so there is no position to show.
fn without_position(mut error: Diagnostic) -> Diagnostic {
    error.location = None;
    error
}

fn missing_reference(place: &Place, url: &GitUrl) -> Diagnostic {
    let tags = last_tags(place, url);
    let help = if tags.is_empty() {
        "elige una versión con `--tag`, `--rev` o `--branch`".to_owned()
    } else {
        let tags: Vec<String> = tags.iter().map(|tag| format!("`--tag {tag}`")).collect();
        format!("elige una versión, por ejemplo {}", tags.join(", "))
    };
    Diagnostic::error(MISSING_REFERENCE, "falta la versión del repositorio", help)
}

/// Path from the root of the project to a folder, as the manifest writes it, and whether it had to be
/// complete because no relative one exists. It is the one that the user sees, unless a link on the
/// way makes it lead to another place.
fn relative(root: &Path, path: &str) -> (String, bool) {
    let path = Path::new(path);
    let target = complete(path).unwrap_or_else(|| path.to_owned());
    let seen = complete(root).and_then(|root| steps(&root, &target));
    let found = match (root.canonicalize(), path.canonicalize()) {
        (Ok(root), Ok(real)) => {
            let arrives = |steps: &String| {
                let found = root.join(steps).canonicalize();
                found.is_ok_and(|found| found == real)
            };
            seen.filter(arrives).or_else(|| steps(&root, &real))
        }
        _ => seen,
    };
    found.map_or_else(|| (shown(&target), true), |steps| (steps, false))
}

fn shown(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Steps from a folder to another one, if they have something in common.
fn steps(root: &Path, target: &Path) -> Option<String> {
    let (from, to): (Vec<Component<'_>>, Vec<Component<'_>>) =
        (root.components().collect(), target.components().collect());
    let is_same = |(a, b): &(&Component<'_>, &Component<'_>)| match (a, b) {
        (Component::Prefix(a), Component::Prefix(b)) => {
            a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
        }
        (a, b) => a == b,
    };
    let shared = from.iter().zip(&to).take_while(is_same).count();
    if shared == 0 {
        return None;
    }
    let up = from[shared..].iter().map(|_| Component::ParentDir);
    let parts: PathBuf = up.chain(to[shared..].iter().copied()).collect();
    let steps = shown(&parts);
    Some(if steps.is_empty() {
        ".".to_owned()
    } else {
        steps
    })
}

/// Complete path without `.` or `..`, as the user sees it: links are not followed.
fn complete(path: &Path) -> Option<PathBuf> {
    let mut complete = PathBuf::new();
    for part in std::path::absolute(path).ok()?.components() {
        match part {
            Component::ParentDir => {
                complete.pop();
            }
            Component::CurDir => {}
            part => complete.push(part),
        }
    }
    Some(complete)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(source: &str) -> Option<String> {
        let request = Request {
            source: source.to_owned(),
            name: None,
            reference: None,
            subdir: None,
        };
        name(&request).ok().map(|name| name.to_string())
    }

    #[test]
    fn names_come_from_the_last_part() {
        for (source, expected) in [
            ("../schemas", Some("schemas")),
            ("..\\Mis Packs\\", Some("mis-packs")),
            (
                "https://example.com/org/Hydor_Harness.git",
                Some("hydor-harness"),
            ),
            ("git@example.com:pack.git", Some("pack")),
            ("a.b", Some("a-b")),
            ("..", None),
            (".", None),
            ("ñ", None),
        ] {
            assert_eq!(named(source).as_deref(), expected, "{source}");
        }
    }

    #[test]
    fn paths_are_relative_to_the_manifest() {
        let root = std::env::temp_dir().join("a").join("b");
        let text = |path: &Path| path.to_str().unwrap().to_owned();
        for (path, expected) in [
            (root.join("c"), "c"),
            (root.join("..").join("c").join("d"), "../c/d"),
            (root.join(".").join("c").join(".."), "."),
            (root.join("..").join(".."), "../.."),
        ] {
            assert_eq!(relative(&root, &text(&path)), (expected.to_owned(), false));
        }
    }

    #[cfg(windows)]
    #[test]
    fn another_drive_has_no_relative_path() {
        let root = Path::new("C:\\a");
        assert_eq!(relative(root, "D:\\b\\c"), ("D:/b/c".to_owned(), true));
        assert_eq!(relative(root, "c:\\b"), ("../b".to_owned(), false));
    }
}
