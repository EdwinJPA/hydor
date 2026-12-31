//! Resources written in Markdown: rules, skills, agents and commands.

use std::collections::BTreeMap;

use super::markdown::{CODES, Markdown, split};
use super::{
    EMPTY_BODY, INVALID_GLOB, INVALID_NAME, INVALID_VALUE, MISSING_SKILL_FILE, NAME_MISMATCH,
    PackTree, UNEXPECTED_FILE,
};
use crate::diagnostic::{Diagnostic, Findings, Location};
use crate::document::{Entry, Fields, LocatedValue, NodeValue, SourceText};
use crate::id::{Name, RelPath, ResourceId, ResourceKind};
use crate::ir::{Agent, Asset, Command, Glob, Invocation, Meta, RawRef, Rule, Skill};

/// Reads the resources of a pack. Each one reports all its problems and does not stop the others.
pub(super) struct Reader<'a> {
    pub(super) pack: &'a Name,
    pub(super) tree: &'a PackTree,
}

/// A resource while it is being read.
struct Draft<'a> {
    id: &'a ResourceId,
    file: String,
    fields: Fields<'a>,
    body: String,
    body_location: Location,
}

type Files<'a> = Vec<(RelPath, &'a Vec<u8>)>;

impl Reader<'_> {
    pub(super) fn rules(&self, findings: &mut Findings) -> Vec<Rule> {
        self.single_files(ResourceKind::Rule, "rules", findings, |draft, own| {
            let paths = draft.fields.get("paths");
            let paths = paths.map(|entry| read_globs(entry, own));
            Some(Rule {
                paths: paths.unwrap_or_default(),
                body: draft.body.clone(),
                meta: draft.meta(None, own),
            })
        })
    }

    pub(super) fn commands(&self, findings: &mut Findings) -> Vec<Command> {
        self.single_files(ResourceKind::Command, "commands", findings, |draft, own| {
            let hint = draft.fields.get("argument_hint");
            let hint = hint.and_then(|entry| own.keep(entry.text(&CODES)));
            Some(Command {
                argument_hint: hint.map(str::to_owned),
                body: draft.body.clone(),
                body_location: draft.body_location.clone(),
                meta: draft.meta(None, own),
            })
        })
    }

    pub(super) fn agents(&self, findings: &mut Findings) -> Vec<Agent<RawRef>> {
        self.single_files(ResourceKind::Agent, "agents", findings, |draft, own| {
            let model = draft.fields.get("model");
            let model = model.and_then(|entry| own.keep(entry.text(&CODES)));
            let skills = draft.references("skills", own);
            let description = draft.required_description(own);
            if draft.body.trim().is_empty() {
                own.push(
                    Diagnostic::error(
                        EMPTY_BODY,
                        "el agent no tiene instrucciones",
                        "escribe su prompt debajo del frontmatter",
                    )
                    .at(draft.body_location.clone()),
                );
            }
            Some(Agent {
                model: model.map(str::to_owned),
                skills,
                prompt: draft.body.clone(),
                meta: draft.meta(description, own),
            })
        })
    }

    pub(super) fn skills(&self, findings: &mut Findings) -> Vec<Skill> {
        let folders = self.skill_folders(findings);
        let skills = folders.into_iter().filter_map(|(folder, files)| {
            let path = format!("skills/{folder}");
            let id = self.identify(ResourceKind::Skill, folder, &path, findings)?;
            let mut own = Findings::default();
            let main = files.iter().find(|(path, _)| path.as_str() == "SKILL.md");
            let skill = match main {
                Some((_, bytes)) => {
                    let known = ["name", "description", "invocation", "extensions"];
                    let path = format!("{path}/SKILL.md");
                    self.read(&id, &path, bytes, &known, &mut own, |draft, own| {
                        Some(read_skill(draft, &files, own))
                    })
                }
                None => {
                    own.push(
                        Diagnostic::error(
                            MISSING_SKILL_FILE,
                            format!("la skill `{folder}` no tiene `SKILL.md`"),
                            "crea `SKILL.md` en su carpeta",
                        )
                        .at(Location::start(self.tree.display(&path))),
                    );
                    None
                }
            };
            findings.absorb_for(own, &id);
            skill
        });
        skills.collect()
    }

    fn skill_folders(&self, findings: &mut Findings) -> BTreeMap<&str, Files<'_>> {
        let mut folders: BTreeMap<&str, Files<'_>> = BTreeMap::new();
        for (path, inside, bytes) in self.inside("skills") {
            let parts = inside.split_once('/');
            match parts.map(|(folder, file)| (folder, RelPath::parse(file))) {
                Some((folder, Ok(file))) => folders.entry(folder).or_default().push((file, bytes)),
                _ => findings.push(
                    Diagnostic::error(
                        UNEXPECTED_FILE,
                        "este archivo no forma parte de ninguna skill",
                        "ponlo en `skills/<nombre>/` o fuera de `skills/`",
                    )
                    .at(Location::start(self.tree.display(path))),
                ),
            }
        }
        folders
    }

    /// Files under a folder: whole path, path inside the folder and content.
    fn inside(&self, folder: &'static str) -> impl Iterator<Item = (&str, &str, &Vec<u8>)> {
        self.tree.files.iter().filter_map(move |(path, bytes)| {
            let inside = path.as_str().strip_prefix(folder)?.strip_prefix('/')?;
            Some((path.as_str(), inside, bytes))
        })
    }

    /// Reads the resources of a kind that has one file each.
    fn single_files<T>(
        &self,
        kind: ResourceKind,
        folder: &'static str,
        findings: &mut Findings,
        read: impl Fn(Draft<'_>, &mut Findings) -> Option<T>,
    ) -> Vec<T> {
        let known: &[&str] = match kind {
            ResourceKind::Rule => &["name", "description", "paths", "extensions"],
            ResourceKind::Command => &["name", "description", "argument_hint", "extensions"],
            ResourceKind::Agent => &["name", "description", "model", "skills", "extensions"],
            ResourceKind::Skill => &[],
        };
        let mut resources = Vec::new();
        for (path, inside, bytes) in self.inside(folder) {
            let name = inside
                .strip_suffix(".md")
                .filter(|name| !name.contains('/'));
            let Some(name) = name else {
                findings.push(
                    Diagnostic::error(
                        UNEXPECTED_FILE,
                        format!("en `{folder}/` solo puede haber archivos `.md`, sin subcarpetas"),
                        "muévelo a su sitio o sácalo de esa carpeta",
                    )
                    .at(Location::start(self.tree.display(path))),
                );
                continue;
            };
            if let Some(id) = self.identify(kind, name, path, findings) {
                let mut own = Findings::default();
                resources.extend(self.read(&id, path, bytes, known, &mut own, &read));
                findings.absorb_for(own, &id);
            }
        }
        resources
    }

    fn identify(
        &self,
        kind: ResourceKind,
        name: &str,
        path: &str,
        findings: &mut Findings,
    ) -> Option<ResourceId> {
        let Ok(valid) = Name::parse(name) else {
            findings.push(
                Diagnostic::error(
                    INVALID_NAME,
                    format!("`{name}` no es un nombre válido"),
                    "usa minúsculas, números y guiones, por ejemplo `mi-recurso`",
                )
                .at(Location::start(self.tree.display(path))),
            );
            return None;
        };
        Some(ResourceId {
            pack: self.pack.clone(),
            kind,
            name: valid,
        })
    }

    fn read<T>(
        &self,
        id: &ResourceId,
        path: &str,
        bytes: &[u8],
        known: &[&str],
        own: &mut Findings,
        read: impl FnOnce(Draft<'_>, &mut Findings) -> Option<T>,
    ) -> Option<T> {
        let source: SourceText = own.keep(self.tree.text(path, bytes))?;
        let Markdown {
            entries,
            body,
            body_location,
        } = own.keep(split(&source))?;
        let start = Location::start(&source.file);
        let fields = Fields::new(&entries, start, known, &CODES, own);
        if let Some(entry) = fields.get("name") {
            own.keep(check_name(entry, id));
        }
        let draft = Draft {
            id,
            file: source.file,
            fields,
            body,
            body_location,
        };
        read(draft, own)
    }
}

impl Draft<'_> {
    fn meta(&self, description: Option<String>, own: &mut Findings) -> Meta {
        let written = self.fields.get("description");
        let written = written.filter(|_| description.is_none());
        let written = written.and_then(|entry| own.keep(entry.text(&CODES)));
        let extensions = self.fields.get("extensions");
        let extensions = extensions.and_then(|entry| own.keep(read_extensions(entry)));
        Meta {
            id: self.id.clone(),
            description: description.or(written.map(str::to_owned)),
            file: self.file.clone(),
            extensions: extensions.unwrap_or_default(),
        }
    }

    fn required_description(&self, own: &mut Findings) -> Option<String> {
        let entry = self.fields.required("description", own)?;
        let text = own.keep(entry.text(&CODES))?;
        if text.trim().is_empty() {
            let missing = self.fields.missing("description");
            own.push(missing.at(entry.node.location.clone()));
        }
        Some(text.to_owned())
    }

    fn references(&self, key: &str, own: &mut Findings) -> Vec<RawRef> {
        let Some(entry) = self.fields.get(key) else {
            return Vec::new();
        };
        texts(entry, own)
            .into_iter()
            .map(|(text, location)| RawRef {
                text: text.to_owned(),
                location: location.clone(),
            })
            .collect()
    }
}

