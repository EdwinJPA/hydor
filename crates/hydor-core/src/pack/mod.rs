//! Packs: folders of resources read from memory.

mod hook;
mod markdown;
pub(crate) mod mcp;
mod resources;

use std::collections::BTreeMap;

use crate::diagnostic::{Checked, Code, Diagnostic, Diagnostics, Findings, Location};
use crate::document::{Codes, Fields, Node, NodeValue, SourceText, check_schema_version};
use crate::id::{ContentHash, FieldHasher, Name, RelPath, RelPathError, is_device_name};
use crate::ir::{Agent, Command, Hook, McpServer, RawRef, Rule, Skill};
use resources::Reader;

/// File that makes a folder a pack.
pub const MANIFEST_FILE: &str = "hydor-pack.toml";
/// File of a hook that has a folder.
const HOOK_FILE: &str = "hook.toml";
/// Folders with resources. Everything else in a pack is ignored.
pub const RESOURCE_FOLDERS: &[&str] = &["agents", "commands", "hooks", "mcp", "rules", "skills"];

/// Most bytes of a file that Hydor interprets.
const MAX_TEXT_BYTES: usize = 1024 * 1024;
/// Most folders inside each other.
pub const MAX_DEPTH: usize = 32;

/// How large a pack can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Most files and folders that it can have.
    pub files: usize,
    /// Largest size of a file, in bytes.
    pub file_bytes: u64,
    /// Largest size of all its files, in bytes.
    pub pack_bytes: u64,
}

impl Limits {
    /// Limits of every pack.
    pub const DEFAULT: Self = Self {
        files: 5_000,
        file_bytes: 10 * 1024 * 1024,
        pack_bytes: 50 * 1024 * 1024,
    };
}

/// The folder has no `hydor-pack.toml`.
pub const MISSING_MANIFEST: Code = Code::new("pack.missing_manifest");
/// A file is not valid TOML.
pub const INVALID_TOML: Code = Code::new("pack.invalid_toml");
/// The frontmatter of a file is not valid YAML.
pub const INVALID_FRONTMATTER: Code = Code::new("pack.invalid_frontmatter");
/// The format does not define a field.
pub const UNKNOWN_FIELD: Code = Code::new("pack.unknown_field");
/// A required field is missing.
pub const MISSING_FIELD: Code = Code::new("pack.missing_field");
/// A value has the wrong type or content.
pub const INVALID_VALUE: Code = Code::new("pack.invalid_value");
/// The format is newer than this version of Hydor.
pub const UNSUPPORTED_VERSION: Code = Code::new("pack.unsupported_version");
/// `name` differs from the name of the file or folder.
pub const NAME_MISMATCH: Code = Code::new("pack.name_mismatch");
/// The folder of a skill has no `SKILL.md`.
pub const MISSING_SKILL_FILE: Code = Code::new("pack.missing_skill_file");
/// A file is where no resource can be.
pub const UNEXPECTED_FILE: Code = Code::new("pack.unexpected_file");
/// The name of a resource is not kebab-case.
pub const INVALID_NAME: Code = Code::new("pack.invalid_name");
/// A pack contains a symbolic link.
pub const SYMLINK: Code = Code::new("pack.symlink");
/// A file has a name that belongs to the user or to the operating system.
pub const RESERVED_NAME: Code = Code::new("pack.reserved_name");
/// A path is not valid on every operating system.
pub const INVALID_PATH: Code = Code::new("pack.invalid_path");
/// A text file is not UTF-8.
pub const NOT_UTF8: Code = Code::new("pack.not_utf8");
/// The pack is too large.
pub const LIMIT_EXCEEDED: Code = Code::new("pack.limit_exceeded");

/// A path pattern of a rule is not valid.
pub const INVALID_GLOB: Code = Code::new("pack.invalid_glob");
/// A resource needs a text and has none.
pub const EMPTY_BODY: Code = Code::new("pack.empty_body");

/// A hook says what to run in no way, or in two at once.
pub const INVALID_RUN: Code = Code::new("pack.invalid_run");
/// The time limit of a hook is not a number of seconds.
pub const INVALID_TIMEOUT: Code = Code::new("pack.invalid_timeout");
/// A hook names an event that does not exist.
pub const UNKNOWN_EVENT: Code = Code::new("pack.unknown_event");
/// A text that runs has a placeholder that does not exist.
pub const UNKNOWN_PLACEHOLDER: Code = Code::new("pack.unknown_placeholder");
/// A hook uses a file that its folder does not have.
pub const MISSING_ASSET: Code = Code::new("pack.missing_asset");
/// A file and a folder define the same resource.
pub const DUPLICATE_RESOURCE: Code = Code::new("pack.duplicate_resource");

