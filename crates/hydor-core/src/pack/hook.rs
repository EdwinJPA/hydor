//! Hooks: `hooks/<name>.toml` or `hooks/<name>/hook.toml` with its files.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use super::resources::{Draft, Files, Reader, check_name, texts};
use super::{
    DUPLICATE_RESOURCE, HOOK_FILE, INVALID_RUN, INVALID_TIMEOUT, MANIFEST_CODES, MISSING_ASSET,
    UNEXPECTED_FILE, UNKNOWN_EVENT, UNKNOWN_PLACEHOLDER,
};
use crate::diagnostic::{Diagnostic, Findings, Location};
use crate::document::{Entry, Fields, Node, NodeValue};
use crate::id::{RelPath, ResourceId, ResourceKind};
use crate::interpolate::{Template, TemplatePart, unquoted_path};
use crate::ir::{Asset, Hook, HookEvent, HookRun, ShellKind};

const EVENTS: &[(&str, HookEvent)] = &[
    ("session_start", HookEvent::SessionStart),
    ("user_prompt_submit", HookEvent::UserPromptSubmit),
    ("pre_tool_use", HookEvent::PreToolUse),
    ("post_tool_use", HookEvent::PostToolUse),
    ("stop", HookEvent::Stop),
];

/// Files of a hook: its path in the pack, its text and what goes with it.
struct Found<'a> {
    path: String,
    bytes: &'a [u8],
    assets: Files<'a>,
}

impl Reader<'_> {
    pub(super) fn hooks(&self, findings: &mut Findings) -> Vec<Hook> {
        let hooks = self.hook_files(findings).into_iter();
        let hooks = hooks.filter_map(|(name, found)| {
            let id = self.identify(ResourceKind::Hook, name, &found.path, findings)?;
            let mut own = Findings::default();
            let hook = self.hook(&id, &found, &mut own);
            findings.absorb_for(own, &id);
            hook
        });
        hooks.collect()
    }

    fn hook_files(&self, findings: &mut Findings) -> BTreeMap<&str, Found<'_>> {
        let mut single = BTreeMap::new();
        let mut folders: BTreeMap<&str, Files<'_>> = BTreeMap::new();
        for (path, inside, bytes) in self.inside("hooks") {
            let in_folder = inside.split_once('/');
            let in_folder = in_folder.map(|(folder, file)| (folder, RelPath::parse(file)));
            match (in_folder, inside.strip_suffix(".toml")) {
                (Some((folder, Ok(file))), _) => {
                    folders.entry(folder).or_default().push((file, bytes));
                }
                (None, Some(name)) => {
                    let found = Found {
                        path: path.to_owned(),
                        bytes,
                        assets: Vec::new(),
                    };
                    single.insert(name, found);
                }
                _ => findings.push(self.misplaced(path, "no es un hook")),
            }
        }
        for (folder, mut assets) in folders {
            let main = assets
                .iter()
                .position(|(file, _)| file.as_str() == HOOK_FILE);
            let path = |file: &str| format!("hooks/{folder}/{file}");
            let Some(main) = main else {
                let first = assets.first().map_or("", |(file, _)| file.as_str());
                let why = format!("su carpeta no tiene `{HOOK_FILE}`");
                findings.push(self.misplaced(&path(first), &why));
                continue;
            };
            let (_, bytes) = assets.remove(main);
            let path = path(HOOK_FILE);
            if single.contains_key(folder) {
                findings.push(
                    Diagnostic::error(
                        DUPLICATE_RESOURCE,
                        format!("el hook `{folder}` está en `hooks/{folder}.toml` y en `{path}`"),
                        "deja solo uno",
                    )
                    .at(Location::start(self.tree.display(&path))),
                );
                continue;
            }
            single.insert(
                folder,
                Found {
                    path,
                    bytes,
                    assets,
                },
            );
        }
        single
    }

    fn misplaced(&self, path: &str, why: &str) -> Diagnostic {
        Diagnostic::error(
            UNEXPECTED_FILE,
            format!("este archivo no forma parte de ningún hook: {why}"),
            "un hook es `hooks/<nombre>.toml`, o `hooks/<nombre>/hook.toml` con sus archivos",
        )
        .at(Location::start(self.tree.display(path)))
    }

    fn hook(&self, id: &ResourceId, found: &Found<'_>, own: &mut Findings) -> Option<Hook> {
        let source = own.keep(self.tree.text(&found.path, found.bytes))?;
        let root = own.keep(Node::from_toml(&source, &MANIFEST_CODES))?;
        let NodeValue::Table(entries) = &root.value else {
            return None;
        };
        let known = [
            "name",
            "description",
            "event",
            "matcher",
            "timeout",
            "run",
            "extensions",
        ];
        let start = root.location.clone();
        let fields = Fields::new(entries, start.clone(), &known, &MANIFEST_CODES, own);
        if let Some(entry) = fields.get("name") {
            own.keep(check_name(entry, id));
        }
        let event = fields.required("event", own);
        let event = event.and_then(|entry| own.keep(read_event(entry)));
        let run = fields.required("run", own);
        let run = run.and_then(|entry| read_run(entry, &found.assets, own));
        let timeout = fields.get("timeout");
        let timeout = timeout.and_then(|entry| own.keep(read_timeout(entry)));
        let matcher = fields.get("matcher");
        let matcher = matcher.and_then(|entry| own.keep(entry.text(&MANIFEST_CODES)));
        let matcher = matcher.map(str::to_owned);
        let draft = Draft {
            id,
            file: source.file.clone(),
            fields,
            body: String::new(),
            body_location: start,
        };
        let meta = draft.meta(None, own);
        let (run, location) = run?;
        let assets = found.assets.iter().map(|(path, bytes)| Asset {
            path: path.clone(),
            bytes: (*bytes).clone(),
        });
        Some(Hook {
            meta,
            event: event?,
            matcher,
            run,
            location,
            timeout,
            assets: assets.collect(),
        })
    }
}

