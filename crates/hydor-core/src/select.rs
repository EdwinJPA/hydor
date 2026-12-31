//! Joins the resources of every pack into one model where every reference is resolved.

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostic::{Checked, Code, Diagnostic, Diagnostics, Findings, Location};
use crate::id::{Name, ResourceId, ResourceKind};
use crate::ir::{Agent, Ir, Meta, RawRef};
use crate::pack::ParsedPack;
use crate::profile::Profile;
use crate::validate::{check_hook, check_server};

/// A reference names nothing that exists.
pub const UNRESOLVED_REF: Code = Code::new("validate.unresolved_ref");
/// A short name exists in several packs.
pub const AMBIGUOUS_REF: Code = Code::new("validate.ambiguous_ref");
/// A reference names a resource of another kind.
pub const WRONG_REF_KIND: Code = Code::new("validate.wrong_ref_kind");
/// Two resources of the same kind have the same name.
pub const DUPLICATE_NAME: Code = Code::new("validate.duplicate_name");

/// An agent uses something that the profile leaves out.
pub const EXCLUDED_REF: Code = Code::new("validate.excluded_ref");
/// A pattern of the profile matches nothing.
pub const UNMATCHED_PATTERN: Code = Code::new("validate.unmatched_pattern");

/// Every code of this module.
pub const CODES: &[Code] = &[
    UNRESOLVED_REF,
    AMBIGUOUS_REF,
    WRONG_REF_KIND,
    DUPLICATE_NAME,
    EXCLUDED_REF,
    UNMATCHED_PATTERN,
];

/// Resources of every pack after applying a profile.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Selection {
    /// What the profile includes.
    pub ir: Ir,
    /// What it leaves out, with its description.
    pub excluded: BTreeMap<ResourceId, Option<String>>,
}

/// Joins the packs into a model sorted by identifier, with what a profile includes.
///
/// # Errors
///
/// Returns every reference that cannot be resolved, every repeated name and every pattern that
/// matches nothing.
pub fn assemble(
    packs: Vec<ParsedPack>,
    profile: Option<&Profile>,
) -> Result<Checked<Selection>, Diagnostics> {
    let stays = |id: &ResourceId| profile.is_none_or(|profile| profile.includes(id));
    let mut findings = Findings::default();
    let mut ir = Ir::default();
    let mut agents = Vec::new();
    for pack in packs {
        ir.rules.extend(pack.rules);
        ir.skills.extend(pack.skills);
        ir.commands.extend(pack.commands);
        ir.hooks.extend(pack.hooks);
        ir.mcp_servers.extend(pack.mcp_servers);
        agents.extend(pack.agents);
    }
    let ids = |kind| {
        let ids = ir.metas().map(|meta| &meta.id);
        let ids = ids.filter(move |id| id.kind == kind);
        ids.cloned().collect::<BTreeSet<ResourceId>>()
    };
    let skills = ids(ResourceKind::Skill);
    let servers = ids(ResourceKind::McpServer);
    let resolve = |agent: Agent<RawRef>| {
        let mut own = Findings::default();
        let mut resolve = |references: &[RawRef], kind, known| {
            let found = references.iter();
            let found = found.filter_map(|raw| {
                let found = own.keep(find(raw, &agent.meta.id, kind, known))?;
                if let Some(profile) = profile.filter(|_| !stays(&found)) {
                    own.push(excluded_ref(raw, &agent.meta.id, &found, profile));
                }
                Some(found)
            });
            found.collect::<Vec<ResourceId>>()
        };
        let agent_skills = resolve(&agent.skills, ResourceKind::Skill, &skills);
        let agent_servers = resolve(&agent.mcp_servers, ResourceKind::McpServer, &servers);
        if stays(&agent.meta.id) {
            findings.absorb_for(own, &agent.meta.id);
        }
        Agent {
            meta: agent.meta,
            prompt: agent.prompt,
            model: agent.model,
            skills: agent_skills,
            mcp_servers: agent_servers,
        }
    };
    ir.agents = agents.into_iter().map(resolve).collect();
    ir.rules.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));
    ir.skills.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));
    ir.agents.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));
    ir.commands.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));
    ir.hooks.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));
    ir.mcp_servers.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));
    let excluded = match profile {
        Some(profile) => apply(profile, &mut ir, &mut findings),
        None => BTreeMap::new(),
    };
    reject_duplicates(&ir, &mut findings);
    for hook in &ir.hooks {
        let mut own = Findings::default();
        check_hook(hook, &mut own);
        findings.absorb_for(own, &hook.meta.id);
    }
    for server in &ir.mcp_servers {
        let mut own = Findings::default();
        check_server(server, &mut own);
        findings.absorb_for(own, &server.meta.id);
    }
    findings.into_result(Some(Selection { ir, excluded }))
}