/// A server has no transport, or two.
pub const INVALID_TRANSPORT: Code = Code::new("pack.invalid_transport");
/// The address of a server is not valid.
pub const INVALID_URL: Code = Code::new("pack.invalid_url");
/// The name of an environment variable is not valid.
pub const INVALID_ENV_NAME: Code = Code::new("pack.invalid_env_name");
/// A placeholder exists, but not in that field.
pub const UNSUPPORTED_PLACEHOLDER: Code = Code::new("pack.unsupported_placeholder");

/// Every code of this module.
pub const CODES: &[Code] = &[
    MISSING_MANIFEST,
    INVALID_TOML,
    INVALID_FRONTMATTER,
    UNKNOWN_FIELD,
    MISSING_FIELD,
    INVALID_VALUE,
    UNSUPPORTED_VERSION,
    NAME_MISMATCH,
    MISSING_SKILL_FILE,
    UNEXPECTED_FILE,
    INVALID_NAME,
    SYMLINK,
    RESERVED_NAME,
    INVALID_PATH,
    NOT_UTF8,
    LIMIT_EXCEEDED,
    INVALID_GLOB,
    EMPTY_BODY,
    INVALID_RUN,
    INVALID_TIMEOUT,
    UNKNOWN_EVENT,
    UNKNOWN_PLACEHOLDER,
    MISSING_ASSET,
    DUPLICATE_RESOURCE,
    INVALID_TRANSPORT,
    INVALID_URL,
    INVALID_ENV_NAME,
    UNSUPPORTED_PLACEHOLDER,
];

/// Files of a pack, normalized so that every machine sees the same bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackTree {
    label: String,
    files: BTreeMap<RelPath, Vec<u8>>,
}

/// What a pack says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackInfo {
    /// Version, only informative.
    pub version: Option<String>,
    /// How it is organized: `context`, `schemas` or `harness`.
    pub kind: Option<String>,
    /// What it is for.
    pub description: Option<String>,
}

/// Resources of one pack before joining them with the others.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedPack {
    /// Name of the source in the manifest.
    pub name: Name,
    /// What the pack says about itself.
    pub info: PackInfo,
    /// Rules, sorted by name.
    pub rules: Vec<Rule>,
    /// Skills, sorted by name.
    pub skills: Vec<Skill>,
    /// Agents, sorted by name, with references as they are written.
    pub agents: Vec<Agent<RawRef>>,
    /// Commands, sorted by name.
    pub commands: Vec<Command>,
    /// Hooks, sorted by name.
    pub hooks: Vec<Hook>,
    /// Servers, sorted by name.
    pub mcp_servers: Vec<McpServer>,
}

impl PackTree {
    /// Normalizes the files of a pack. `label` is the folder that the user sees in diagnostics.
    ///
    /// # Errors
    ///
    /// Fails if a file has a reserved name.
    pub fn new(
        label: impl Into<String>,
        files: impl IntoIterator<Item = (RelPath, Vec<u8>)>,
    ) -> Result<Self, Diagnostics> {
        let label = label.into();
        let mut findings = Findings::default();
        let mut normalized = BTreeMap::new();
        for (path, bytes) in files {
            if let Some(name) = reserved_component(&path) {
                findings.push(reserved_name(&label, path.as_str(), name));
            }
            let bytes = normalize(&path, bytes);
            normalized.insert(path, bytes);
        }
        for folder in normalized.keys().filter_map(repository) {
            let has = |name: &str| {
                let start = format!("{folder}/{name}/");
                normalized
                    .keys()
                    .any(|path| path.as_str().starts_with(&start))
            };
            if has("objects") && has("refs") {
                findings.push(reserved_name(&label, folder, "repositorio git"));
            }
        }
        let tree = Self {
            label,
            files: normalized,
        };
        findings
            .into_result(Some(tree))
            .map(|checked| checked.value)
    }

