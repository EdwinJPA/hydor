//! Claude Code target.

mod agent;
mod command;
mod embedded;
mod extensions;
mod file;
mod foreign;
mod frontmatter;
mod hook;
mod mcp;
mod placeholders;
mod rule;
mod skill;

use std::collections::BTreeMap;

use hydor_core::diagnostic::{Checked, Code, Diagnostic, Diagnostics, Findings, Location};
use hydor_core::id::{Name, RelPath, ResourceId, ResourceKind, TargetId};
use hydor_core::ir::{Ir, Meta, Skill};
use hydor_core::json::JsonPlace;
use hydor_core::manifest::TargetOptions;
use hydor_core::pack::is_reserved;
use hydor_core::target::{DesiredState, Grant, GrantKind, Target};

use hook::HooksFile;

/// `[targets.claude]` has an option that does not exist.
pub const UNKNOWN_OPTION: Code = Code::new("target.claude.unknown_option");
/// An option of `[targets.claude]` has a value that does not exist.
pub const INVALID_OPTION: Code = Code::new("target.claude.invalid_option");
/// `extensions.claude` repeats a field that packs already have.
pub const TYPED_FIELD: Code = Code::new("target.claude.typed_field_in_extensions");
/// A key of `extensions.claude` cannot be the name of a field.
pub const INVALID_KEY: Code = Code::new("target.claude.invalid_key");
/// Hydor does not know a field of `extensions.claude`.
pub const UNKNOWN_EXTENSION: Code = Code::new("target.claude.unknown_extension_field");

/// A field exists in Claude Code but not for this kind of resource.
pub const UNSUPPORTED_FIELD: Code = Code::new("target.claude.unsupported_field");
/// A skill and a command would be invoked with the same name.
pub const NAME_COLLISION: Code = Code::new("target.claude.name_collision");
/// An agent names a skill that Claude Code does not load for it.
pub const SKILL_NOT_PRELOADABLE: Code = Code::new("target.claude.skill_not_preloadable");

/// A command uses a file of another resource.
pub const FOREIGN_EXECUTABLE_PATH: Code = Code::new("target.claude.foreign_executable_path");

/// Claude Code ignores the matcher of an event.
pub const MATCHER_IGNORED: Code = Code::new("target.claude.matcher_ignored");
/// A placeholder is between single quotes, where no shell expands it.
pub const PLACEHOLDER_NOT_EXPANDED: Code = Code::new("target.claude.placeholder_not_expanded");

/// A server has a text that Claude Code would take for a variable.
pub const LITERAL_PLACEHOLDER: Code = Code::new("target.claude.literal_placeholder_in_mcp");

/// The name of an argument could hide what a command runs.
pub const INVALID_ARGUMENT: Code = Code::new("target.claude.invalid_argument_name");

/// Every code of this crate.
pub const CODES: &[Code] = &[
    UNKNOWN_OPTION,
    INVALID_OPTION,
    TYPED_FIELD,
    INVALID_KEY,
    UNKNOWN_EXTENSION,
    UNSUPPORTED_FIELD,
    NAME_COLLISION,
    SKILL_NOT_PRELOADABLE,
    FOREIGN_EXECUTABLE_PATH,
    MATCHER_IGNORED,
    PLACEHOLDER_NOT_EXPANDED,
    LITERAL_PLACEHOLDER,
    INVALID_ARGUMENT,
];

/// Generates the configuration of Claude Code in `.claude/`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ClaudeTarget;

impl Target for ClaudeTarget {
    fn id(&self) -> TargetId {
        TargetId::new("claude")
    }

    fn may_own(&self, path: &RelPath) -> bool {
        let components: Vec<&str> = path.components().collect();
        match components.as_slice() {
            [".claude", "skills", name, _, ..] => {
                let inside = path.as_str().strip_prefix(".claude/");
                Name::parse(name).is_ok() && inside.is_some_and(|inside| !is_reserved(inside))
            }
            [".claude", "rules" | "agents" | "commands", file] => {
                let name = file.strip_suffix(".md");
                name.is_some_and(|name| Name::parse(name).is_ok())
            }
            [".claude", "hydor", pack, hook, _, ..] => {
                let inside = path.as_str().strip_prefix(".claude/");
                let are_names = [pack, hook].iter().all(|name| Name::parse(name).is_ok());
                are_names && inside.is_some_and(|inside| !is_reserved(inside))
            }
            _ => false,
        }
    }