fn read_skill(draft: Draft<'_>, files: &Files<'_>, own: &mut Findings) -> Skill {
    let invocation = draft.fields.get("invocation").and_then(|entry| {
        let read = read_invocation(entry, own);
        own.keep(read)
    });
    let description = draft.required_description(own);
    let assets = files.iter().filter(|(path, _)| path.as_str() != "SKILL.md");
    Skill {
        meta: draft.meta(description, own),
        body: draft.body,
        body_location: draft.body_location,
        assets: assets
            .map(|(path, bytes)| Asset {
                path: path.clone(),
                bytes: (*bytes).clone(),
            })
            .collect(),
        invocation: invocation.unwrap_or(DEFAULT_INVOCATION),
    }
}

fn check_name(entry: &Entry, id: &ResourceId) -> Result<(), Diagnostic> {
    let text = entry.text(&CODES)?;
    if text == id.name.as_str() {
        return Ok(());
    }
    Err(Diagnostic::error(
        NAME_MISMATCH,
        format!(
            "`name` es `{text}` y su archivo o carpeta se llama `{}`",
            id.name
        ),
        "usa el mismo nombre en los dos sitios",
    )
    .at(entry.node.location.clone()))
}

const DEFAULT_INVOCATION: Invocation = Invocation {
    by_user: true,
    by_model: true,
};