    /// Text of a file as named in a diagnostic, if it is one of this pack.
    pub fn source(&self, file: &str) -> Option<&str> {
        let path = file.strip_prefix(&self.label)?.strip_prefix('/')?;
        let bytes = self.files.get(&RelPath::parse(path).ok()?)?;
        std::str::from_utf8(bytes).ok()
    }

    /// Bytes of all its files.
    pub fn size(&self) -> u64 {
        self.files.values().map(|bytes| bytes.len() as u64).sum()
    }

    /// Hash of the normalized content.
    pub fn hash(&self) -> ContentHash {
        let mut hasher = FieldHasher::new("hydor-pack-v1");
        for (path, bytes) in &self.files {
            hasher.field(path.as_str().as_bytes());
            hasher.field(bytes);
        }
        hasher.finish()
    }

    /// Text of a file, named as the user knows it.
    ///
    /// # Errors
    ///
    /// Fails if the file is not UTF-8. The file must exist in the pack.
    fn text(&self, path: &str, bytes: &[u8]) -> Result<SourceText, Diagnostic> {
        let file = self.display(path);
        if bytes.len() > MAX_TEXT_BYTES {
            return Err(Diagnostic::error(
                LIMIT_EXCEEDED,
                "el archivo ocupa más de 1 MiB",
                "divídelo o mueve parte a otro archivo",
            )
            .at(Location::start(file)));
        }
        match std::str::from_utf8(bytes) {
            Ok(text) => Ok(SourceText {
                file,
                text: text.to_owned(),
            }),
            Err(_) => Err(Diagnostic::error(
                NOT_UTF8,
                "el archivo no es UTF-8",
                "guárdalo con codificación UTF-8",
            )
            .at(Location::start(file))),
        }
    }

    fn display(&self, path: &str) -> String {
        format!("{}/{path}", self.label)
    }
}

fn is_interpreted(path: &RelPath) -> bool {
    let components: Vec<&str> = path.components().collect();
    matches!(
        components.as_slice(),
        [MANIFEST_FILE]
            | ["skills", _, "SKILL.md"]
            | ["hooks", _, HOOK_FILE]
            | ["rules" | "agents" | "commands" | "hooks" | "mcp", _]
    )
}

fn normalize(path: &RelPath, bytes: Vec<u8>) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return bytes;
    };
    if text.contains('\0') {
        return bytes;
    }
    let without_mark = text
        .strip_prefix('\u{feff}')
        .filter(|_| is_interpreted(path));
    let text = without_mark.unwrap_or(text);
    text.replace("\r\n", "\n").into_bytes()
}

/// Whether a path has a name that a pack can never provide, such as `CLAUDE.md`.
pub fn is_reserved(path: &str) -> bool {
    RelPath::parse(path).is_ok_and(|path| reserved_component(&path).is_some())
}

/// Start of the names that Claude Code reads on its own, such as `.claude-plugin`, and of the
/// temporary files of Hydor.
const RESERVED_STARTS: &[&str] = &[".agents", ".claude", ".hydor"];

/// Folder that would be a git repository if it also had objects and references. Its configuration
/// can run commands as soon as somebody uses git there.
fn repository(path: &RelPath) -> Option<&str> {
    let (folder, name) = path.as_str().rsplit_once('/')?;
    name.eq_ignore_ascii_case("HEAD").then_some(folder)
}

fn reserved_component(path: &RelPath) -> Option<&str> {
    let is_inside = |component: &&str| {
        RESERVED_STARTS.iter().any(|reserved| {
            let start = component.get(..reserved.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(reserved))
        })
    };
    let is_file = |component: &&str| {
        ["CLAUDE.md", "CLAUDE.local.md", "AGENTS.md", ".mcp.json"]
            .iter()
            .any(|name| component.eq_ignore_ascii_case(name))
    };
    path.components()
        .find(|component| is_inside(component) || component.eq_ignore_ascii_case(".git"))
        .or_else(|| path.components().last().filter(is_file))
}

fn reserved_name(label: &str, path: &str, name: &str) -> Diagnostic {
    Diagnostic::error(
        RESERVED_NAME,
        format!("`{name}` es un nombre reservado"),
        "cambia el nombre del archivo o de la carpeta en el pack",
    )
    .at(Location::start(format!("{label}/{path}")))
}