fn read_event(entry: &Entry) -> Result<HookEvent, Diagnostic> {
    let text = entry.text(&MANIFEST_CODES)?;
    let event = EVENTS.iter().find(|(name, _)| *name == text);
    event.map(|(_, event)| *event).ok_or_else(|| {
        let names: Vec<String> = EVENTS.iter().map(|(name, _)| format!("`{name}`")).collect();
        Diagnostic::error(
            UNKNOWN_EVENT,
            format!("el evento `{text}` no existe"),
            format!("usa {}", names.join(", ")),
        )
        .at(entry.node.location.clone())
    })
}

fn read_timeout(entry: &Entry) -> Result<NonZeroU32, Diagnostic> {
    let seconds = match entry.node.value {
        NodeValue::Integer(seconds) => u32::try_from(seconds).ok().and_then(NonZeroU32::new),
        _ => None,
    };
    seconds.ok_or_else(|| {
        Diagnostic::error(
            INVALID_TIMEOUT,
            "`timeout` tiene que ser un número entero de segundos mayor que 0",
            "quítalo para usar el tiempo por defecto",
        )
        .at(entry.node.location.clone())
    })
}

fn invalid_run(message: impl Into<String>, location: &Location) -> Diagnostic {
    let help = "usa `command`, con `shell` si hace falta, o `program` con `args`";
    Diagnostic::error(INVALID_RUN, message, help).at(location.clone())
}

