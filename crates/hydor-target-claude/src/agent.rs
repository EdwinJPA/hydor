//! Agents: `.claude/agents/<name>.md`.

use hydor_core::diagnostic::Findings;
use hydor_core::ir::Agent;
use hydor_core::target::{Artifact, Grant};
use serde_json::Value;

use crate::{extensions, file};

/// File of an agent and what it grants.
pub(crate) fn render(agent: &Agent, findings: &mut Findings) -> (Artifact, Vec<Grant>) {
    let meta = &agent.meta;
    let (extensions, grants) = extensions::read(meta, &extensions::AGENT, findings);
    let mut fields: Vec<(&str, Value)> = vec![("name", meta.id.name.as_str().into())];
    if let Some(description) = &meta.description {
        fields.push(("description", description.as_str().into()));
    }
    if let Some(model) = &agent.model {
        fields.push(("model", model.as_str().into()));
    }
    if !agent.skills.is_empty() {
        let skills = agent.skills.iter().map(|skill| skill.name.as_str());
        fields.push(("skills", skills.collect()));
    }
    if !agent.mcp_servers.is_empty() {
        let servers = agent.mcp_servers.iter();
        let servers = servers.map(|server| server.name.as_str());
        fields.push(("mcpServers", servers.collect()));
    }
    fields.extend(extensions::borrowed(&extensions));
    let artifact = file::single(meta, ".claude/agents", &fields, &agent.prompt);
    (artifact, grants)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{codes, model, only};
    use hydor_core::target::GrantKind;

    fn agent(fields: &str) -> Agent {
        let text = format!("---\ndescription: Revisa\n{fields}---\nEres\n");
        let files = [
            ("agents/reviewer.md", text.as_str()),
            ("skills/review/SKILL.md", "---\ndescription: x\n---\n"),
        ];
        model(&files).agents.remove(0)
    }

    fn with_extension(field: &str) -> (Vec<Grant>, Vec<hydor_core::diagnostic::Code>) {
        let agent = agent(&format!("extensions:\n  claude:\n    {field}\n"));
        let mut findings = Findings::default();
        let (_, grants) = render(&agent, &mut findings);
        (grants, codes(findings))
    }

    #[test]
    fn renders_agent_with_skills() {
        let fields = "model: sonnet\nskills: [\"p:skill/review\"]\nextensions:\n  claude:\n    tools: Read, Bash\n";
        let (path, text) = only(render(&agent(fields), &mut Findings::default()));
        assert_eq!(path, ".claude/agents/reviewer.md");
        assert_eq!(
            text,
            "---\nname: \"reviewer\"\ndescription: \"Revisa\"\nmodel: \"sonnet\"\nskills: [\"review\"]\n\
             tools: \"Read, Bash\"\n---\nEres\n"
        );
        let (_, text) = only(render(&agent(""), &mut Findings::default()));
        assert_eq!(
            text,
            "---\nname: \"reviewer\"\ndescription: \"Revisa\"\n---\nEres\n"
        );
    }

    #[test]
    fn renders_agent_with_servers() {
        let text = "---\ndescription: Revisa\nmcp_servers: [db]\n---\nEres\n";
        let server = ("mcp/db.toml", "[stdio]\ncommand = \"a\"\n");
        let agent = model(&[("agents/reviewer.md", text), server])
            .agents
            .remove(0);
        let (_, text) = only(render(&agent, &mut Findings::default()));
        assert!(text.contains("\nmcpServers: [\"db\"]\n"), "{text}");
    }

    #[test]
    fn accepts_modes_that_do_not_widen() {
        for mode in ["default", "manual", "plan", "dontAsk"] {
            let (grants, codes) = with_extension(&format!("permissionMode: {mode}"));
            assert!(grants.is_empty() && codes.is_empty(), "{mode}");
        }
    }

    #[test]
    fn other_modes_need_trust() {
        for mode in [
            "bypassPermissions",
            "acceptEdits",
            "auto",
            "futuro",
            "[plan]",
            "3",
        ] {
            let (grants, codes) = with_extension(&format!("permissionMode: {mode}"));
            assert_eq!(grants[0].kind, GrantKind::WidensPermissions, "{mode}");
            assert!(codes.is_empty(), "{mode}");
        }
        assert_eq!(
            with_extension("hooks: {}").0[0].kind,
            GrantKind::RunsCommand
        );
        for known in ["memory: user", "initialPrompt: x", "omitClaudeMd: true"] {
            let (grants, codes) = with_extension(known);
            assert_eq!(grants[0].kind, GrantKind::WidensPermissions, "{known}");
            assert!(codes.is_empty(), "{known}");
        }
    }

    #[test]
    fn rejects_inline_servers() {
        assert_eq!(with_extension("mcpServers: [x]").1, [crate::TYPED_FIELD]);
    }
}
