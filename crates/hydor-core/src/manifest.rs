//! `hydor.toml`: which packs a project uses and how its output is generated.

mod layers;

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostic::{Checked, Code, Diagnostic, Diagnostics, Findings, Location};
use crate::document::{
    Codes, Entry, Fields, LocatedValue, Node, NodeValue, SourceText, check_schema_version,
};
use crate::git::{GitRef, GitUrl, GitUrlError};
use crate::id::{Name, RelPath, TargetId};
use crate::profile::{Pattern, Profile};

pub use layers::{Layers, load_manifest};

/// The project has no `hydor.toml`.
pub const NOT_FOUND: Code = Code::new("manifest.not_found");
/// The file is not valid TOML.
pub const INVALID_TOML: Code = Code::new("manifest.invalid_toml");
/// The format does not define a key.
pub const UNKNOWN_KEY: Code = Code::new("manifest.unknown_key");
/// A required key is missing.
pub const MISSING_FIELD: Code = Code::new("manifest.missing_field");
/// A value has the wrong type or content.
pub const INVALID_VALUE: Code = Code::new("manifest.invalid_value");
/// The format is newer than this version of Hydor.
pub const UNSUPPORTED_VERSION: Code = Code::new("manifest.unsupported_version");
/// `targets` is empty or repeats a target.
pub const INVALID_TARGETS: Code = Code::new("manifest.invalid_targets");
/// A target is not part of this binary.
pub const UNKNOWN_TARGET: Code = Code::new("manifest.unknown_target");
/// The name of a source is not kebab-case.
pub const INVALID_NAME: Code = Code::new("manifest.invalid_name");
/// The folder of a `path` source does not exist.
pub const PATH_NOT_FOUND: Code = Code::new("manifest.path_not_found");

/// A pattern of a profile is not valid or names a pack that does not exist.
pub const INVALID_PATTERN: Code = Code::new("manifest.invalid_pattern");
/// The chosen profile does not exist.
pub const UNKNOWN_PROFILE: Code = Code::new("manifest.unknown_profile");

/// A source has no form, or several at once.
pub const INVALID_SOURCE: Code = Code::new("manifest.invalid_source");
/// The address of a repository is not one that Hydor accepts.
pub const INVALID_URL: Code = Code::new("manifest.invalid_url");
/// The address of a repository carries a password or a token.
pub const URL_WITH_CREDENTIALS: Code = Code::new("manifest.url_with_credentials");
/// The project already has a `hydor.toml`.
pub const ALREADY_EXISTS: Code = Code::new("manifest.already_exists");
/// There is already a source with that name.
pub const DUPLICATE_SOURCE: Code = Code::new("manifest.duplicate_source");
/// The path of a pack is complete, so it only exists in one machine.
pub const ABSOLUTE_PATH: Code = Code::new("manifest.absolute_path");
/// A personal file has something that only the manifest of the team can have.
pub const NOT_ALLOWED_IN_LAYER: Code = Code::new("manifest.not_allowed_in_layer");

/// Every code of this module.
pub const CODES: &[Code] = &[
    NOT_FOUND,
    INVALID_TOML,
    UNKNOWN_KEY,
    MISSING_FIELD,
    INVALID_VALUE,
    UNSUPPORTED_VERSION,
    INVALID_TARGETS,
    UNKNOWN_TARGET,
    INVALID_NAME,
    PATH_NOT_FOUND,
    INVALID_PATTERN,
    UNKNOWN_PROFILE,
    INVALID_SOURCE,
    INVALID_URL,
    URL_WITH_CREDENTIALS,
    ALREADY_EXISTS,
    DUPLICATE_SOURCE,
    ABSOLUTE_PATH,
    NOT_ALLOWED_IN_LAYER,
];

const FORMAT: Codes = Codes {
    syntax: INVALID_TOML,
    unknown: UNKNOWN_KEY,
    missing: MISSING_FIELD,
    invalid: INVALID_VALUE,
    version: UNSUPPORTED_VERSION,
};

/// Options of a target, which only that target can interpret.
pub type TargetOptions = BTreeMap<String, LocatedValue>;

