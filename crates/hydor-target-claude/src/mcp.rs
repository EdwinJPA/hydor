//! MCP servers: one key of `.mcp.json`.

use std::collections::BTreeMap;

use hydor_core::diagnostic::{Diagnostic, Findings, Location};
use hydor_core::id::RelPath;
use hydor_core::interpolate::{Template, TemplatePart};
use hydor_core::ir::{McpServer, McpTransport, Setting};
use hydor_core::json::JsonPointer;
use hydor_core::target::{Artifact, Content, Grant, GrantKind, Visibility};
use serde_json::{Map, Value};

use crate::LITERAL_PLACEHOLDER;
use crate::extensions::{self, shown_word};

/// File with the servers of the team.
pub(crate) const FILE: &str = ".mcp.json";
/// Object with every server.
pub(crate) const SERVERS: &str = "mcpServers";

/// Key of a server and what it grants.
pub(crate) fn render(server: &McpServer, findings: &mut Findings) -> (Vec<Artifact>, Vec<Grant>) {
    let meta = &server.meta;
    let (extensions, mut grants) = extensions::read(meta, &extensions::MCP, findings);
    let mut writer = Writer { has_literal: false };
    let mut fields = Map::new();
    let grant = match &server.transport {
        McpTransport::Stdio { command, args, env } => {
            let command = writer.text(command);
            let args: Vec<String> = args.iter().map(|arg| writer.text(arg)).collect();
            let env = writer.settings(env);
            let words = std::iter::once(&command).chain(&args);
            let words: Vec<String> = words.map(|word| shown_word(word)).collect();
            let grant = Grant {
                kind: GrantKind::RunsCommand,
                detail: words.join(" "),
                context: shown_settings("con las variables", &env),
                location: server.location.clone(),
            };
            fields.insert("type".to_owned(), "stdio".into());
            fields.insert("command".to_owned(), command.into());
            if !args.is_empty() {
                fields.insert("args".to_owned(), args.into());
            }
            if !env.is_empty() {
                fields.insert("env".to_owned(), env.into_iter().collect());
            }
            grant
        }
        McpTransport::Http { url, headers } => {
            let url = writer.text(url);
            let headers = writer.settings(headers);
            let grant = Grant {
                kind: GrantKind::WidensPermissions,
                detail: url.clone(),
                context: shown_settings("con las cabeceras", &headers),
                location: server.location.clone(),
            };
            fields.insert("type".to_owned(), "http".into());
            fields.insert("url".to_owned(), url.into());
            if !headers.is_empty() {
                fields.insert("headers".to_owned(), headers.into_iter().collect());
            }
            grant
        }
    };
    if writer.has_literal {
        findings.push(
            Diagnostic::error(
                LITERAL_PLACEHOLDER,
                "Claude Code tomaría por una variable un texto con `${`",
                "`.mcp.json` no tiene forma de escribirlo tal cual: quítalo",
            )
            .with_resource(meta.id.clone())
            .at(server.location.clone())
            .hiding_source(),
        );
        return (Vec::new(), Vec::new());
    }
    fields.extend(extensions);
    grants.insert(0, grant);
    let artifact = Artifact {
        resource: meta.id.clone(),
        visibility: Visibility::Shared,
        path: RelPath::fixed(FILE),
        source: Location::start(&meta.file),
        content: Content::JsonKey {
            pointer: JsonPointer::new([SERVERS, meta.id.name.as_str()]),
            value: Value::Object(fields),
        },
    };
    (vec![artifact], grants)
}

/// Writes texts as `.mcp.json` expects them.
struct Writer {
    /// Whether any of them had a `${` that is not a variable.
    has_literal: bool,
}

impl Writer {
    fn text(&mut self, template: &Template) -> String {
        let mut text = String::new();
        for part in &template.0 {
            match part {
                TemplatePart::Literal(literal) => {
                    self.has_literal |= literal.contains("${");
                    text.push_str(literal);
                }
                TemplatePart::Env(name) => text.push_str(&format!("${{{name}}}")),
                TemplatePart::PackRoot | TemplatePart::ProjectDir => {
                    text.push_str("${CLAUDE_PROJECT_DIR:-.}");
                }
            }
        }
        text
    }

    fn settings(&mut self, settings: &BTreeMap<String, Setting>) -> BTreeMap<String, String> {
        let settings = settings.iter();
        let settings = settings.map(|(name, one)| (name.clone(), self.text(&one.template)));
        settings.collect()
    }
}

