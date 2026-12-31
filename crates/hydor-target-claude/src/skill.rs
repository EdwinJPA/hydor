//! Skills: `.claude/skills/<name>/`.

use hydor_core::diagnostic::{Diagnostic, Findings, Location};
use hydor_core::id::RelPath;
use hydor_core::ir::Skill;
use hydor_core::pack::path_error;
use hydor_core::target::{Artifact, Grant, GrantKind, Visibility};
use serde_json::Value;

use crate::{embedded, extensions, frontmatter};

/// Files of a skill and what it grants.
pub(crate) fn render(
    skill: &Skill,
    findings: &mut Findings,
) -> Result<(Vec<Artifact>, Vec<Grant>), Diagnostic> {
    let meta = &skill.meta;
    let (extensions, mut grants) = extensions::read(meta, &extensions::SKILL, findings);
    let mut fields = vec![("name", Value::from(meta.id.name.as_str()))];
    if let Some(description) = &meta.description {
        fields.push(("description", description.as_str().into()));
    }
    if !skill.invocation.by_user {
        fields.push(("user-invocable", false.into()));
    }
    if !skill.invocation.by_model {
        fields.push(("disable-model-invocation", true.into()));
    }
    let extensions = extensions.iter();
    fields.extend(extensions.map(|(key, value)| (key.as_str(), value.clone())));
    grants.extend(
        embedded::commands(&skill.body)
            .into_iter()
            .map(|found| Grant {
                kind: GrantKind::RunsCommand,
                detail: found.command,
                location: Location {
                    line: skill.body_location.line.saturating_add(found.line),
                    ..skill.body_location.clone()
                },
            }),
    );

    let artifact = |path: &str, bytes| {
        let path = format!(".claude/skills/{}/{path}", meta.id.name);
        let path = RelPath::parse(&path).map_err(|error| path_error(&meta.file, &path, error))?;
        Ok(Artifact {
            resource: meta.id.clone(),
            visibility: Visibility::Private,
            path,
            bytes,
            executable: false,
        })
    };
    let main = artifact("SKILL.md", frontmatter::markdown(&fields, &skill.body));
    let assets = skill.assets.iter();
    let assets = assets.map(|asset| artifact(asset.path.as_str(), asset.bytes.clone()));
    let artifacts = std::iter::once(main).chain(assets);
    Ok((artifacts.collect::<Result<_, Diagnostic>>()?, grants))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydor_core::id::Name;
    use hydor_core::pack::{PackTree, parse_pack};

    fn skill(frontmatter: &str, body: &str) -> Skill {
        let text = format!("---\ndescription: \"x: y\"\n{frontmatter}---\n{body}");
        let files = [
            (
                "hydor-pack.toml",
                "schema_version = 1\n[pack]\nname = \"p\"\n".to_owned(),
            ),
            ("skills/review/SKILL.md", text),
            ("skills/review/docs/lista.md", "- uno\n".to_owned()),
        ];
        let files = files.map(|(path, text)| (RelPath::parse(path).unwrap(), text.into_bytes()));
        let tree = PackTree::new("packs/p", files).unwrap();
        let mut pack = parse_pack(&Name::parse("p").unwrap(), &tree).unwrap().value;
        pack.skills.remove(0)
    }

    fn rendered(skill: &Skill) -> (Vec<(String, String)>, Vec<Grant>) {
        let mut findings = Findings::default();
        let (files, grants) = render(skill, &mut findings).unwrap();
        assert!(findings.into_result(Some(())).is_ok());
        let files = files
            .into_iter()
            .map(|file| {
                (
                    file.path.to_string(),
                    String::from_utf8(file.bytes).unwrap(),
                )
            })
            .collect();
        (files, grants)
    }

    #[test]
    fn renders_skill() {
        let (files, grants) = rendered(&skill("", "Pasos\n"));
        assert_eq!(
            files,
            [
                (
                    ".claude/skills/review/SKILL.md".to_owned(),
                    "---\nname: \"review\"\ndescription: \"x: y\"\n---\nPasos\n".to_owned()
                ),
                (
                    ".claude/skills/review/docs/lista.md".to_owned(),
                    "- uno\n".to_owned()
                )
            ]
        );
        assert_eq!(grants, []);
    }

    #[test]
    fn renders_invocation_flags_and_extensions_in_order() {
        let fields = "invocation:\n  model: false\nextensions:\n  claude:\n    model: opus\n    effort: low\n";
        let (files, _) = rendered(&skill(fields, ""));
        assert_eq!(
            files[0].1,
            "---\nname: \"review\"\ndescription: \"x: y\"\ndisable-model-invocation: true\n\
             effort: \"low\"\nmodel: \"opus\"\n---\n"
        );
        let (files, _) = rendered(&skill("invocation:\n  user: false\n", ""));
        assert!(files[0].1.contains("\nuser-invocable: false\n---\n"));
    }

    #[test]
    fn embedded_command_needs_trust() {
        let (_, grants) = rendered(&skill("", "Hola\n!`git status`\n"));
        let [grant] = grants.as_slice() else {
            panic!("expected one grant: {grants:?}")
        };
        assert_eq!(
            (grant.kind, grant.detail.as_str()),
            (GrantKind::RunsCommand, "git status")
        );
        assert_eq!(grant.location.file, "packs/p/skills/review/SKILL.md");
        assert_eq!(grant.location.line, 5);
    }
}