/// Validated `hydor.toml`.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    /// Targets to generate, in the order of the file.
    pub targets: Vec<TargetId>,
    /// Packs by name.
    pub sources: BTreeMap<Name, Source>,
    /// Options of each target.
    pub options: BTreeMap<TargetId, TargetOptions>,
    /// Every profile, by name.
    pub profiles: BTreeMap<String, Profile>,
    /// Name of the profile that is used, if there is one.
    pub active: Option<String>,
}

impl Manifest {
    /// Profile that is used, if there is one.
    pub fn profile(&self) -> Option<&Profile> {
        self.profiles.get(self.active.as_ref()?)
    }

    /// Uses another profile.
    ///
    /// # Errors
    ///
    /// Fails if it does not exist.
    pub fn use_profile(&mut self, name: &str) -> Result<(), Diagnostic> {
        if self.profiles.contains_key(name) {
            self.active = Some(name.to_owned());
            return Ok(());
        }
        Err(unknown_profile(name, &self.profiles))
    }
}

/// Where a pack comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Local folder, relative to the manifest.
    Path {
        /// Path as written.
        path: String,
        /// Position of the path.
        location: Location,
    },
    /// Repository.
    Git {
        /// Address.
        url: GitUrl,
        /// Version.
        reference: GitRef,
        /// Folder of the pack inside the repository.
        subdir: Option<RelPath>,
        /// Position of the address.
        location: Location,
    },
}

impl Source {
    /// Source for a folder of this machine.
    ///
    /// # Errors
    ///
    /// Fails if it is empty or of another machine: looking at it would already send something there.
    pub fn folder(text: &str, location: Location) -> Result<Self, Diagnostic> {
        if text.replace('\\', "/").starts_with("//") {
            return Err(Diagnostic::error(
                INVALID_VALUE,
                "`path` no puede ser una ruta de red",
                "copia el pack a una carpeta local o usa una fuente git",
            )
            .at(location));
        }
        if text.trim().is_empty() {
            return Err(Diagnostic::error(
                INVALID_VALUE,
                "`path` está vacío",
                "escribe la carpeta del pack, relativa a `hydor.toml`",
            )
            .at(location));
        }
        Ok(Self::Path {
            path: text.to_owned(),
            location,
        })
    }

    /// Text that identifies it in the lock, such as `path+../schemas`.
    pub fn label(&self) -> String {
        match self {
            Self::Path { path, .. } => format!("path+{path}"),
            Self::Git {
                url,
                reference,
                subdir,
                ..
            } => {
                let subdir = subdir.as_ref();
                let subdir = subdir.map_or_else(String::new, |subdir| format!("&subdir={subdir}"));
                format!("git+{url}?{reference}{subdir}")
            }
        }
    }

    /// Position in the manifest.
    pub fn location(&self) -> &Location {
        match self {
            Self::Path { location, .. } | Self::Git { location, .. } => location,
        }
    }
}

/// Reads and validates a manifest.
///
/// # Errors
///
/// Returns every problem found, with its position.
pub fn parse_manifest(
    source: &SourceText,
    known_targets: &BTreeSet<TargetId>,
) -> Result<Checked<Manifest>, Diagnostics> {
    let root = Node::from_toml(source, &FORMAT)?;
    check_schema_version(&root, "el manifiesto", &FORMAT)?;
    let mut findings = Findings::default();
    let entries = match &root.value {
        NodeValue::Table(entries) => entries.as_slice(),
        _ => &[],
    };
    let known = [
        "schema_version",
        "project",
        "sources",
        "profiles",
        "targets",
    ];
    let fields = Fields::new(entries, root.location, &known, &FORMAT, &mut findings);
    let sources = read_sources(fields.get("sources"), &mut findings);
    let profiles = read_profiles(fields.get("profiles"), fields.get("sources"), &mut findings);
    let project = fields
        .required("project", &mut findings)
        .and_then(|project| read_project(project, known_targets, &profiles, &mut findings));
    let options = read_options(fields.get("targets"), known_targets, &mut findings);
    findings.into_result(project.map(|(targets, active)| Manifest {
        targets,
        sources,
        options,
        profiles,
        active,
    }))
}

fn table<'a>(entry: &'a Entry, findings: &mut Findings) -> &'a [Entry] {
    entry.table(&FORMAT).unwrap_or_else(|error| {
        findings.push(error);
        &[]
    })
}