fn read_run(entry: &Entry, assets: &Files<'_>, own: &mut Findings) -> Option<(HookRun, Location)> {
    let codes = &MANIFEST_CODES;
    let entries = own.keep(entry.table(codes))?;
    let at = entry.key_location.clone();
    let known = ["command", "shell", "program", "args"];
    let fields = Fields::new(entries, at.clone(), &known, codes, own);
    let (main, others) = match (fields.get("command"), fields.get("program")) {
        (Some(command), _) => (command, ["program", "args"].as_slice()),
        (None, Some(program)) => (program, ["shell"].as_slice()),
        (None, None) => {
            own.push(invalid_run("`[run]` no dice qué ejecutar", &at));
            return None;
        }
    };
    if let Some(other) = others.iter().find_map(|key| fields.get(key)) {
        let message = format!("`{}` y `{}` no pueden ir juntos", main.key, other.key);
        own.push(invalid_run(message, &other.key_location));
        return None;
    }
    let text = own.keep(main.text(codes))?;
    let location = main.node.location.clone();
    if text.trim().is_empty() {
        own.push(invalid_run(format!("`{}` está vacío", main.key), &location));
        return None;
    }
    let shell = fields.get("shell");
    let shell = shell.and_then(|entry| own.keep(read_shell(entry)));
    let args = fields.get("args").map(|entry| texts(entry, own));
    let mut read = |text: &str, location: &Location, run: Run| {
        let template = own.keep(read_template(text, location))?;
        for file in used_files(&template, run) {
            if !exists(&file, assets) {
                own.push(
                    Diagnostic::error(
                        MISSING_ASSET,
                        format!("`${{pack_root}}{file}` no existe en la carpeta del hook"),
                        "pon el archivo en `hooks/<nombre>/`, junto a `hook.toml`",
                    )
                    .at(location.clone()),
                );
            }
        }
        Some(template)
    };
    if main.key == "command" {
        let command = read(text, &location, Run::Shell(shell))?;
        return Some((HookRun::Shell { command, shell }, location));
    }
    let program = read(text, &location, Run::Exec);
    let args: Vec<Option<Template>> = args
        .unwrap_or_default()
        .into_iter()
        .map(|(text, location)| read(text, location, Run::Exec))
        .collect();
    let args = args.into_iter().collect::<Option<Vec<_>>>()?;
    let program = program?;
    Some((HookRun::Exec { program, args }, location))
}

fn read_shell(entry: &Entry) -> Result<ShellKind, Diagnostic> {
    match entry.text(&MANIFEST_CODES)? {
        "bash" => Ok(ShellKind::Bash),
        "powershell" => Ok(ShellKind::PowerShell),
        other => Err(Diagnostic::error(
            INVALID_RUN,
            format!("el shell `{other}` no existe"),
            "usa `bash` o `powershell`",
        )
        .at(entry.node.location.clone())),
    }
}

fn read_template(text: &str, location: &Location) -> Result<Template, Diagnostic> {
    Template::parse(text).map_err(|name| {
        Diagnostic::error(
            UNKNOWN_PLACEHOLDER,
            format!("`{name}` no existe"),
            "usa `${pack_root}`, `${project_dir}` o `${env:VAR}`; para escribir `${` tal cual, `$${`",
        )
        .at(location.clone())
    })
}

/// Who reads a text that runs.
#[derive(Clone, Copy)]
enum Run {
    Exec,
    Shell(Option<ShellKind>),
}

/// What follows each `${pack_root}` and is part of the same path.
fn used_files(template: &Template, run: Run) -> Vec<String> {
    let mut files = Vec::new();
    let mut is_quoted = false;
    for (index, part) in template.0.iter().enumerate() {
        match part {
            TemplatePart::Literal(text) => is_quoted = text.ends_with('"'),
            TemplatePart::PackRoot => {
                let Some(TemplatePart::Literal(rest)) = template.0.get(index + 1) else {
                    continue;
                };
                let file = match (run, is_quoted) {
                    (Run::Exec, _) => rest.as_str(),
                    (Run::Shell(_), true) => rest.split('"').next().unwrap_or_default(),
                    (Run::Shell(shell), false) => unquoted_path(rest, shell),
                };
                let is_windows = matches!(run, Run::Shell(Some(ShellKind::PowerShell)));
                files.push(if is_windows {
                    file.replace('\\', "/")
                } else {
                    file.to_owned()
                });
            }
            TemplatePart::ProjectDir | TemplatePart::Env(_) => {}
        }
    }
    files
}