/// Explains why a path of a pack is not valid.
pub fn path_error(label: &str, path: &str, error: RelPathError) -> Diagnostic {
    let reason = match error {
        RelPathError::DeviceName => {
            let name = path.split('/').find(|component| is_device_name(component));
            let name = name.unwrap_or(path);
            return reserved_name(label, path, name);
        }
        RelPathError::EmptyComponent => "tiene un componente vacío".to_owned(),
        RelPathError::Traversal => "contiene `.` o `..`".to_owned(),
        RelPathError::ForbiddenCharacter(character) => {
            format!("contiene `{}`", character.escape_default())
        }
        RelPathError::TrailingDotOrSpace => "acaba en punto o espacio".to_owned(),
    };
    Diagnostic::error(
        INVALID_PATH,
        format!("la ruta no es válida en todos los sistemas: {reason}"),
        "cambia el nombre del archivo o de la carpeta en el pack",
    )
    .at(Location::start(format!("{label}/{path}")))
}

/// Reads the resources of a pack.
///
/// # Errors
///
/// Returns every problem found in every resource.
pub fn parse_pack(name: &Name, tree: &PackTree) -> Result<Checked<ParsedPack>, Diagnostics> {
    let mut findings = Findings::default();
    let info = read_info(tree, &mut findings).unwrap_or_else(|error| {
        findings.push(error);
        PackInfo::default()
    });
    let reader = Reader { pack: name, tree };
    let pack = ParsedPack {
        name: name.clone(),
        info,
        rules: reader.rules(&mut findings),
        skills: reader.skills(&mut findings),
        agents: reader.agents(&mut findings),
        commands: reader.commands(&mut findings),
        hooks: reader.hooks(&mut findings),
        mcp_servers: reader.mcp_servers(&mut findings),
    };
    findings.into_result(Some(pack))
}

const MANIFEST_CODES: Codes = Codes {
    syntax: INVALID_TOML,
    unknown: UNKNOWN_FIELD,
    missing: MISSING_FIELD,
    invalid: INVALID_VALUE,
    version: UNSUPPORTED_VERSION,
};

fn read_info(tree: &PackTree, findings: &mut Findings) -> Result<PackInfo, Diagnostic> {
    let mut info = PackInfo::default();
    let codes = &MANIFEST_CODES;
    let found = tree
        .files
        .iter()
        .find(|(path, _)| path.as_str() == MANIFEST_FILE);
    let Some((_, bytes)) = found else {
        return Err(Diagnostic::error(
            MISSING_MANIFEST,
            format!("`{}` no es un pack: falta `{MANIFEST_FILE}`", tree.label),
            "crea el archivo o corrige la ruta de la fuente",
        )
        .at(Location::start(tree.display(MANIFEST_FILE))));
    };
    let root = Node::from_toml(&tree.text(MANIFEST_FILE, bytes)?, codes)?;
    check_schema_version(&root, "el pack", codes)?;
    let NodeValue::Table(entries) = &root.value else {
        return Ok(info);
    };
    let known = ["schema_version", "pack"];
    let fields = Fields::new(entries, root.location.clone(), &known, codes, findings);
    let Some(pack) = fields.required("pack", findings) else {
        return Ok(info);
    };
    let known = ["name", "version", "kind", "description"];
    let location = pack.key_location.clone();
    let fields = Fields::new(pack.table(codes)?, location, &known, codes, findings);
    fields.required("name", findings);
    for entry in known.iter().filter_map(|key| fields.get(key)) {
        let text = entry.text(codes)?;
        if entry.key == "kind" && !["context", "schemas", "harness"].contains(&text) {
            findings.push(
                Diagnostic::error(
                    INVALID_VALUE,
                    format!("el tipo de pack `{text}` no existe"),
                    "usa `context`, `schemas` o `harness`",
                )
                .at(entry.node.location.clone()),
            );
        }
        let field = match entry.key.as_str() {
            "version" => &mut info.version,
            "kind" => &mut info.kind,
            "description" => &mut info.description,
            _ => continue,
        };
        *field = Some(text.to_owned());
    }
    Ok(info)
}

#[cfg(test)]
pub(crate) mod testing {
    //! Packs written as text.

    use super::*;