fn read_project(
    project: &Entry,
    known_targets: &BTreeSet<TargetId>,
    profiles: &BTreeMap<String, Profile>,
    findings: &mut Findings,
) -> Option<(Vec<TargetId>, Option<String>)> {
    let entries = table(project, findings);
    let location = project.key_location.clone();
    let known = ["targets", "profile"];
    let fields = Fields::new(entries, location, &known, &FORMAT, findings);
    let profile = fields.get("profile");
    let profile = profile.and_then(|entry| {
        let name = findings.keep(entry.text(&FORMAT))?;
        if !profiles.contains_key(name) {
            let at = entry.node.location.clone();
            findings.push(unknown_profile(name, profiles).at(at));
        }
        Some(name.to_owned())
    });
    let entry = fields.required("targets", findings)?;
    let nodes = match entry.list(&FORMAT) {
        Ok(nodes) => nodes,
        Err(error) => {
            findings.push(error);
            return None;
        }
    };
    if nodes.is_empty() {
        findings.push(
            Diagnostic::error(
                INVALID_TARGETS,
                "`targets` está vacío",
                "añade al menos uno, por ejemplo `targets = [\"claude\"]`",
            )
            .at(entry.node.location.clone()),
        );
        return None;
    }
    let mut targets = Vec::new();
    for node in nodes {
        let NodeValue::Text(text) = &node.value else {
            findings.push(
                Diagnostic::error(
                    INVALID_VALUE,
                    "cada target tiene que ser texto",
                    "escríbelo entre comillas",
                )
                .at(node.location.clone()),
            );
            continue;
        };
        match known_target(text, known_targets, &node.location) {
            Ok(target) if targets.contains(&target) => findings.push(
                Diagnostic::error(
                    INVALID_TARGETS,
                    format!("el target `{target}` está repetido"),
                    "déjalo una sola vez",
                )
                .at(node.location.clone()),
            ),
            Ok(target) => targets.push(target),
            Err(error) => findings.push(error),
        }
    }
    Some((targets, profile))
}

fn unknown_profile(name: &str, profiles: &BTreeMap<String, Profile>) -> Diagnostic {
    let names: Vec<String> = profiles.keys().map(|name| format!("`{name}`")).collect();
    let help = if names.is_empty() {
        format!("no hay ninguno: añade `[profiles.{name}]` a `hydor.toml`")
    } else {
        format!("los que hay: {}", names.join(", "))
    };
    Diagnostic::error(
        UNKNOWN_PROFILE,
        format!("el perfil `{name}` no existe"),
        help,
    )
}

fn read_profiles(
    profiles: Option<&Entry>,
    sources: Option<&Entry>,
    findings: &mut Findings,
) -> BTreeMap<String, Profile> {
    let packs = sources.and_then(|sources| sources.table(&FORMAT).ok());
    let packs: Vec<&str> = packs
        .unwrap_or_default()
        .iter()
        .map(|pack| pack.key.as_str())
        .collect();
    let entries = profiles.map_or(&[][..], |entry| table(entry, findings));
    let mut read = BTreeMap::new();
    for entry in entries {
        if Name::parse(&entry.key).is_err() {
            findings.push(
                Diagnostic::error(
                    INVALID_NAME,
                    format!("`{}` no es un nombre de perfil válido", entry.key),
                    "usa minúsculas, números y guiones, por ejemplo `backend`",
                )
                .at(entry.key_location.clone()),
            );
        }
        let location = entry.key_location.clone();
        let entries = table(entry, findings);
        let fields = Fields::new(
            entries,
            location,
            &["include", "exclude"],
            &FORMAT,
            findings,
        );
        let mut patterns = |key| {
            let nodes = fields
                .get(key)
                .and_then(|entry| findings.keep(entry.list(&FORMAT)));
            let nodes = nodes.unwrap_or_default().iter();
            let read = nodes.filter_map(|node| findings.keep(read_pattern(node, &packs)));
            read.collect()
        };
        let profile = Profile {
            name: entry.key.clone(),
            include: patterns("include"),
            exclude: patterns("exclude"),
        };
        read.insert(entry.key.clone(), profile);
    }
    read
}

