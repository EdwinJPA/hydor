//! Hooks: one entry of `settings.local.json` or `settings.json`, and its files in `.claude/hydor/`.

use hydor_core::diagnostic::{Diagnostic, Findings, Location};
use hydor_core::id::RelPath;
use hydor_core::ir::{Hook, HookEvent, HookRun, ShellKind};
use hydor_core::json::JsonPointer;
use hydor_core::target::{Artifact, Content, Grant, GrantKind, Visibility};
use serde_json::{Map, Value, json};

use crate::extensions::{self, shown_word};
use crate::placeholders::{Roots, in_exec, in_shell};
use crate::{INVALID_KEY, MATCHER_IGNORED, PLACEHOLDER_NOT_EXPANDED};

/// Events that run always, whatever the matcher says.
const WITHOUT_MATCHER: &[&str] = &[
    "CwdChanged",
    "MessageDisplay",
    "PostToolBatch",
    "Stop",
    "TaskCompleted",
    "TaskCreated",
    "TeammateIdle",
    "UserPromptSubmit",
    "WorktreeCreate",
    "WorktreeRemove",
];

/// Where the hooks go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HooksFile {
    /// Settings of one person.
    Local,
    /// Settings that the team commits.
    Project,
}

impl HooksFile {
    /// Every file where hooks can be.
    pub(crate) const PATHS: &[&str] = &[".claude/settings.local.json", ".claude/settings.json"];

    fn path(self) -> RelPath {
        RelPath::fixed(match self {
            Self::Local => ".claude/settings.local.json",
            Self::Project => ".claude/settings.json",
        })
    }

    fn visibility(self) -> Visibility {
        match self {
            Self::Local => Visibility::Private,
            Self::Project => Visibility::Shared,
        }
    }
}

/// Folder with the files of a hook.
pub(crate) fn folder(hook: &hydor_core::id::ResourceId) -> RelPath {
    let folder = RelPath::fixed(".claude/hydor").join(&hook.pack.to_path());
    folder.join(&hook.name.to_path())
}

/// Whether a text can be the name of an event.
pub(crate) fn is_event(text: &str) -> bool {
    let starts_well = text.starts_with(|first: char| first.is_ascii_uppercase());
    starts_well
        && text
            .chars()
            .all(|character| character.is_ascii_alphanumeric())
}