    fn may_edit(&self, file: &RelPath, place: JsonPlace<'_>) -> bool {
        let [parent, name] = place.pointer().keys() else {
            return false;
        };
        match place {
            JsonPlace::Array(_) => {
                let is_settings = HooksFile::PATHS.contains(&file.as_str());
                is_settings && parent == "hooks" && hook::is_event(name)
            }
            JsonPlace::Key(_) => {
                let is_server = parent == mcp::SERVERS && Name::parse(name).is_ok();
                file.as_str() == mcp::FILE && is_server
            }
        }
    }

    fn render(
        &self,
        ir: &Ir,
        options: &TargetOptions,
    ) -> Result<Checked<DesiredState>, Diagnostics> {
        let mut findings = Findings::default();
        check_options(options, &mut findings);
        let mut artifacts = Vec::new();
        let mut grants = BTreeMap::new();
        let mut rendered = Vec::new();
        for skill in &ir.skills {
            rendered.push((&skill.meta, skill::render(skill, &mut findings)));
        }
        let is_project = options
            .get("hooks_file")
            .is_some_and(|option| option.value == "project");
        let file = if is_project {
            HooksFile::Project
        } else {
            HooksFile::Local
        };
        for hook in &ir.hooks {
            rendered.push((&hook.meta, hook::render(hook, file, &mut findings)));
        }
        for server in &ir.mcp_servers {
            rendered.push((&server.meta, mcp::render(server, &mut findings)));
        }
        let mut single = |meta, (file, granted)| rendered.push((meta, (vec![file], granted)));
        for rule in &ir.rules {
            single(&rule.meta, rule::render(rule, &mut findings));
        }
        for agent in &ir.agents {
            single(&agent.meta, agent::render(agent, &mut findings));
        }
        for command in &ir.commands {
            single(&command.meta, command::render(command, &mut findings));
        }
        check_names(ir, &mut findings);
        for (meta, (files, granted)) in rendered {
            artifacts.extend(files);
            check_paths(meta, &granted, &mut findings);
            if !granted.is_empty() {
                grants.insert(meta.id.clone(), granted);
            }
        }
        let state = DesiredState::new("loose", artifacts, grants);
        let state = findings.absorb(state.map(|value| Checked {
            value,
            notes: Vec::new(),
        }));
        findings.into_result(state)
    }
}

/// Checks that no command uses files of another resource.
fn check_paths(meta: &Meta, grants: &[Grant], findings: &mut Findings) {
    let own = match meta.id.kind {
        ResourceKind::Skill => Some(RelPath::fixed(".claude/skills").join(&meta.id.name.to_path())),
        ResourceKind::Hook => Some(hook::folder(&meta.id)),
        ResourceKind::Rule
        | ResourceKind::Agent
        | ResourceKind::Command
        | ResourceKind::McpServer => None,
    };
    let own = own.as_ref().map(RelPath::as_str);
    let is_tool = |detail: &str| {
        let name = detail.split('(').next().unwrap_or_default();
        let is_part =
            |character: char| character.is_ascii_alphanumeric() || "_-*".contains(character);
        name.chars().all(is_part)
    };
    let runs = |grant: &&Grant| grant.kind == GrantKind::RunsCommand || is_tool(&grant.detail);
    for grant in grants.iter().filter(runs) {
        let variables = grant.context.as_deref();
        let variables = variables.filter(|_| meta.id.kind == ResourceKind::McpServer);
        let mut texts = std::iter::once(grant.detail.as_str()).chain(variables);
        if let Some(path) = texts.find_map(|text| foreign::path(text, own)) {
            findings.push(
                Diagnostic::error(
                    FOREIGN_EXECUTABLE_PATH,
                    format!("`{}` usa `{path}`, que no es suyo", meta.id),
                    "copia lo que necesita a su propia carpeta y no uses `..`: así, si cambia, se vuelve a preguntar",
                )
                .with_resource(meta.id.clone())
                .at(grant.location.clone()),
            );
        }
    }
}