fn read_invocation(entry: &Entry, own: &mut Findings) -> Result<Invocation, Diagnostic> {
    let entries = entry.table(&CODES)?;
    let location = entry.key_location.clone();
    let fields = Fields::new(entries, location, &["user", "model"], &CODES, own);
    let read = |key| {
        fields
            .get(key)
            .map_or(Ok(true), |entry| entry.boolean(&CODES))
    };
    Ok(Invocation {
        by_user: read("user")?,
        by_model: read("model")?,
    })
}

/// Texts of a list, with their position.
fn texts<'a>(entry: &'a Entry, own: &mut Findings) -> Vec<(&'a str, &'a Location)> {
    let nodes = own.keep(entry.list(&CODES)).unwrap_or_default();
    let mut texts = Vec::new();
    for node in nodes {
        match &node.value {
            NodeValue::Text(text) => texts.push((text.as_str(), &node.location)),
            _ => own.push(
                Diagnostic::error(
                    INVALID_VALUE,
                    format!("cada elemento de `{}` tiene que ser texto", entry.key),
                    "escríbelo entre comillas",
                )
                .at(node.location.clone()),
            ),
        }
    }
    texts
}

fn read_globs(entry: &Entry, own: &mut Findings) -> Vec<Glob> {
    let mut globs = Vec::new();
    for (text, location) in texts(entry, own) {
        match Glob::parse(text) {
            Some(glob) => globs.push(glob),
            None => own.push(
                Diagnostic::error(
                    INVALID_GLOB,
                    format!("`{text}` no es un patrón de rutas válido"),
                    "usa rutas relativas al proyecto con `/`, por ejemplo `src/**/*.rs`",
                )
                .at(location.clone()),
            ),
        }
    }
    globs
}