/// Whether a path after `${pack_root}` is a file or a folder of the hook, or the folder itself.
fn exists(path: &str, assets: &Files<'_>) -> bool {
    if path.is_empty() || path == "/" {
        return true;
    }
    let Some(path) = path
        .strip_prefix('/')
        .map(|path| path.trim_end_matches('/'))
    else {
        return false;
    };
    let mut files = assets.iter().map(|(file, _)| file);
    RelPath::parse(path)
        .is_ok_and(|path| files.any(|file| *file == path || file.parents().any(|one| one == path)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::testing::{found, parse};

    fn hook(text: &str) -> Hook {
        let files = [("hooks/h.toml", text)];
        parse(&files).unwrap().value.hooks.remove(0)
    }

    fn literal(text: &str) -> Template {
        Template(vec![TemplatePart::Literal(text.to_owned())])
    }

    #[test]
    fn reads_shell_hook() {
        let text = "description = \"Formatea\"\nevent = \"post_tool_use\"\nmatcher = \"Edit|Write\"\n\
                    timeout = 60\n\n[run]\nshell = \"bash\"\ncommand = \"cargo fmt --all\"\n\
                    [extensions.claude]\nasync = true\n";
        let hook = hook(text);
        assert_eq!(hook.meta.id.to_string(), "p:hook/h");
        assert_eq!(hook.meta.description.as_deref(), Some("Formatea"));
        assert_eq!(hook.meta.extensions["claude"]["async"].value, true);
        assert_eq!(hook.event, HookEvent::PostToolUse);
        assert_eq!(hook.matcher.as_deref(), Some("Edit|Write"));
        assert_eq!(hook.timeout.map(NonZeroU32::get), Some(60));
        let command = literal("cargo fmt --all");
        let shell = Some(ShellKind::Bash);
        assert_eq!(hook.run, HookRun::Shell { command, shell });
        assert_eq!((hook.location.line, hook.location.column), (8, 11));
        assert!(hook.assets.is_empty());
    }

    #[test]
    fn reads_exec_hook_with_files() {
        let text = "event = \"stop\"\n[run]\nprogram = \"bash\"\n\
                    args = [\"${pack_root}/lib/a.sh\", \"-x\"]\n";
        let files = [("hooks/h/hook.toml", text), ("hooks/h/lib/a.sh", "ls\r\n")];
        let hook = parse(&files).unwrap().value.hooks.remove(0);
        let HookRun::Exec { program, args } = &hook.run else {
            panic!("{:?}", hook.run)
        };
        assert_eq!(*program, literal("bash"));
        assert_eq!(args[0].0[0], TemplatePart::PackRoot);
        assert_eq!(args.len(), 2);
        assert_eq!(hook.assets[0].path.as_str(), "lib/a.sh");
        assert_eq!(hook.assets[0].bytes, b"ls\n");
    }

    #[test]
    fn reads_every_event() {
        for (text, event) in [
            ("session_start", HookEvent::SessionStart),
            ("user_prompt_submit", HookEvent::UserPromptSubmit),
            ("pre_tool_use", HookEvent::PreToolUse),
            ("post_tool_use", HookEvent::PostToolUse),
            ("stop", HookEvent::Stop),
        ] {
            let text = format!("event = \"{text}\"\nrun.command = \"ls\"\n");
            assert_eq!(hook(&text).event, event);
        }
        let text = "event = \"Stop\"\nrun.command = \"ls\"\n";
        let expected = ["pack.unknown_event p/hooks/h.toml:1:9"];
        assert_eq!(found(&[("hooks/h.toml", text)]), expected);
    }

    fn run(fields: &str) -> Vec<String> {
        let text = format!("event = \"stop\"\n[run]\n{fields}\n");
        found(&[("hooks/h.toml", text.as_str())])
    }

    #[test]
    fn rejects_command_and_program() {
        for (fields, place) in [
            ("command = \"a\"\nprogram = \"b\"", "4:1"),
            ("command = \"a\"\nargs = []", "4:1"),
            ("program = \"a\"\nshell = \"bash\"", "4:1"),
            ("command = \" \"", "3:11"),
            ("program = \"\"", "3:11"),
            ("command = \"a\"\nshell = \"zsh\"", "4:9"),
        ] {
            let expected = [format!("pack.invalid_run p/hooks/h.toml:{place}")];
            assert_eq!(run(fields), expected, "{fields}");
        }
        for fields in ["args = []", ""] {
            let errors = run(fields);
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert!(errors[0].starts_with("pack.invalid_run p/hooks/h.toml:2:"));
        }
    }

    #[test]
    fn rejects_missing_fields() {
        let missing = "pack.missing_field p/hooks/h.toml:1:1";
        assert_eq!(found(&[("hooks/h.toml", "")]), [missing, missing]);
        let text = "event = \"stop\"\nnada = 1\nrun.command = \"ls\"\n";
        let expected = ["pack.unknown_field p/hooks/h.toml:2:1"];
        assert_eq!(found(&[("hooks/h.toml", text)]), expected);
        assert_eq!(found(&[("hooks/h.toml", "event = \n")]).len(), 1);
    }

    #[test]
    fn rejects_zero_timeout() {
        for timeout in ["0", "-1", "1.5", "\"60\"", "4294967296"] {
            let text = format!("event = \"stop\"\ntimeout = {timeout}\nrun.command = \"ls\"\n");
            let expected = ["pack.invalid_timeout p/hooks/h.toml:2:11"];
            assert_eq!(found(&[("hooks/h.toml", &text)]), expected, "{timeout}");
        }
    }

    const STOP: &str = "event = \"stop\"\nrun.command = \"ls\"\n";

    #[test]
    fn rejects_file_and_folder_with_same_name() {
        let files = [("hooks/h.toml", STOP), ("hooks/h/hook.toml", STOP)];
        let expected = ["pack.duplicate_resource p/hooks/h/hook.toml:1:1"];
        assert_eq!(found(&files), expected);
    }

    #[test]
    fn rejects_files_out_of_place() {
        for (file, code) in [
            ("hooks/a.sh", "pack.unexpected_file"),
            ("hooks/h/a.sh", "pack.unexpected_file"),
            ("hooks/Mal.toml", "pack.invalid_name"),
        ] {
            assert_eq!(found(&[(file, STOP)]), [format!("{code} p/{file}:1:1")]);
        }
    }

    #[test]
    fn rejects_unknown_placeholder() {
        let at = |place: &str| [format!("pack.unknown_placeholder p/hooks/h.toml:{place}")];
        assert_eq!(run("command = \"echo ${home}\""), at("3:11"));
        assert_eq!(run("program = \"a\"\nargs = [\"b\", \"${x}\"]"), at("4:14"));
        let escaped = "event = \"stop\"\nrun.command = \"echo $${home}\"\n";
        assert!(parse(&[("hooks/h.toml", escaped)]).is_ok());
    }

    #[test]
    fn rejects_missing_asset() {
        let at = |place: &str| [format!("pack.missing_asset p/hooks/h.toml:{place}")];
        let exec = "program = \"sh\"\nargs = [\"${pack_root}/check.sh\"]";
        assert_eq!(run(exec), at("4:9"));
        assert_eq!(
            run("command = \"sh ${pack_root}/check.sh --x\""),
            at("3:11")
        );
        let with = |command: &str| {
            let text = format!("event = \"stop\"\n[run]\ncommand = '{command}'\n");
            let files = [
                ("hooks/h/hook.toml", text.as_str()),
                ("hooks/h/lib/a.sh", "ls\n"),
            ];
            parse(&files).is_ok()
        };
        for good in [
            "sh ${pack_root}/lib/a.sh --x",
            "sh \"${pack_root}/lib/a.sh\"",
            "sh ${pack_root}/lib/a.sh; ls",
            "ls ${pack_root}",
            "ls ${pack_root}/lib",
            "ls ${pack_root}/",
            "ls ${pack_root}/*.sh",
            "ls ${pack_root}/lib/*",
        ] {
            assert!(with(good), "{good}");
        }
        for bad in [
            "sh ${pack_root}/a.sh",
            "sh ${pack_root}/lib/../a.sh",
            "sh ${pack_root}/li",
        ] {
            assert!(!with(bad), "{bad}");
        }
    }

    #[test]
    fn skill_body_is_not_interpolated() {
        let text = "---\ndescription: x\n---\n${HOME}\n";
        let pack = parse(&[("skills/a/SKILL.md", text)]).unwrap().value;
        assert_eq!(pack.skills[0].body, "${HOME}\n");
    }
}