/// Entry and files of a hook, and what it grants.
pub(crate) fn render(
    hook: &Hook,
    file: HooksFile,
    findings: &mut Findings,
) -> (Vec<Artifact>, Vec<Grant>) {
    let meta = &hook.meta;
    let (extensions, mut grants) = extensions::read(meta, &extensions::HOOK, findings);
    let folder = folder(&meta.id);
    let roots = Roots {
        pack: format!("${{CLAUDE_PROJECT_DIR}}/{folder}"),
        project: "${CLAUDE_PROJECT_DIR}".to_owned(),
    };
    let mut handler = Map::new();
    handler.insert("type".to_owned(), "command".into());
    let mut shell = None;
    let shown = match &hook.run {
        HookRun::Shell {
            command,
            shell: kind,
        } => {
            let Some(command) = in_shell(command, &roots, *kind) else {
                findings.push(
                    Diagnostic::error(
                        PLACEHOLDER_NOT_EXPANDED,
                        "hay un placeholder entre comillas simples, donde ningún shell lo expande",
                        "usa comillas dobles, o ninguna: Hydor ya entrecomilla las rutas",
                    )
                    .with_resource(meta.id.clone())
                    .at(hook.location.clone()),
                );
                return (Vec::new(), Vec::new());
            };
            shell = kind.map(|kind| match kind {
                ShellKind::Bash => "bash",
                ShellKind::PowerShell => "powershell",
            });
            if let Some(shell) = shell {
                handler.insert("shell".to_owned(), shell.into());
            }
            handler.insert("command".to_owned(), command.as_str().into());
            command
        }
        HookRun::Exec { program, args } => {
            let program = in_exec(program, &roots);
            let args: Vec<String> = args.iter().map(|arg| in_exec(arg, &roots)).collect();
            handler.insert("command".to_owned(), program.as_str().into());
            handler.insert("args".to_owned(), args.as_slice().into());
            let words = std::iter::once(&program).chain(&args);
            let words: Vec<String> = words.map(|word| shown_word(word)).collect();
            words.join(" ")
        }
    };
    if let Some(timeout) = hook.timeout {
        handler.insert("timeout".to_owned(), timeout.get().into());
    }
    let event = extensions.iter().find(|(key, _)| key == "event");
    let event = match event {
        Some((_, value)) => {
            let event = value.as_str().filter(|event| is_event(event));
            event.map(str::to_owned).or_else(|| {
                findings.push(invalid_event(hook));
                None
            })
        }
        None => Some(neutral_event(hook.event).to_owned()),
    };
    let Some(event) = event else {
        return (Vec::new(), Vec::new());
    };
    let extensions = extensions.into_iter().filter(|(key, _)| key != "event");
    handler.extend(extensions);

    let mut entry = Map::new();
    if let Some(matcher) = &hook.matcher {
        if WITHOUT_MATCHER.contains(&event.as_str()) {
            findings.push(
                Diagnostic::warning(
                    MATCHER_IGNORED,
                    format!(
                        "Claude Code ignora `matcher` en `{event}`: el hook se ejecutará siempre"
                    ),
                    "quítalo",
                )
                .with_resource(meta.id.clone())
                .at(Location::start(&meta.file)),
            );
        }
        entry.insert("matcher".to_owned(), matcher.as_str().into());
    }
    entry.insert("hooks".to_owned(), json!([handler]));
    let when = extensions::moment(&event, hook.matcher.as_deref());
    grants.insert(
        0,
        Grant {
            kind: GrantKind::RunsCommand,
            detail: shown,
            context: Some(match &hook.run {
                HookRun::Shell { .. } => {
                    format!("{when}, {}", extensions::shown_shell(shell))
                }
                HookRun::Exec { .. } => when,
            }),
            location: hook.location.clone(),
        },
    );
    let settings = Artifact {
        resource: meta.id.clone(),
        visibility: file.visibility(),
        path: file.path(),
        source: Location::start(&meta.file),
        content: Content::JsonEntry {
            array: JsonPointer::new(["hooks", event.as_str()]),
            value: Value::Object(entry),
        },
    };
    let pack_folder = meta.file.strip_suffix("hook.toml").unwrap_or_default();
    let files = hook.assets.iter().map(|asset| Artifact {
        resource: meta.id.clone(),
        visibility: Visibility::Private,
        path: folder.join(&asset.path),
        source: Location::start(format!("{pack_folder}{}", asset.path)),
        content: Content::File {
            bytes: asset.bytes.clone(),
            executable: true,
        },
    });
    (std::iter::once(settings).chain(files).collect(), grants)
}

fn neutral_event(event: HookEvent) -> &'static str {
    match event {
        HookEvent::SessionStart => "SessionStart",
        HookEvent::UserPromptSubmit => "UserPromptSubmit",
        HookEvent::PreToolUse => "PreToolUse",
        HookEvent::PostToolUse => "PostToolUse",
        HookEvent::Stop => "Stop",
    }
}

