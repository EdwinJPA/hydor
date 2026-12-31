//! `hydor.toml`: which packs a project uses and how its output is generated.

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostic::{Checked, Code, Diagnostic, Diagnostics, Findings, Location};
use crate::document::{
    Codes, Entry, Fields, LocatedValue, Node, NodeValue, SourceText, check_schema_version,
};
use crate::id::{Name, TargetId};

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
    let known = ["schema_version", "project", "sources", "targets"];
    let fields = Fields::new(entries, root.location, &known, &FORMAT, &mut findings);
    let targets = fields
        .required("project", &mut findings)
        .and_then(|project| read_project(project, known_targets, &mut findings));
    let sources = read_sources(fields.get("sources"), &mut findings);
    let options = read_options(fields.get("targets"), known_targets, &mut findings);
    findings.into_result(targets.map(|targets| Manifest {
        targets,
        sources,
        options,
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
    findings: &mut Findings,
) -> Option<Vec<TargetId>> {
    let entries = table(project, findings);
    let location = project.key_location.clone();
    let fields = Fields::new(entries, location, &["targets"], &FORMAT, findings);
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
    Some(targets)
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
    let entries = match entry.table(&FORMAT) {
        Ok(entries) => entries,
        Err(error) => {
            findings.push(error);
            return None;
        }
    };
    let location = entry.key_location.clone();
    let fields = Fields::new(entries, location, &["path"], &FORMAT, findings);
    let path = fields.required("path", findings)?;
    match path.text(&FORMAT) {
        Ok(text) if text.replace('\\', "/").starts_with("//") => {
            findings.push(
                Diagnostic::error(
                    INVALID_VALUE,
                    "`path` no puede ser una ruta de red",
                    "copia el pack a una carpeta local o usa una fuente git",
                )
                .at(path.node.location.clone()),
            );
            None
        }
        Ok(text) if !text.trim().is_empty() => Some(Source::Path {
            path: text.to_owned(),
            location: path.node.location.clone(),
        }),
        Ok(_) => {
            findings.push(
                Diagnostic::error(
                    INVALID_VALUE,
                    "`path` está vacío",
                    "escribe la carpeta del pack, relativa a `hydor.toml`",
                )
                .at(path.node.location.clone()),
            );
            None
        }
        Err(error) => {
            findings.push(error);
            None
        }
    }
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
        let Source::Path { path, location } = &manifest.sources[&Name::parse("schemas").unwrap()];
        assert_eq!((path.as_str(), location.line), ("../schemas", 5));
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
                ("manifest.missing_field", 7, 1),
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
}