    pub(crate) fn parse(files: &[(&str, &str)]) -> Result<Checked<ParsedPack>, Diagnostics> {
        let manifest = "schema_version = 1\n[pack]\nname = \"p\"\n";
        let files = [(MANIFEST_FILE, manifest)]
            .into_iter()
            .chain(files.iter().copied());
        let files = files.map(|(path, text)| (RelPath::parse(path).unwrap(), text.into()));
        let tree = PackTree::new("p", files).unwrap();
        parse_pack(&Name::parse("p").unwrap(), &tree)
    }

    /// Errors as `code file:line:column`.
    pub(crate) fn found(files: &[(&str, &str)]) -> Vec<String> {
        let errors = parse(files).unwrap_err().into_vec().into_iter();
        let errors = errors.map(|error| {
            let at = error.location.unwrap();
            format!("{} {}:{}:{}", error.code, at.file, at.line, at.column)
        });
        errors.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::Invocation;

    const PACK: &str = "schema_version = 1\n[pack]\nname = \"harness\"\n";
    const SKILL: &str = "---\ndescription: Revisa\n---\nPasos\n";

    fn tree(files: &[(&str, &[u8])]) -> PackTree {
        let files = files
            .iter()
            .map(|(path, bytes)| (RelPath::parse(path).unwrap(), bytes.to_vec()));
        PackTree::new("packs/harness", files).unwrap()
    }

    fn parse(files: &[(&str, &[u8])]) -> Result<Checked<ParsedPack>, Diagnostics> {
        parse_pack(&Name::parse("harness").unwrap(), &tree(files))
    }

    fn parse_skill(text: &str) -> Result<Checked<ParsedPack>, Diagnostics> {
        parse(&[
            ("hydor-pack.toml", PACK.as_bytes()),
            ("skills/review/SKILL.md", text.as_bytes()),
        ])
    }

    fn errors(result: Result<Checked<ParsedPack>, Diagnostics>) -> Vec<(String, String)> {
        result
            .unwrap_err()
            .into_vec()
            .into_iter()
            .map(|found| {
                let at = found.location.unwrap();
                (
                    found.code.to_string(),
                    format!("{}:{}:{}", at.file, at.line, at.column),
                )
            })
            .collect()
    }

    fn skill_error(text: &str) -> (String, String) {
        let found = errors(parse_skill(text));
        assert_eq!(found.len(), 1, "{found:?}");
        found.into_iter().next().unwrap()
    }

    fn at(code: &str, position: &str) -> (String, String) {
        let file = "packs/harness/skills/review/SKILL.md";
        (code.to_owned(), format!("{file}:{position}"))
    }

    #[test]
    fn reads_skill_with_assets() {
        let text = "---\nname: review\ndescription: \"Revisa: todo\"\ninvocation:\n  model: false\n\
                    extensions:\n  claude:\n    model: opus\n---\n\nPasos\n---\nfin\n";
        let pack = parse(&[
            ("hydor-pack.toml", PACK.as_bytes()),
            ("skills/review/SKILL.md", text.as_bytes()),
            ("skills/review/docs/lista.md", b"- uno\n"),
        ])
        .unwrap()
        .value;
        let [skill] = pack.skills.as_slice() else {
            panic!("expected one skill: {pack:?}")
        };
        assert_eq!(skill.meta.id.to_string(), "harness:skill/review");
        assert_eq!(skill.meta.description.as_deref(), Some("Revisa: todo"));
        assert_eq!(skill.body, "\nPasos\n---\nfin\n");
        assert_eq!(skill.body_location.line, 10);
        assert_eq!(
            skill.invocation,
            Invocation {
                by_user: true,
                by_model: false
            }
        );
        assert_eq!(skill.assets[0].path.as_str(), "docs/lista.md");
        assert_eq!(skill.assets[0].bytes, b"- uno\n");
        assert_eq!(skill.meta.extensions["claude"]["model"].value, "opus");
    }

    #[test]
    fn requires_a_valid_pack_manifest() {
        let skill = ("skills/review/SKILL.md", SKILL.as_bytes());
        let with = |text: &'static str| parse(&[("hydor-pack.toml", text.as_bytes()), skill]);
        let file = "packs/harness/hydor-pack.toml";
        for (result, code, position) in [
            (parse(&[skill]), "pack.missing_manifest", "1:1"),
            (
                with("schema_version = 9\n"),
                "pack.unsupported_version",
                "1:18",
            ),
            (with("schema_version = 1\n"), "pack.missing_field", "1:1"),
            (
                with("schema_version = 1\n[pack]\nname = 1\n"),
                "pack.invalid_value",
                "3:8",
            ),
            (
                with("schema_version = 1\n[pack]\nname = \"a\"\nkind = \"otro\"\n"),
                "pack.invalid_value",
                "4:8",
            ),
            (
                with("schema_version = 1\n[pack]\nname = \"a\"\nauthor = \"x\"\n"),
                "pack.unknown_field",
                "4:1",
            ),
        ] {
            assert_eq!(
                errors(result),
                [(code.to_owned(), format!("{file}:{position}"))]
            );
        }
    }

    #[test]
    fn rejects_folder_without_skill_file() {
        let found = errors(parse(&[
            ("hydor-pack.toml", PACK.as_bytes()),
            ("skills/review/checklist.md", b"x"),
        ]));
        let folder = "packs/harness/skills/review:1:1";
        assert_eq!(
            found,
            [("pack.missing_skill_file".to_owned(), folder.to_owned())]
        );
    }

    #[test]
    fn rejects_files_and_folders_that_cannot_be_a_skill() {
        let found = errors(parse(&[
            ("hydor-pack.toml", PACK.as_bytes()),
            ("skills/Mal_Nombre/SKILL.md", SKILL.as_bytes()),
            ("skills/suelto.md", b"x"),
        ]));
        let codes: Vec<&str> = found.iter().map(|(code, _)| code.as_str()).collect();
        assert_eq!(codes, ["pack.invalid_name", "pack.unexpected_file"]);
    }

    #[test]
    fn rejects_name_mismatch() {
        assert_eq!(
            skill_error("---\nname: revisar\ndescription: x\n---\n"),
            at("pack.name_mismatch", "2:7")
        );
    }

    #[test]
    fn rejects_missing_description() {
        assert_eq!(
            skill_error("---\nname: review\n---\n"),
            at("pack.missing_field", "1:1")
        );
        assert_eq!(skill_error("Solo texto\n"), at("pack.missing_field", "1:1"));
        assert_eq!(
            skill_error("---\ndescription: \" \"\n---\n"),
            at("pack.missing_field", "2:14")
        );
    }

    #[test]
    fn rejects_unknown_and_mistyped_fields() {
        assert_eq!(
            skill_error("---\ndescription: x\nallowed-tools: Read\n---\n"),
            at("pack.unknown_field", "3:1")
        );
        assert_eq!(
            skill_error("---\ndescription: x\ninvocation:\n  user: quizas\n---\n"),
            at("pack.invalid_value", "4:9")
        );
        assert_eq!(
            skill_error("---\ndescription: x\nextensions:\n  claude: 3\n---\n"),
            at("pack.invalid_value", "4:11")
        );
    }

    #[test]
    fn locates_yaml_error_in_file() {
        assert_eq!(
            skill_error("---\nname: [a\n---\n"),
            at("pack.invalid_frontmatter", "2:7")
        );
        assert_eq!(
            skill_error("---\nname: review\n"),
            at("pack.invalid_frontmatter", "1:1")
        );
        assert_eq!(
            skill_error("---\n- lista\n---\n"),
            at("pack.invalid_frontmatter", "2:1")
        );
    }

    #[test]
    fn collects_every_error_of_a_skill() {
        let text = "---\nname: otro\nmal: 1\ninvocation: 3\nextensions: 4\n---\n";
        let found = errors(parse_skill(text));
        let codes: Vec<&str> = found.iter().map(|(code, _)| code.as_str()).collect();
        assert_eq!(
            codes,
            [
                "pack.missing_field",
                "pack.name_mismatch",
                "pack.unknown_field",
                "pack.invalid_value",
                "pack.invalid_value"
            ]
        );
    }

    #[test]
    fn collects_errors_from_every_skill() {
        let result = parse(&[
            ("hydor-pack.toml", PACK.as_bytes()),
            ("skills/b/SKILL.md", b"---\ndescription: x\nmal: 1\n---\n"),
            ("skills/a/SKILL.md", b"---\nname: a\n---\n"),
        ]);
        let resources: Vec<String> = result
            .unwrap_err()
            .into_vec()
            .into_iter()
            .map(|found| format!("{} {}", found.resource.unwrap(), found.code))
            .collect();
        assert_eq!(
            resources,
            [
                "harness:skill/a pack.missing_field",
                "harness:skill/b pack.unknown_field"
            ]
        );
    }

    #[test]
    fn crlf_and_lf_packs_have_same_hash() {
        let with = |skill: &str, asset: &[u8]| {
            tree(&[
                ("skills/review/SKILL.md", skill.as_bytes()),
                ("skills/review/a.sh", asset),
            ])
        };
        let unix = with(SKILL, b"a\nb\n");
        let windows = with(
            &format!("\u{feff}{}", SKILL.replace('\n', "\r\n")),
            b"a\r\nb\r\n",
        );
        assert_eq!(unix.hash(), windows.hash());
        assert_eq!(unix, windows);
        assert_ne!(unix.hash(), with(SKILL, b"a\nc\n").hash());
        assert_ne!(unix.hash(), with(SKILL, b"a\n\rb\n").hash());
        assert_ne!(unix.hash(), tree(&[]).hash());
    }

    #[test]
    fn keeps_binary_assets() {
        for bytes in [&b"\0a\r\nb"[..], &b"\xff\r\n"[..], "\u{feff}a\n".as_bytes()] {
            let pack = parse(&[
                ("hydor-pack.toml", PACK.as_bytes()),
                ("skills/review/SKILL.md", SKILL.as_bytes()),
                ("skills/review/logo.bin", bytes),
            ]);
            assert_eq!(pack.unwrap().value.skills[0].assets[0].bytes, bytes);
        }
    }

    #[test]
    fn rejects_text_that_is_not_utf8() {
        let result = parse(&[
            ("hydor-pack.toml", PACK.as_bytes()),
            ("skills/review/SKILL.md", b"---\ndescription: \xff\n---\n"),
        ]);
        assert_eq!(errors(result), [at("pack.not_utf8", "1:1")]);
    }

    #[test]
    fn rejects_reserved_names() {
        for name in [
            "CLAUDE.md",
            "claude.md",
            "docs/CLAUDE.local.md",
            "Agents.md",
            ".mcp.json",
            ".claude/settings.json",
            "x/.CLAUDE/y",
            ".claude-plugin/plugin.json",
            "docs/.hydor-0001.tmp",
            ".Hydor/x",
            ".git/config",
            "docs/.GIT",
            ".agents/skills/x/SKILL.md",
            "docs/.Claude-Plugin/x",
        ] {
            let path = RelPath::parse(&format!("skills/review/{name}")).unwrap();
            let found = PackTree::new("p", [(path, Vec::new())]).unwrap_err();
            assert_eq!(found.as_slice()[0].code, RESERVED_NAME, "{name}");
        }
    }

    #[test]
    fn rejects_a_git_repository_without_its_folder() {
        let tree = |files: &[&str]| {
            let files = files
                .iter()
                .map(|path| (RelPath::parse(path).unwrap(), Vec::new()));
            PackTree::new("p", files)
        };
        for root in ["skills/a", "skills/a/docs"] {
            let files = ["HEAD", "objects/x", "refs/x"].map(|file| format!("{root}/{file}"));
            let files: Vec<&str> = files.iter().map(String::as_str).collect();
            let errors = tree(&files).unwrap_err();
            assert_eq!(errors.as_slice()[0].code, RESERVED_NAME);
            assert!(tree(&files[..2]).is_ok());
        }
        assert!(tree(&["skills/a/.gitignore", "skills/a/.github/x"]).is_ok());
    }

    #[test]
    fn rejects_a_huge_markdown_file() {
        let text = format!("---\ndescription: x\n---\n{}", "a".repeat(1024 * 1024));
        assert_eq!(skill_error(&text), at("pack.limit_exceeded", "1:1"));
    }

    #[test]
    fn explains_invalid_paths() {
        let code = |error| path_error("p", "skills/x", error).code;
        assert_eq!(code(RelPathError::DeviceName), RESERVED_NAME);
        assert_eq!(code(RelPathError::ForbiddenCharacter(':')), INVALID_PATH);
        let found = path_error("p", "skills/NUL", RelPathError::DeviceName);
        assert_eq!(found.location.unwrap().file, "p/skills/NUL");
        let found = path_error("p", "skills/aux/guia.md", RelPathError::DeviceName);
        assert!(found.message.contains("`aux`"), "{}", found.message);
    }
}