/// Leaves only what a profile includes and returns the rest.
fn apply(
    profile: &Profile,
    ir: &mut Ir,
    findings: &mut Findings,
) -> BTreeMap<ResourceId, Option<String>> {
    for pattern in profile.unmatched(ir.metas().map(|meta| &meta.id)) {
        findings.push(
            Diagnostic::error(
                UNMATCHED_PATTERN,
                format!("`{}` no coincide con ningún recurso", pattern.text),
                "corrígelo o quítalo; sin perfil, `hydor status` muestra los que hay",
            )
            .at(pattern.location.clone()),
        );
    }
    let stays = |meta: &Meta| profile.includes(&meta.id);
    let excluded = ir.metas().filter(|meta| !stays(meta));
    let excluded = excluded.map(|meta| (meta.id.clone(), meta.description.clone()));
    let excluded = excluded.collect();
    ir.rules.retain(|rule| stays(&rule.meta));
    ir.skills.retain(|skill| stays(&skill.meta));
    ir.agents.retain(|agent| stays(&agent.meta));
    ir.commands.retain(|command| stays(&command.meta));
    ir.hooks.retain(|hook| stays(&hook.meta));
    ir.mcp_servers.retain(|server| stays(&server.meta));
    excluded
}

fn excluded_ref(raw: &RawRef, from: &ResourceId, id: &ResourceId, profile: &Profile) -> Diagnostic {
    let name = &profile.name;
    Diagnostic::error(
        EXCLUDED_REF,
        format!("`{from}` usa `{id}`, que el perfil `{name}` no incluye"),
        format!("inclúyelo en `[profiles.{name}]`, o quítalo del agent"),
    )
    .at(raw.location.clone())
}

/// Finds the resource that a reference names, among all the ones of its kind.
fn find(
    raw: &RawRef,
    from: &ResourceId,
    kind: ResourceKind,
    known: &BTreeSet<ResourceId>,
) -> Result<ResourceId, Diagnostic> {
    let text = &raw.text;
    if let Ok(id) = ResourceId::parse(text) {
        if id.kind != kind {
            return Err(Diagnostic::error(
                WRONG_REF_KIND,
                format!("`{text}` no es de tipo `{}`", kind.as_str()),
                format!("aquí solo se admiten recursos de tipo `{}`", kind.as_str()),
            )
            .at(raw.location.clone()));
        }
        return match known.get(&id) {
            Some(id) => Ok(id.clone()),
            None => Err(unresolved(raw, id.name.as_str(), kind, known)),
        };
    }
    let matches: Vec<&ResourceId> = known.iter().filter(|id| id.name.as_str() == text).collect();
    let own = matches.iter().find(|id| id.pack == from.pack);
    match (own, matches.as_slice()) {
        (Some(id), _) | (None, [id]) => Ok((*id).clone()),
        (None, []) => Err(unresolved(raw, text, kind, known)),
        (None, several) => {
            let ids: Vec<String> = several.iter().map(|id| format!("`{id}`")).collect();
            Err(Diagnostic::error(
                AMBIGUOUS_REF,
                format!("`{text}` está en varios packs"),
                format!("usa el identificador completo: {}", ids.join(" o ")),
            )
            .at(raw.location.clone()))
        }
    }
}