fn read_pattern(node: &Node, packs: &[&str]) -> Result<Pattern, Diagnostic> {
    let NodeValue::Text(text) = &node.value else {
        return Err(Diagnostic::error(
            INVALID_VALUE,
            "cada patrón tiene que ser texto",
            "escríbelo entre comillas",
        )
        .at(node.location.clone()));
    };
    let pattern = Pattern::parse(text, node.location.clone()).ok_or_else(|| {
        Diagnostic::error(
            INVALID_PATTERN,
            format!("`{text}` no es un patrón válido"),
            "usa `pack:*`, `pack:skill/*`, `pack:skill/nombre` o `*:hook/*`; `*` ocupa una parte entera",
        )
        .at(node.location.clone())
    })?;
    match &pattern.pack {
        Some(pack) if !packs.contains(&pack.as_str()) => Err(Diagnostic::error(
            INVALID_PATTERN,
            format!("`{text}` nombra el pack `{pack}`, que no está en `[sources]`"),
            "corrige el nombre o añade la fuente",
        )
        .at(node.location.clone())),
        _ => Ok(pattern),
    }
}

fn known_target(
    text: &str,
    known_targets: &BTreeSet<TargetId>,
    location: &Location,
) -> Result<TargetId, Diagnostic> {
    known_targets
        .iter()
        .copied()
        .find(|target| target.as_str() == text)
        .ok_or_else(|| {
            let available: Vec<String> = known_targets
                .iter()
                .map(|target| format!("`{target}`"))
                .collect();
            Diagnostic::error(
                UNKNOWN_TARGET,
                format!("el target `{text}` no existe"),
                format!("disponibles: {}", available.join(", ")),
            )
            .at(location.clone())
        })
}

fn read_sources(sources: Option<&Entry>, findings: &mut Findings) -> BTreeMap<Name, Source> {
    let entries = sources.map_or(&[][..], |entry| table(entry, findings));
    let mut read = BTreeMap::new();
    for entry in entries {
        let name = Name::parse(&entry.key);
        if name.is_err() {
            findings.push(
                Diagnostic::error(
                    INVALID_NAME,
                    format!("`{}` no es un nombre de fuente válido", entry.key),
                    "usa minúsculas, números y guiones, por ejemplo `mi-pack`",
                )
                .at(entry.key_location.clone()),
            );
        }
        let source = read_source(entry, findings);
        if let (Ok(name), Some(source)) = (name, source) {
            read.insert(name, source);
        }
    }
    read
}

fn read_source(entry: &Entry, findings: &mut Findings) -> Option<Source> {
    let entries = findings.keep(entry.table(&FORMAT))?;
    let location = entry.key_location.clone();
    let known = ["path", "git", "tag", "rev", "branch", "subdir"];
    let mut own = Findings::default();
    let fields = Fields::new(entries, location.clone(), &known, &FORMAT, &mut own);
    let source = match (fields.get("path"), fields.get("git")) {
        (Some(path), None) => {
            let extra = known[2..].iter().find_map(|key| fields.get(key));
            match extra {
                Some(extra) => {
                    let message = format!("`{}` no se usa con `path`", extra.key);
                    own.push(invalid_source(message, &extra.key_location));
                    None
                }
                None => own.keep(read_path(path)),
            }
        }
        (None, Some(git)) => read_git(git, &fields, &mut own),
        (Some(_), Some(git)) => {
            let message = "una fuente tiene `path` o `git`, no los dos";
            own.push(invalid_source(message, &git.key_location));
            None
        }
        (None, None) => {
            own.push(invalid_source("falta `path` o `git`", &location));
            None
        }
    };
    findings.absorb::<()>(own.into_result(None));
    source
}

fn invalid_source(message: impl Into<String>, location: &Location) -> Diagnostic {
    let help = "usa `{ path = \"../pack\" }`, o `{ git = \"https://…\", tag = \"v1.0.0\" }` con uno solo de `tag`, `rev` o `branch`";
    Diagnostic::error(INVALID_SOURCE, message, help).at(location.clone())
}

fn read_path(entry: &Entry) -> Result<Source, Diagnostic> {
    Source::folder(entry.text(&FORMAT)?, entry.node.location.clone())
}