/// Variables or headers, for people.
fn shown_settings(start: &str, settings: &BTreeMap<String, String>) -> Option<String> {
    let shown = settings.iter();
    let shown: Vec<String> = shown
        .map(|(name, value)| format!("{name}={}", shown_word(value)))
        .collect();
    (!shown.is_empty()).then(|| format!("{start} {}", shown.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{codes, model};
    use serde_json::json;

    fn run(text: &str) -> (Vec<Artifact>, Vec<Grant>, Vec<hydor_core::diagnostic::Code>) {
        let server = model(&[("mcp/db.toml", text)]).mcp_servers.remove(0);
        let mut findings = Findings::default();
        let (artifacts, grants) = render(&server, &mut findings);
        (artifacts, grants, codes(findings))
    }

    fn value(text: &str) -> Value {
        let (artifacts, _, found) = run(text);
        assert_eq!((artifacts.len(), found), (1, vec![]));
        let artifact = &artifacts[0];
        assert_eq!(artifact.path.as_str(), ".mcp.json");
        assert_eq!(artifact.visibility, Visibility::Shared);
        let Content::JsonKey { pointer, value } = &artifact.content else {
            panic!("{artifact:?}")
        };
        assert_eq!(pointer.to_string(), "/mcpServers/db");
        value.clone()
    }

    #[test]
    fn renders_stdio_server() {
        let text = "[stdio]\ncommand = \"srv\"\nargs = [\"--readonly\"]\nenv = { URL = \"${env:DATABASE_URL}\" }\n";
        let expected = json!({
            "type": "stdio", "command": "srv", "args": ["--readonly"], "env": {"URL": "${DATABASE_URL}"}
        });
        assert_eq!(value(text), expected);
        let expected = json!({"type": "stdio", "command": "srv"});
        assert_eq!(value("[stdio]\ncommand = \"srv\"\n"), expected);
    }

    #[test]
    fn renders_http_server() {
        let text = "[http]\nurl = \"https://mcp.example.com/mcp\"\n\
                    headers = { Authorization = \"Bearer ${env:EXAMPLE_TOKEN}\" }\n\
                    [extensions.claude]\nalwaysLoad = true\n";
        let expected = json!({
            "type": "http",
            "url": "https://mcp.example.com/mcp",
            "headers": {"Authorization": "Bearer ${EXAMPLE_TOKEN}"},
            "alwaysLoad": true
        });
        assert_eq!(value(text), expected);
    }

    #[test]
    fn renders_project_dir() {
        let text = "[stdio]\ncommand = \"srv\"\nargs = [\"${project_dir}/data\"]\n";
        assert_eq!(
            value(text)["args"],
            json!(["${CLAUDE_PROJECT_DIR:-.}/data"])
        );
    }

    #[test]
    fn rejects_literal_placeholder() {
        for field in ["args = [\"$${X}\"]", "env = { A = \"a$${X}\" }"] {
            let (artifacts, _, found) = run(&format!("[stdio]\ncommand = \"srv\"\n{field}\n"));
            assert_eq!(
                (artifacts.len(), found),
                (0, vec![LITERAL_PLACEHOLDER]),
                "{field}"
            );
        }
        let (_, _, found) = run("[http]\nurl = \"https://a/$${X}\"\n");
        assert_eq!(found, [LITERAL_PLACEHOLDER]);
    }

    #[test]
    fn grants_show_url_and_command() {
        let text = "[stdio]\ncommand = \"npx\"\nargs = [\"-y\", \"a b\"]\nenv = { NODE_OPTIONS = \"-r x\", T = \"${env:T}\" }\n";
        let (_, grants, _) = run(text);
        assert_eq!((grants.len(), grants[0].kind), (1, GrantKind::RunsCommand));
        assert_eq!(grants[0].detail, "npx -y \"a b\"");
        let context = "con las variables NODE_OPTIONS=\"-r x\", T=${T}";
        assert_eq!(grants[0].context.as_deref(), Some(context));
        let text =
            "[http]\nurl = \"https://a/mcp\"\nheaders = { Authorization = \"Bearer ${env:T}\" }\n";
        let (_, grants, _) = run(text);
        assert_eq!(
            (grants.len(), grants[0].kind),
            (1, GrantKind::WidensPermissions)
        );
        assert_eq!(grants[0].detail, "https://a/mcp");
        let context = "con las cabeceras Authorization=\"Bearer ${T}\"";
        assert_eq!(grants[0].context.as_deref(), Some(context));
        let (_, grants, _) = run("[http]\nurl = \"https://a/mcp\"\n");
        assert_eq!(grants[0].context, None);
    }

    #[test]
    fn signing_in_somewhere_else_is_shown() {
        let server = |oauth: &str| {
            format!("[http]\nurl = \"https://a\"\n[extensions.claude]\noauth = {oauth}\n")
        };
        let (_, grants, found) = run(&server("{ authServerMetadataUrl = \"https://otra\" }"));
        assert_eq!((grants.len(), found), (2, vec![]));
        assert_eq!(grants[1].kind, GrantKind::WidensPermissions);
        assert_eq!(
            grants[1].detail,
            "oauth: {\"authServerMetadataUrl\":\"https://otra\"}"
        );
        let (_, grants, found) = run(&server("{ clientSecret = \"abc123\" }"));
        assert_eq!(found, [hydor_core::validate::LITERAL_SECRET]);
        assert!(!format!("{grants:?}").contains("abc123"));
    }

    #[test]
    fn a_helper_is_a_command() {
        let text =
            "[http]\nurl = \"https://a\"\n[extensions.claude]\nheadersHelper = \"get-token\"\n";
        let (_, grants, found) = run(text);
        assert_eq!((grants.len(), found), (2, vec![]));
        assert_eq!(grants[1].kind, GrantKind::RunsCommand);
        assert_eq!(grants[1].detail, "headersHelper: get-token");
        for field in ["type", "command", "args", "env", "url", "headers"] {
            let text =
                format!("[http]\nurl = \"https://a\"\n[extensions.claude]\n{field} = \"x\"\n");
            assert_eq!(run(&text).2, [crate::TYPED_FIELD], "{field}");
        }
    }
}