/// Most typos between a name and the one suggested. Names only have one byte per letter.
const MAX_TYPOS: usize = 2;

fn unresolved(
    raw: &RawRef,
    name: &str,
    kind: ResourceKind,
    known: &BTreeSet<ResourceId>,
) -> Diagnostic {
    let similar = known
        .iter()
        .filter(|id| id.name.as_str().len().abs_diff(name.len()) <= MAX_TYPOS)
        .map(|id| (distance(id.name.as_str(), name), id))
        .filter(|(distance, _)| *distance <= MAX_TYPOS)
        .min();
    let help = match similar {
        Some((_, id)) => format!("¿querías decir `{id}`?"),
        None => "corrige el nombre, o añade a `[sources]` el pack que lo contiene".to_owned(),
    };
    let message = format!(
        "no existe ningún recurso de tipo `{}` llamado `{}`",
        kind.as_str(),
        raw.text
    );
    Diagnostic::error(UNRESOLVED_REF, message, help).at(raw.location.clone())
}

/// Letters to add, remove or change to go from one name to another.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let change = diagonal + usize::from(x != *y);
            diagonal = row[j + 1];
            row[j + 1] = change.min(diagonal + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

fn reject_duplicates(ir: &Ir, findings: &mut Findings) {
    let mut seen: BTreeMap<(ResourceKind, &Name), &Meta> = BTreeMap::new();
    for meta in ir.metas() {
        if let Some(other) = seen.insert((meta.id.kind, &meta.id.name), meta) {
            findings.push(
                Diagnostic::error(
                    DUPLICATE_NAME,
                    format!("`{}` y `{}` tienen el mismo nombre", other.id, meta.id),
                    "excluye uno en el perfil, cambia su nombre o quita de `[sources]` uno de los packs",
                )
                .with_resource(meta.id.clone())
                .at(Location::start(&meta.file)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::RelPath;
    use crate::pack::{PackTree, parse_pack};
    use crate::profile::Pattern;

    fn assemble(packs: Vec<ParsedPack>) -> Result<Checked<Ir>, Diagnostics> {
        super::assemble(packs, None).map(|checked| Checked {
            value: checked.value.ir,
            notes: checked.notes,
        })
    }

    fn profile(include: &[&str], exclude: &[&str]) -> Profile {
        let read = |patterns: &[&str]| {
            let patterns = patterns.iter();
            let patterns = patterns.map(|text| Pattern::parse(text, Location::start("hydor.toml")));
            patterns.map(Option::unwrap).collect()
        };
        Profile {
            name: "backend".to_owned(),
            include: read(include),
            exclude: read(exclude),
        }
    }

    #[test]
    fn a_profile_chooses_resources() {
        let packs = vec![
            pack("h", &[REVIEW, ("rules/a.md", ""), ("rules/b.md", "")]),
            pack("c", &[REVIEW]),
        ];
        let profile = profile(&["h:*", "c:*"], &["h:rule/b", "c:skill/review"]);
        let selection = super::assemble(packs, Some(&profile)).unwrap().value;
        let ids: Vec<String> = selection
            .ir
            .metas()
            .map(|meta| meta.id.to_string())
            .collect();
        assert_eq!(ids, ["h:rule/a", "h:skill/review"]);
        let excluded: Vec<String> = selection.excluded.keys().map(ToString::to_string).collect();
        assert_eq!(excluded, ["c:skill/review", "h:rule/b"]);
        assert_eq!(
            selection.excluded.values().next().unwrap().as_deref(),
            Some("x")
        );
    }

    #[test]
    fn reports_unmatched_pattern() {
        let profile = profile(&[], &["h:skill/revew"]);
        let errors = super::assemble(vec![pack("h", &[REVIEW])], Some(&profile));
        let errors = errors.unwrap_err().into_vec();
        assert_eq!((errors.len(), errors[0].code), (1, UNMATCHED_PATTERN));
        assert_eq!(errors[0].location.as_ref().unwrap().file, "hydor.toml");
    }

    #[test]
    fn excluded_reference_does_not_move() {
        let packs = || {
            vec![
                pack("h", &[REVIEW, agent("skills: [review]\n")]),
                pack("c", &[REVIEW]),
            ]
        };
        let without = profile(&[], &["h:skill/review"]);
        let errors = super::assemble(packs(), Some(&without))
            .unwrap_err()
            .into_vec();
        assert_eq!((errors.len(), errors[0].code), (1, EXCLUDED_REF));
        let error = &errors[0];
        assert!(error.message.contains("h:skill/review") && error.message.contains("backend"));
        assert_eq!(error.location.as_ref().unwrap().line, 3);
        let other = profile(&[], &["c:skill/review"]);
        let ir = super::assemble(packs(), Some(&other)).unwrap().value.ir;
        assert_eq!(ir.agents[0].skills[0].to_string(), "h:skill/review");
        let nobody = profile(&["c:*"], &[]);
        assert!(super::assemble(packs(), Some(&nobody)).is_ok());
    }

    /// Files of a pack as `(path, frontmatter)`.
    fn pack(name: &str, files: &[(&str, &str)]) -> ParsedPack {
        let manifest = "schema_version = 1\n[pack]\nname = \"p\"\n".to_owned();
        let files = files
            .iter()
            .map(|(path, fields)| (*path, format!("---\ndescription: x\n{fields}---\nx\n")));
        let files = std::iter::once(("hydor-pack.toml", manifest)).chain(files);
        let files = files.map(|(path, text)| (RelPath::parse(path).unwrap(), text.into_bytes()));
        let tree = PackTree::new(name, files).unwrap();
        parse_pack(&Name::parse(name).unwrap(), &tree)
            .unwrap()
            .value
    }

    const REVIEW: (&str, &str) = ("skills/review/SKILL.md", "");

    fn agent(reference: &'static str) -> (&'static str, &'static str) {
        ("agents/a.md", reference)
    }

    fn resolved(packs: Vec<ParsedPack>) -> Vec<String> {
        let ir = assemble(packs).unwrap().value;
        ir.agents[0]
            .skills
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    fn error(packs: Vec<ParsedPack>) -> Diagnostic {
        let mut errors = assemble(packs).unwrap_err().into_vec();
        assert_eq!(errors.len(), 1, "{errors:?}");
        errors.remove(0)
    }

    #[test]
    fn joins_resources_sorted_by_identifier() {
        let one = pack("b", &[("rules/z.md", ""), ("rules/a.md", "")]);
        let two = pack("a", &[("rules/m.md", ""), ("commands/c.md", "")]);
        let ir = assemble(vec![one, two]).unwrap().value;
        let ids: Vec<String> = ir.metas().map(|meta| meta.id.to_string()).collect();
        assert_eq!(ids, ["a:rule/m", "b:rule/a", "b:rule/z", "a:command/c"]);
    }

    #[test]
    fn measures_typos() {
        for (a, b, expected) in [
            ("a", "a", 0),
            ("review", "revew", 1),
            ("ab", "ba", 2),
            ("", "abc", 3),
        ] {
            assert_eq!((distance(a, b), distance(b, a)), (expected, expected));
        }
    }

    #[test]
    fn prefers_same_pack() {
        let own = pack("h", &[REVIEW, agent("skills: [review]\n")]);
        let ids = resolved(vec![own, pack_with_other_name()]);
        assert_eq!(ids, ["h:skill/review"]);
    }

    fn pack_with_other_name() -> ParsedPack {
        pack("c", &[("skills/other/SKILL.md", "")])
    }

    #[test]
    fn finds_unique_match_in_other_pack() {
        for reference in ["skills: [review]\n", "skills: [\"c:skill/review\"]\n"] {
            let own = pack("h", &[agent(reference)]);
            assert_eq!(
                resolved(vec![own, pack("c", &[REVIEW])]),
                ["c:skill/review"]
            );
        }
    }

    #[test]
    fn rejects_ambiguous_name() {
        let own = pack("h", &[agent("skills: [review]\n")]);
        let packs = vec![own, pack("c", &[REVIEW]), pack("s", &[REVIEW])];
        let errors = assemble(packs).unwrap_err().into_vec();
        let ambiguous = errors
            .iter()
            .find(|error| error.code == AMBIGUOUS_REF)
            .unwrap();
        let help = ambiguous.help.as_deref().unwrap();
        assert!(
            help.contains("c:skill/review") && help.contains("s:skill/review"),
            "{help}"
        );
        assert_eq!(ambiguous.location.as_ref().unwrap().line, 3);
    }

    #[test]
    fn locates_unresolved_reference() {
        let found = error(vec![pack("h", &[agent("skills: [zzz]\n")])]);
        assert_eq!(found.code, UNRESOLVED_REF);
        let at = found.location.unwrap();
        assert_eq!(
            (at.file.as_str(), at.line, at.column),
            ("h/agents/a.md", 3, 10)
        );
        assert_eq!(found.resource.unwrap().to_string(), "h:agent/a");
    }

    #[test]
    fn suggests_similar_name() {
        for reference in ["skills: [revew]\n", "skills: [\"h:skill/reveiw\"]\n"] {
            let found = error(vec![pack("h", &[REVIEW, agent(reference)])]);
            assert_eq!(found.code, UNRESOLVED_REF);
            let help = found.help.unwrap();
            assert!(help.contains("`h:skill/review`"), "{help}");
        }
    }

    /// Pack with servers of these names.
    fn servers(name: &str, names: &[&str]) -> ParsedPack {
        let manifest = "schema_version = 1\n[pack]\nname = \"p\"\n";
        let mut files = vec![("hydor-pack.toml".to_owned(), manifest)];
        let server = "[stdio]\ncommand = \"a\"\n";
        files.extend(
            names
                .iter()
                .map(|name| (format!("mcp/{name}.toml"), server)),
        );
        let files = files.into_iter();
        let files = files.map(|(path, text)| (RelPath::parse(&path).unwrap(), text.into()));
        let tree = PackTree::new(name, files).unwrap();
        parse_pack(&Name::parse(name).unwrap(), &tree)
            .unwrap()
            .value
    }

    #[test]
    fn resolves_server_in_other_pack() {
        let own = pack("h", &[agent("mcp_servers: [db]\n")]);
        let ir = assemble(vec![own, servers("c", &["db"])]).unwrap().value;
        let ids: Vec<String> = ir.agents[0]
            .mcp_servers
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(ids, ["c:mcp/db"]);
    }

    #[test]
    fn locates_unresolved_server() {
        let own = pack("h", &[agent("mcp_servers: [bd]\n")]);
        let found = error(vec![own, servers("c", &["db"])]);
        assert_eq!(found.code, UNRESOLVED_REF);
        assert_eq!(found.location.unwrap().line, 3);
        assert!(found.help.unwrap().contains("c:mcp/db"));
        let own = pack("h", &[REVIEW, agent("mcp_servers: [\"h:skill/review\"]\n")]);
        assert_eq!(error(vec![own]).code, WRONG_REF_KIND);
    }

    #[test]
    fn rejects_reference_to_other_kind() {
        let files = [
            ("rules/estilo.md", ""),
            agent("skills: [\"h:rule/estilo\"]\n"),
        ];
        assert_eq!(error(vec![pack("h", &files)]).code, WRONG_REF_KIND);
    }

    #[test]
    fn rejects_duplicate_name_across_packs() {
        let found = error(vec![pack("h", &[REVIEW]), pack("c", &[REVIEW])]);
        assert_eq!(found.code, DUPLICATE_NAME);
        assert!(
            found
                .help
                .as_ref()
                .unwrap()
                .contains("excluye uno en el perfil")
        );
        let message = &found.message;
        assert!(message.contains("c:skill/review") && message.contains("h:skill/review"));
        let different = [("commands/review.md", ""), ("rules/review.md", "")];
        assert!(assemble(vec![pack("h", &[REVIEW]), pack("c", &different)]).is_ok());
    }
}