fn invalid_event(hook: &Hook) -> Diagnostic {
    let claude = hook.meta.extensions.get("claude");
    let location = claude.and_then(|fields| fields.get("event"));
    let location = location.map_or(&hook.location, |event| &event.location);
    Diagnostic::error(
        INVALID_KEY,
        "`event` no puede ser un evento de Claude Code",
        "escríbelo como en su documentación, por ejemplo `SubagentStop`",
    )
    .with_resource(hook.meta.id.clone())
    .at(location.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{codes, model};
    use hydor_core::diagnostic::Code;

    fn hook(text: &str) -> Hook {
        let files = [("hooks/h/hook.toml", text), ("hooks/h/check.sh", "ls\n")];
        model(&files).hooks.remove(0)
    }

    /// Array, entry and grants of a hook without errors.
    fn entry(text: &str) -> (String, Value, Vec<Grant>) {
        let mut findings = Findings::default();
        let (artifacts, grants) = render(&hook(text), HooksFile::Local, &mut findings);
        assert_eq!(codes(findings), []);
        let mut artifacts = artifacts.into_iter();
        let first = artifacts.next().unwrap();
        assert_eq!(first.path.as_str(), ".claude/settings.local.json");
        let Content::JsonEntry { array, value } = first.content else {
            panic!("{:?}", first.content)
        };
        (array.to_string(), value, grants)
    }

    fn found(text: &str) -> Vec<Code> {
        let mut findings = Findings::default();
        let _ = render(&hook(text), HooksFile::Local, &mut findings);
        codes(findings)
    }

    #[test]
    fn renders_shell_hook() {
        let text = "event = \"post_tool_use\"\nmatcher = \"Edit|Write\"\ntimeout = 60\n\
                    [run]\nshell = \"bash\"\ncommand = \"cargo fmt --all\"\n";
        let (array, value, grants) = entry(text);
        let context = grants[0].context.as_deref();
        assert_eq!(
            context,
            Some("evento PostToolUse, matcher Edit|Write, shell bash")
        );
        assert_eq!(array, "/hooks/PostToolUse");
        let handler = json!({
            "type": "command", "command": "cargo fmt --all", "shell": "bash", "timeout": 60
        });
        let expected = json!({"matcher": "Edit|Write", "hooks": [handler]});
        assert_eq!(value, expected);
        let (_, value, _) = entry("event = \"stop\"\nrun.command = \"ls\"\n");
        let expected = json!({"hooks": [{"type": "command", "command": "ls"}]});
        assert_eq!(value, expected);
    }

    #[test]
    fn renders_exec_hook() {
        let text = "event = \"pre_tool_use\"\n[run]\nprogram = \"bash\"\n\
                    args = [\"${pack_root}/check.sh\", \"--strict\"]\n";
        let (_, value, _) = entry(text);
        let script = "${CLAUDE_PROJECT_DIR}/.claude/hydor/p/h/check.sh";
        let handler = json!({"type": "command", "command": "bash", "args": [script, "--strict"]});
        assert_eq!(value, json!({"hooks": [handler]}));
        let (_, value, _) = entry("event = \"stop\"\nrun.program = \"ls\"\n");
        assert_eq!(value["hooks"][0]["args"], json!([]));
    }

    #[test]
    fn installs_executable_files() {
        let hook = hook("event = \"stop\"\nrun.command = \"ls\"\n");
        let (artifacts, _) = render(&hook, HooksFile::Local, &mut Findings::default());
        let script = &artifacts[1];
        assert_eq!(script.path.as_str(), ".claude/hydor/p/h/check.sh");
        assert_eq!(script.visibility, Visibility::Private);
        let bytes = b"ls\n".to_vec();
        let executable = true;
        assert_eq!(script.content, Content::File { bytes, executable });
    }

    #[test]
    fn follows_the_chosen_file() {
        let hook = hook("event = \"stop\"\nrun.command = \"ls\"\n");
        let (artifacts, _) = render(&hook, HooksFile::Project, &mut Findings::default());
        assert_eq!(artifacts[0].path.as_str(), ".claude/settings.json");
        assert_eq!(artifacts[0].visibility, Visibility::Shared);
        assert_eq!(artifacts[1].visibility, Visibility::Private);
    }

    #[test]
    fn quotes_paths_in_shell() {
        let run = |command: &str| {
            let text =
                format!("event = \"stop\"\n[run]\nshell = \"bash\"\ncommand = '''{command}'''\n");
            entry(&text).1["hooks"][0]["command"].clone()
        };
        assert_eq!(
            run("cd ${project_dir} && ls"),
            "cd \"${CLAUDE_PROJECT_DIR}\" && ls"
        );
        assert_eq!(
            run("sh ${pack_root}/check.sh -x"),
            "sh \"${CLAUDE_PROJECT_DIR}/.claude/hydor/p/h/check.sh\" -x"
        );
    }

    #[test]
    fn uses_claude_event() {
        let text = "event = \"stop\"\nrun.command = \"ls\"\n\
                    [extensions.claude]\nevent = \"SubagentStop\"\nasync = true\n";
        let (array, value, _) = entry(text);
        assert_eq!(array, "/hooks/SubagentStop");
        let handler = json!({"type": "command", "command": "ls", "async": true});
        assert_eq!(value, json!({"hooks": [handler]}));
        for event in ["\"\"", "\"a/b\"", "\"stop\"", "3"] {
            let text = format!(
                "event = \"stop\"\nrun.command = \"ls\"\n[extensions.claude]\nevent = {event}\n"
            );
            assert_eq!(found(&text), [INVALID_KEY], "{event}");
        }
    }

    #[test]
    fn grant_shows_rendered_command() {
        let (_, _, grants) =
            entry("event = \"stop\"\n[run]\ncommand = \"sh ${pack_root}/check.sh\"\n");
        assert_eq!(grants.len(), 1);
        assert_eq!(grants[0].kind, GrantKind::RunsCommand);
        let script = "${CLAUDE_PROJECT_DIR}/.claude/hydor/p/h/check.sh";
        assert_eq!(grants[0].detail, format!("sh \"{script}\""));
        assert_eq!(
            (grants[0].location.line, grants[0].location.column),
            (3, 11)
        );
        let text = "event = \"stop\"\n[run]\nprogram = \"bash\"\n\
                    args = [\"${pack_root}/check.sh\", \"a b\", \"\", \"c\\\"d\"]\n";
        let (_, _, grants) = entry(text);
        assert_eq!(
            grants[0].detail,
            format!("bash {script} \"a b\" \"\" \"c\\\"d\"")
        );
    }

    #[test]
    fn rejects_typed_field_in_hook_extensions() {
        for field in [
            "type", "command", "args", "timeout", "shell", "matcher", "hooks",
        ] {
            let text = format!(
                "event = \"stop\"\nrun.command = \"ls\"\n[extensions.claude]\n{field} = \"x\"\n"
            );
            assert_eq!(found(&text), [crate::TYPED_FIELD], "{field}");
        }
        let text = "event = \"stop\"\nrun.command = \"ls\"\n[extensions.claude]\nonce = true\n";
        assert_eq!(found(text), [crate::UNSUPPORTED_FIELD]);
    }

    #[test]
    fn unknown_extension_is_shown() {
        let text = "event = \"stop\"\nrun.command = \"ls\"\n[extensions.claude]\nnuevo = 1\n";
        let mut findings = Findings::default();
        let (_, grants) = render(&hook(text), HooksFile::Local, &mut findings);
        assert_eq!(codes(findings), [crate::UNKNOWN_EXTENSION]);
        assert_eq!(grants[1].kind, GrantKind::UnknownField);
        assert_eq!(grants[1].detail, "nuevo: 1");
    }

    #[test]
    fn warns_about_ignored_matcher() {
        for (event, expected) in [
            ("stop", vec![MATCHER_IGNORED]),
            ("user_prompt_submit", vec![MATCHER_IGNORED]),
            ("pre_tool_use", vec![]),
            ("session_start", vec![]),
        ] {
            let text = format!("event = \"{event}\"\nmatcher = \"x\"\nrun.command = \"ls\"\n");
            assert_eq!(found(&text), expected, "{event}");
        }
    }

    #[test]
    fn rejects_placeholders_that_the_shell_does_not_expand() {
        let text = "event = \"stop\"\n[run]\ncommand = \"ls '${project_dir}/a'\"\n";
        assert_eq!(found(text), [PLACEHOLDER_NOT_EXPANDED]);
    }
}