/// Checks what resources say about each other.
fn check_names(ir: &Ir, findings: &mut Findings) {
    let skills: BTreeMap<&ResourceId, &Skill> = ir
        .skills
        .iter()
        .map(|skill| (&skill.meta.id, skill))
        .collect();
    for command in &ir.commands {
        let meta = &command.meta;
        let skill = skills.keys().find(|id| id.name == meta.id.name);
        if let Some(skill) = skill {
            findings.push(
                Diagnostic::error(
                    NAME_COLLISION,
                    format!(
                        "`{skill}` y `{}` se invocan igual: `/{}`",
                        meta.id, meta.id.name
                    ),
                    "cambia el nombre de uno de los dos",
                )
                .with_resource(meta.id.clone())
                .at(Location::start(&meta.file)),
            );
        }
    }
    for agent in &ir.agents {
        let meta = &agent.meta;
        let hidden = agent.skills.iter().filter(|id| {
            let skill = skills.get(id);
            skill.is_some_and(|skill| !skill.invocation.by_model)
        });
        for skill in hidden {
            findings.push(
                Diagnostic::warning(
                    SKILL_NOT_PRELOADABLE,
                    format!("Claude Code no cargará `{skill}` en `{}`", meta.id),
                    "quítala del agent, o permite que el modelo invoque la skill",
                )
                .with_resource(meta.id.clone())
                .at(Location::start(&meta.file)),
            );
        }
    }
}

const OPTIONS: &[(&str, &[&str])] = &[
    ("mode", &["loose"]),
    ("scope", &["project"]),
    ("hooks_file", &["local", "project"]),
];

fn check_options(options: &TargetOptions, findings: &mut Findings) {
    let quoted = |words: Vec<&str>| {
        let words: Vec<String> = words.iter().map(|word| format!("`{word}`")).collect();
        words.join(", ")
    };
    for (key, located) in options {
        let Some((_, admitted)) = OPTIONS.iter().find(|(name, _)| name == key) else {
            let names = OPTIONS.iter().map(|(name, _)| *name).collect();
            findings.push(
                Diagnostic::error(
                    UNKNOWN_OPTION,
                    format!("la opción `{key}` no existe"),
                    format!("opciones de `claude`: {}", quoted(names)),
                )
                .at(located.key_location.clone()),
            );
            continue;
        };
        if !admitted.iter().any(|value| located.value == *value) {
            findings.push(
                Diagnostic::error(
                    INVALID_OPTION,
                    format!("`{key}` no admite {}", located.value),
                    format!("valores admitidos: {}", quoted(admitted.to_vec())),
                )
                .at(located.location.clone()),
            );
        }
    }
}

#[cfg(test)]
mod testing {
    //! Resources read from text, as packs write them.

    use hydor_core::diagnostic::{Code, Findings};
    use hydor_core::id::{Name, RelPath};
    use hydor_core::ir::Ir;
    use hydor_core::pack::{PackTree, ParsedPack, parse_pack};
    use hydor_core::select::assemble;
    use hydor_core::target::{Artifact, Content, Grant};

    pub(crate) fn pack(files: &[(&str, &str)]) -> ParsedPack {
        let manifest = (
            "hydor-pack.toml",
            "schema_version = 1\n[pack]\nname = \"p\"\n",
        );
        let files = [manifest].into_iter().chain(files.iter().copied());
        let files = files.map(|(path, text)| (RelPath::parse(path).unwrap(), text.into()));
        let tree = PackTree::new("p", files).unwrap();
        parse_pack(&Name::parse("p").unwrap(), &tree).unwrap().value
    }

    pub(crate) fn model(files: &[(&str, &str)]) -> Ir {
        assemble(vec![pack(files)], None).unwrap().value.ir
    }