fn read_git(entry: &Entry, fields: &Fields<'_>, own: &mut Findings) -> Option<Source> {
    let text = own.keep(entry.text(&FORMAT))?;
    let location = entry.node.location.clone();
    let url = match GitUrl::parse(text) {
        Ok(url) => Some(url),
        Err(error) => {
            own.push(url_error(error).at(location.clone()));
            if error == GitUrlError::Credentials {
                own.hide_sources();
                return None;
            }
            None
        }
    };
    let references = ["tag", "rev", "branch"].iter();
    let references: Vec<&Entry> = references.filter_map(|key| fields.get(key)).collect();
    let reference = match references.as_slice() {
        [entry] => own.keep(read_reference(entry)),
        [] => {
            own.push(invalid_source(
                "falta `tag`, `rev` o `branch`",
                &entry.key_location,
            ));
            None
        }
        [_, other, ..] => {
            let message = "solo puede haber uno de `tag`, `rev` y `branch`";
            own.push(invalid_source(message, &other.key_location));
            None
        }
    };
    let subdir = match fields.get("subdir") {
        Some(entry) => Some(own.keep(read_subdir(entry))?),
        None => None,
    };
    Some(Source::Git {
        url: url?,
        reference: reference?,
        subdir,
        location,
    })
}

/// Explains why an address is rejected, without showing it.
pub fn url_error(error: GitUrlError) -> Diagnostic {
    match error {
        GitUrlError::Invalid => Diagnostic::error(
            INVALID_URL,
            "la dirección del repositorio no es válida",
            "usa `https://`, `ssh://`, `usuario@host:ruta` o `file:///ruta`",
        ),
        GitUrlError::Credentials => Diagnostic::error(
            URL_WITH_CREDENTIALS,
            "la dirección del repositorio lleva una contraseña, un token o parámetros",
            "quítala y deja que git use tus credenciales; si llegó a un repositorio, cámbiala",
        ),
    }
}

fn read_reference(entry: &Entry) -> Result<GitRef, Diagnostic> {
    let text = entry.text(&FORMAT)?;
    GitRef::parse(&entry.key, text).ok_or_else(|| {
        let help = match entry.key.as_str() {
            "rev" => "usa al menos 7 cifras del commit, en minúsculas",
            _ => "usa el nombre tal como aparece en el repositorio",
        };
        let message = format!("`{text}` no puede ser `{}`", entry.key);
        Diagnostic::error(INVALID_VALUE, message, help).at(entry.node.location.clone())
    })
}

fn read_subdir(entry: &Entry) -> Result<RelPath, Diagnostic> {
    RelPath::parse(entry.text(&FORMAT)?).map_err(|_| {
        Diagnostic::error(
            INVALID_VALUE,
            "`subdir` no es una carpeta del repositorio",
            "escribe la ruta desde la raíz del repositorio, con `/` y sin `..`",
        )
        .at(entry.node.location.clone())
    })
}