fn read_extensions(
    entry: &Entry,
) -> Result<BTreeMap<String, BTreeMap<String, LocatedValue>>, Diagnostic> {
    let targets = entry.table(&CODES)?.iter().map(|target| {
        let values = target.table(&CODES)?.iter();
        let values = values.map(|field| (field.key.clone(), field.located()));
        Ok((target.key.clone(), values.collect()))
    });
    targets.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::{Checked, Diagnostics};
    use crate::pack::{ParsedPack, parse_pack};

    fn parse(files: &[(&str, &str)]) -> Result<Checked<ParsedPack>, Diagnostics> {
        let manifest = (
            "hydor-pack.toml",
            "schema_version = 1\n[pack]\nname = \"p\"\n",
        );
        let files = [manifest].into_iter().chain(files.iter().copied());
        let files = files.map(|(path, text)| (RelPath::parse(path).unwrap(), text.into()));
        parse_pack(
            &Name::parse("p").unwrap(),
            &PackTree::new("p", files).unwrap(),
        )
    }

    fn found(files: &[(&str, &str)]) -> Vec<String> {
        let errors = parse(files).unwrap_err().into_vec().into_iter();
        let errors = errors.map(|error| {
            let at = error.location.unwrap();
            format!("{} {}:{}:{}", error.code, at.file, at.line, at.column)
        });
        errors.collect()
    }

    #[test]
    fn reads_rule_with_paths() {
        let text = "---\ndescription: Capas\npaths:\n  - \"src/domain/**\"\n  - '*.{ts,tsx}'\n---\nTexto\n";
        let pack = parse(&[("rules/capas.md", text)]).unwrap().value;
        let rule = &pack.rules[0];
        assert_eq!(rule.meta.id.to_string(), "p:rule/capas");
        assert_eq!(rule.meta.description.as_deref(), Some("Capas"));
        let paths: Vec<&str> = rule.paths.iter().map(Glob::as_str).collect();
        assert_eq!(paths, ["src/domain/**", "*.{ts,tsx}"]);
        assert_eq!(rule.body, "Texto\n");
    }

    #[test]
    fn reads_rule_without_frontmatter() {
        let pack = parse(&[("rules/a.md", "Solo texto\n")]).unwrap().value;
        assert_eq!(pack.rules[0].body, "Solo texto\n");
        assert!(pack.rules[0].paths.is_empty());
    }

    #[test]
    fn rejects_invalid_globs() {
        for glob in ["", "/etc/**", "../x", "a/../b", "a\\\\b", "a\\nb"] {
            let text = format!("---\npaths: [\"{glob}\"]\n---\nx\n");
            assert_eq!(
                found(&[("rules/a.md", &text)]),
                ["pack.invalid_glob p/rules/a.md:2:9"],
                "{glob}"
            );
        }
        let text = "---\npaths: src/**\n---\nx\n";
        assert_eq!(
            found(&[("rules/a.md", text)]),
            ["pack.invalid_value p/rules/a.md:2:8"]
        );
    }

    #[test]
    fn reads_command_with_argument_hint() {
        let text = "---\ndescription: Notas\nargument_hint: \"[tag]\"\n---\nLee $ARGUMENTS\n";
        let pack = parse(&[("commands/notas.md", text)]).unwrap().value;
        let command = &pack.commands[0];
        assert_eq!(command.meta.id.to_string(), "p:command/notas");
        assert_eq!(command.argument_hint.as_deref(), Some("[tag]"));
        assert_eq!(
            (command.body.as_str(), command.body_location.line),
            ("Lee $ARGUMENTS\n", 5)
        );
    }

    #[test]
    fn rejects_files_that_cannot_be_a_resource() {
        assert_eq!(
            found(&[
                ("agents/notas.txt", "x"),
                ("commands/git/commit.md", "x"),
                ("rules/Mal.md", "x"),
                ("rules/a.md", "---\nname: b\notro: 1\n---\n"),
            ]),
            [
                "pack.unexpected_file p/agents/notas.txt:1:1",
                "pack.unexpected_file p/commands/git/commit.md:1:1",
                "pack.invalid_name p/rules/Mal.md:1:1",
                "pack.name_mismatch p/rules/a.md:2:7",
                "pack.unknown_field p/rules/a.md:3:1",
            ]
        );
    }

    #[test]
    fn reads_agent() {
        let text = "---\nname: reviewer\ndescription: Revisa\nmodel: sonnet\nskills: [review, \"h:skill/x\"]\n---\nEres\n";
        let pack = parse(&[("agents/reviewer.md", text)]).unwrap().value;
        let agent = &pack.agents[0];
        assert_eq!(agent.meta.id.to_string(), "p:agent/reviewer");
        assert_eq!(
            (agent.model.as_deref(), agent.prompt.as_str()),
            (Some("sonnet"), "Eres\n")
        );
        let skills: Vec<(&str, u32, u32)> = agent
            .skills
            .iter()
            .map(|raw| (raw.text.as_str(), raw.location.line, raw.location.column))
            .collect();
        assert_eq!(skills, [("review", 5, 10), ("h:skill/x", 5, 18)]);
    }

    #[test]
    fn rejects_incomplete_agents() {
        assert_eq!(
            found(&[
                ("agents/a.md", "---\ndescription: x\n---\n \n"),
                ("agents/b.md", "---\nskills: [1]\n---\nx\n"),
            ]),
            [
                "pack.empty_body p/agents/a.md:4:1",
                "pack.missing_field p/agents/b.md:1:1",
                "pack.invalid_value p/agents/b.md:2:10",
            ]
        );
    }

    #[test]
    fn mcp_servers_are_not_ready_yet() {
        let text = "---\ndescription: x\nmcp_servers: [db]\n---\nx\n";
        assert_eq!(
            found(&[("agents/a.md", text)]),
            ["pack.unknown_field p/agents/a.md:3:1"]
        );
    }
}