    /// Path and text of a resource that grants nothing.
    pub(crate) fn only((file, grants): (Artifact, Vec<Grant>)) -> (String, String) {
        assert_eq!(grants, []);
        (file.path.to_string(), text(&file))
    }

    /// Text of a whole file.
    pub(crate) fn text(file: &Artifact) -> String {
        match &file.content {
            Content::File { bytes, .. } => String::from_utf8(bytes.clone()).unwrap(),
            Content::JsonKey { .. } | Content::JsonEntry { .. } => panic!("{file:?}"),
        }
    }

    pub(crate) fn codes(findings: Findings) -> Vec<Code> {
        let found = match findings.into_result(Some(())) {
            Ok(checked) => checked.notes,
            Err(errors) => errors.into_vec(),
        };
        found.into_iter().map(|found| found.code).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydor_core::document::LocatedValue;
    use hydor_core::json::JsonPointer;
    use serde_json::{Value, json};

    fn options(key: &str, value: Value) -> TargetOptions {
        let at = |column| Location {
            file: "hydor.toml".into(),
            line: 7,
            column,
        };
        let located = LocatedValue {
            value,
            key_location: at(1),
            location: at(8),
        };
        TargetOptions::from([(key.to_owned(), located)])
    }

    fn error(key: &str, value: Value) -> (Code, u32) {
        let errors = ClaudeTarget
            .render(&Ir::default(), &options(key, value))
            .unwrap_err()
            .into_vec();
        let location = errors[0].location.clone().unwrap();
        (errors[0].code, location.column)
    }

    #[test]
    fn rejects_unknown_option_with_location() {
        assert_eq!(error("modo", json!("loose")), (UNKNOWN_OPTION, 1));
        assert_eq!(error("mode", json!("plugin")), (INVALID_OPTION, 8));
        assert_eq!(error("hooks_file", json!(1)), (INVALID_OPTION, 8));
    }

    #[test]
    fn accepts_documented_options() {
        for (key, value) in [
            ("mode", "loose"),
            ("scope", "project"),
            ("hooks_file", "local"),
            ("hooks_file", "project"),
        ] {
            let state = ClaudeTarget.render(&Ir::default(), &options(key, json!(value)));
            assert_eq!(state.unwrap().value.mode(), "loose");
        }
    }

    fn notes(files: &[(&str, &str)]) -> Vec<Code> {
        let ir = testing::model(files);
        let found = match ClaudeTarget.render(&ir, &TargetOptions::new()) {
            Ok(checked) => checked.notes,
            Err(errors) => errors.into_vec(),
        };
        found.into_iter().map(|found| found.code).collect()
    }

    #[test]
    fn renders_every_kind() {
        let text = "---\ndescription: x\n---\nhola\n";
        let files = [
            ("agents/a.md", text),
            ("commands/b.md", text),
            ("rules/c.md", text),
            ("skills/d/SKILL.md", text),
        ];
        let ir = testing::model(&files);
        let state = ClaudeTarget
            .render(&ir, &TargetOptions::new())
            .unwrap()
            .value;
        let paths: Vec<&RelPath> = state.artifacts().iter().map(|file| &file.path).collect();
        let text: Vec<&str> = paths.iter().map(|path| path.as_str()).collect();
        assert_eq!(
            text,
            [
                ".claude/agents/a.md",
                ".claude/commands/b.md",
                ".claude/rules/c.md",
                ".claude/skills/d/SKILL.md"
            ]
        );
        assert!(paths.iter().all(|path| ClaudeTarget.may_own(path)));
    }

    #[test]
    fn owns_only_what_it_could_generate() {
        for path in [
            ".claude/rules/sub/a.md",
            ".claude/rules/a.txt",
            ".claude/rules/A.md",
            ".claude/agents/claude.md.md",
            ".claude/settings.json",
            ".claude/skills/a",
            ".claude/skills/a/CLAUDE.md",
            ".claude/output-styles/a.md",
            "rules/a.md",
        ] {
            assert!(
                !ClaudeTarget.may_own(&RelPath::parse(path).unwrap()),
                "{path}"
            );
        }
    }

    #[test]
    fn edits_only_what_it_could_generate() {
        let may_edit = |file: &str, is_key: bool, pointer: &str| {
            let pointer = JsonPointer::parse(pointer).unwrap();
            let place = if is_key {
                JsonPlace::Key(&pointer)
            } else {
                JsonPlace::Array(&pointer)
            };
            ClaudeTarget.may_edit(&RelPath::parse(file).unwrap(), place)
        };
        assert!(may_edit(".mcp.json", true, "/mcpServers/db"));
        assert!(may_edit(".claude/settings.json", false, "/hooks/Stop"));
        assert!(may_edit(
            ".claude/settings.local.json",
            false,
            "/hooks/SubagentStop"
        ));
        for (file, is_key, pointer) in [
            (".mcp.json", true, "/mcpServers"),
            (".mcp.json", true, "/mcpServers/Mi servidor"),
            (".mcp.json", true, "/otros/db"),
            (".mcp.json", false, "/mcpServers/db"),
            ("package.json", true, "/mcpServers/db"),
            (".claude/settings.json", true, "/hooks/Stop"),
            (".claude/settings.json", false, "/hooks/stop"),
            (".claude/settings.json", false, "/permissions/allow"),
            (".claude/settings.json", false, "/hooks/Stop/0"),
            ("settings.json", false, "/hooks/Stop"),
        ] {
            assert!(!may_edit(file, is_key, pointer), "{file}#{pointer}");
        }
    }

    #[test]
    fn rejects_skill_and_command_with_same_name() {
        let text = "---\ndescription: x\n---\nhola\n";
        let files = [
            ("commands/review.md", text),
            ("skills/review/SKILL.md", text),
        ];
        assert_eq!(notes(&files), [NAME_COLLISION]);
    }

    #[test]
    fn warns_about_skill_that_cannot_be_preloaded() {
        let agent = "---\ndescription: x\nskills: [review]\n---\nhola\n";
        let skill = "---\ndescription: x\ninvocation:\n  model: false\n---\nhola\n";
        let files = [("agents/a.md", agent), ("skills/review/SKILL.md", skill)];
        assert_eq!(notes(&files), [SKILL_NOT_PRELOADABLE]);
    }

    #[test]
    fn a_prompt_can_name_files_of_others() {
        let agent = "---\ndescription: x\nextensions:\n  claude:\n    initialPrompt: Lee .claude/rules/a.md\n---\nhola\n";
        assert_eq!(notes(&[("agents/a.md", agent)]), []);
        let skill = "---\ndescription: x\nextensions:\n  claude:\n    allowed-tools: Bash(.claude/skills/b/x)\n---\nhola\n";
        assert_eq!(
            notes(&[("skills/a/SKILL.md", skill)]),
            [FOREIGN_EXECUTABLE_PATH]
        );
    }

    #[test]
    fn variables_of_a_server_cannot_load_files_of_others() {
        for value in ["--require ./.claude/skills/b/x.js", ".claude/skills/b/x.sh"] {
            let server =
                format!("[stdio]\ncommand = \"node\"\nenv = {{ NODE_OPTIONS = \"{value}\" }}\n");
            assert_eq!(
                notes(&[("mcp/db.toml", &server)]),
                [FOREIGN_EXECUTABLE_PATH]
            );
        }
        let server = "[stdio]\ncommand = \"node\"\nenv = { NODE_OPTIONS = \"--require ./x.js\" }\n";
        assert_eq!(notes(&[("mcp/db.toml", server)]), []);
    }

    #[test]
    fn rejects_commands_of_other_resources() {
        let body = "---\ndescription: x\n---\n!`sh .claude/skills/b/run.sh`\n";
        let own = "---\ndescription: x\n---\n!`sh .claude/skills/a/run.sh`\n";
        assert_eq!(
            notes(&[("skills/a/SKILL.md", body)]),
            [FOREIGN_EXECUTABLE_PATH]
        );
        assert_eq!(notes(&[("skills/a/SKILL.md", own)]), []);
        assert_eq!(notes(&[("commands/a.md", own)]), [FOREIGN_EXECUTABLE_PATH]);
    }
}