fn read_options(
    targets: Option<&Entry>,
    known_targets: &BTreeSet<TargetId>,
    findings: &mut Findings,
) -> BTreeMap<TargetId, TargetOptions> {
    let entries = targets.map_or(&[][..], |entry| table(entry, findings));
    let mut options = BTreeMap::new();
    for entry in entries {
        match known_target(&entry.key, known_targets, &entry.key_location) {
            Ok(target) => {
                let values = table(entry, findings)
                    .iter()
                    .map(|option| (option.key.clone(), option.located()))
                    .collect();
                options.insert(target, values);
            }
            Err(error) => findings.push(error),
        }
    }
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Checked<Manifest>, Diagnostics> {
        let source = SourceText {
            file: "hydor.toml".into(),
            text: text.into(),
        };
        let known = ["claude", "other"].map(TargetId::new);
        parse_manifest(&source, &BTreeSet::from(known))
    }

    fn errors(text: &str) -> Vec<(&'static str, u32, u32)> {
        parse(text)
            .unwrap_err()
            .into_vec()
            .into_iter()
            .map(|found| {
                let location = found.location.unwrap();
                (found.code.as_str(), location.line, location.column)
            })
            .collect()
    }

    #[test]
    fn reads_sources_and_target_options() {
        let manifest = parse(
            "schema_version = 1\n[project]\ntargets = [\"claude\"]\n\
             [sources]\nschemas = { path = \"../schemas\" }\n[targets.claude]\nmode = \"loose\"\n",
        )
        .unwrap()
        .value;
        assert_eq!(manifest.targets, [TargetId::new("claude")]);
        let source = &manifest.sources[&Name::parse("schemas").unwrap()];
        assert_eq!(source.label(), "path+../schemas");
        assert_eq!(source.location().line, 5);
        let options = &manifest.options[&TargetId::new("claude")];
        assert_eq!(options["mode"].value, "loose");
        assert_eq!(options["mode"].key_location.line, 7);
    }

    #[test]
    fn rejects_unknown_key_with_location() {
        let text = "schema_version = 1\n[project]\ntarget = [\"claude\"]\n";
        assert_eq!(
            errors(text),
            [
                ("manifest.missing_field", 2, 2),
                ("manifest.unknown_key", 3, 1)
            ]
        );
    }

    #[test]
    fn rejects_future_version() {
        let text = "schema_version = 2\n[something]\nnew = true\n";
        assert_eq!(errors(text), [("manifest.unsupported_version", 1, 18)]);
    }

    #[test]
    fn requires_schema_version() {
        assert_eq!(errors("[project]\n"), [("manifest.missing_field", 1, 1)]);
        assert_eq!(
            errors("schema_version = \"1\"\n"),
            [("manifest.invalid_value", 1, 18)]
        );
    }

    #[test]
    fn rejects_unknown_target() {
        let text = "schema_version = 1\n[project]\ntargets = [\"codex\"]\n[targets.gemini]\n";
        assert_eq!(
            errors(text),
            [
                ("manifest.unknown_target", 3, 12),
                ("manifest.unknown_target", 4, 10)
            ]
        );
        let help = parse(text).unwrap_err().as_slice()[0].help.clone();
        assert_eq!(help.unwrap(), "disponibles: `claude`, `other`");
    }

    #[test]
    fn rejects_empty_and_duplicate_targets() {
        let with = |targets| format!("schema_version = 1\n[project]\ntargets = {targets}\n");
        assert_eq!(errors(&with("[]")), [("manifest.invalid_targets", 3, 11)]);
        assert_eq!(
            errors(&with("[\"claude\", \"claude\"]")),
            [("manifest.invalid_targets", 3, 22)]
        );
    }

    #[test]
    fn reports_every_invalid_source() {
        let text = "schema_version = 1\n[project]\ntargets = [\"claude\"]\n[sources]\n\
                    Bad_Name = { path = \"a\" }\nempty = { path = \"\" }\nnone = {}\nnumber = 3\nunc = { path = '\\\\host\\share' }\nnet = { path = \"//host/share\" }\nmix = { path = '/\\host\\share' }\nxim = { path = '\\/host/share' }\n";
        assert_eq!(
            errors(text),
            [
                ("manifest.invalid_name", 5, 1),
                ("manifest.invalid_value", 6, 18),
                ("manifest.invalid_source", 7, 1),
                ("manifest.invalid_value", 8, 10),
                ("manifest.invalid_value", 9, 16),
                ("manifest.invalid_value", 10, 16),
                ("manifest.invalid_value", 11, 16),
                ("manifest.invalid_value", 12, 16)
            ]
        );
    }

    #[test]
    fn locates_toml_errors() {
        assert_eq!(errors("a = \n"), [("manifest.invalid_toml", 1, 5)]);
    }

    const PROJECT: &str = "schema_version = 1\n[sources]\nharness = { path = \"h\" }\n[project]\ntargets = [\"claude\"]\n";

    fn source(fields: &str) -> String {
        format!(
            "schema_version = 1\n[project]\ntargets = [\"claude\"]\n[sources]\na = {{ {fields} }}\n"
        )
    }

    #[test]
    fn reads_git_sources() {
        for (fields, label) in [
            (
                "git = \"https://a/b\", tag = \"v1\"",
                "git+https://a/b?tag=v1",
            ),
            (
                "git = \"git@a:b\", rev = \"3f2a9c1\", subdir = \"x/y\"",
                "git+git@a:b?rev=3f2a9c1&subdir=x/y",
            ),
            (
                "git = \"ssh://a/b\", branch = \"main\"",
                "git+ssh://a/b?branch=main",
            ),
        ] {
            let manifest = parse(&source(fields)).unwrap().value;
            assert_eq!(manifest.sources[&Name::parse("a").unwrap()].label(), label);
        }
    }

    #[test]
    fn rejects_two_references() {
        for (fields, code) in [
            (
                "git = \"https://a/b\", tag = \"v1\", branch = \"main\"",
                "manifest.invalid_source",
            ),
            ("git = \"https://a/b\"", "manifest.invalid_source"),
            (
                "path = \"x\", git = \"https://a/b\", tag = \"v1\"",
                "manifest.invalid_source",
            ),
            ("path = \"x\", tag = \"v1\"", "manifest.invalid_source"),
            ("tag = \"v1\"", "manifest.invalid_source"),
            (
                "git = \"https://a/b\", tag = \"-x\"",
                "manifest.invalid_value",
            ),
            (
                "git = \"https://a/b\", rev = \"HEAD\"",
                "manifest.invalid_value",
            ),
            (
                "git = \"https://a/b\", tag = \"v1\", subdir = \"../x\"",
                "manifest.invalid_value",
            ),
            ("git = \"http://a/b\", tag = \"v1\"", "manifest.invalid_url"),
            (
                "git = \"ext::sh -c id\", tag = \"v1\"",
                "manifest.invalid_url",
            ),
        ] {
            let found = errors(&source(fields));
            assert_eq!(
                (found.len(), found[0].0, found[0].1),
                (1, code, 5),
                "{fields}"
            );
        }
    }

    #[test]
    fn hides_credentials_in_error() {
        let text = source("git = \"https://ana:secreto@example.com/x.git\", tag = \"v1\"");
        let found = parse(&text).unwrap_err().into_vec();
        assert_eq!((found.len(), found[0].code), (1, URL_WITH_CREDENTIALS));
        assert!(found[0].hides_source && !format!("{found:?}").contains("secreto"));
    }

    #[test]
    fn reads_profiles() {
        let text = format!(
            "{PROJECT}profile = \"backend\"\n[profiles.backend]\ninclude = [\"harness:*\"]\nexclude = [\"*:hook/*\"]\n[profiles.todo]\n"
        );
        let mut manifest = parse(&text).unwrap().value;
        let profile = manifest.profile().unwrap();
        assert_eq!(
            (profile.name.as_str(), profile.include.len()),
            ("backend", 1)
        );
        assert_eq!(profile.exclude[0].text, "*:hook/*");
        assert_eq!(
            (
                profile.exclude[0].location.line,
                profile.exclude[0].location.column
            ),
            (9, 12)
        );
        manifest.use_profile("todo").unwrap();
        assert_eq!(manifest.profile().unwrap().name, "todo");
        let error = manifest.use_profile("nada").unwrap_err();
        assert_eq!(error.code, UNKNOWN_PROFILE);
        assert!(error.help.unwrap().contains("`backend`, `todo`"));
        assert_eq!(parse(PROJECT).unwrap().value.profile(), None);
    }

    #[test]
    fn rejects_invalid_profiles() {
        for (text, expected) in [
            ("profile = \"nada\"\n", ("manifest.unknown_profile", 6, 11)),
            ("profile = 3\n", ("manifest.invalid_value", 6, 11)),
            (
                "[profiles.a]\ninclude = [\"harness:skill/rev*\"]\n",
                ("manifest.invalid_pattern", 7, 12),
            ),
            (
                "[profiles.a]\nexclude = [\"otro:*\"]\n",
                ("manifest.invalid_pattern", 7, 12),
            ),
            (
                "[profiles.a]\ninclude = [3]\n",
                ("manifest.invalid_value", 7, 12),
            ),
            (
                "[profiles.a]\ninclude = \"harness:*\"\n",
                ("manifest.invalid_value", 7, 11),
            ),
            (
                "[profiles.a]\nincludes = []\n",
                ("manifest.unknown_key", 7, 1),
            ),
            ("[profiles.\"A B\"]\n", ("manifest.invalid_name", 6, 11)),
        ] {
            assert_eq!(errors(&format!("{PROJECT}{text}")), [expected], "{text}");
        }
    }
}
