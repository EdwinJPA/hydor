//! Servers of the Model Context Protocol: `mcp/<name>.toml`.

use std::collections::BTreeMap;

use super::resources::{Draft, Reader, check_name, texts};
use super::{
    INVALID_ENV_NAME, INVALID_TRANSPORT, INVALID_URL, INVALID_VALUE, MANIFEST_CODES,
    UNEXPECTED_FILE, UNKNOWN_PLACEHOLDER, UNSUPPORTED_PLACEHOLDER,
};
use crate::diagnostic::{Diagnostic, Findings, Location};
use crate::document::{Entry, Fields, Node, NodeValue};
use crate::id::{ResourceId, ResourceKind};
use crate::interpolate::{Template, TemplatePart};
use crate::ir::{McpServer, McpTransport, Setting};

impl Reader<'_> {
    pub(super) fn mcp_servers(&self, findings: &mut Findings) -> Vec<McpServer> {
        let mut servers = Vec::new();
        for (path, inside, bytes) in self.inside("mcp") {
            let name = inside.strip_suffix(".toml");
            let Some(name) = name.filter(|name| !name.contains('/')) else {
                findings.push(
                    Diagnostic::error(
                        UNEXPECTED_FILE,
                        "en `mcp/` solo puede haber archivos `.toml`, sin subcarpetas",
                        "muévelo a su sitio o sácalo de esa carpeta",
                    )
                    .at(Location::start(self.tree.display(path))),
                );
                continue;
            };
            if let Some(id) = self.identify(ResourceKind::McpServer, name, path, findings) {
                let mut own = Findings::default();
                servers.extend(self.server(&id, path, bytes, &mut own));
                own.hide_sources();
                findings.absorb_for(own, &id);
            }
        }
        servers
    }

    fn server(
        &self,
        id: &ResourceId,
        path: &str,
        bytes: &[u8],
        own: &mut Findings,
    ) -> Option<McpServer> {
        let codes = &MANIFEST_CODES;
        let source = own.keep(self.tree.text(path, bytes))?;
        let root = own.keep(Node::from_toml(&source, codes))?;
        let NodeValue::Table(entries) = &root.value else {
            return None;
        };
        let start = root.location.clone();
        let known = ["name", "description", "stdio", "http", "extensions"];
        let fields = Fields::new(entries, start.clone(), &known, codes, own);
        if let Some(entry) = fields.get("name") {
            own.keep(check_name(entry, id));
        }
        let transport = match (fields.get("stdio"), fields.get("http")) {
            (Some(stdio), None) => read_stdio(stdio, own),
            (None, Some(http)) => read_http(http, own),
            (None, None) => {
                own.push(invalid_transport("falta `[stdio]` o `[http]`", &start));
                None
            }
            (Some(one), Some(other)) => {
                let last = (&one.key_location).max(&other.key_location);
                own.push(invalid_transport(
                    "`[stdio]` y `[http]` no pueden ir juntos",
                    last,
                ));
                None
            }
        };
        let draft = Draft {
            id,
            file: source.file.clone(),
            fields,
            body: String::new(),
            body_location: start,
        };
        let meta = draft.meta(None, own);
        let (transport, location) = transport?;
        Some(McpServer {
            meta,
            transport,
            location,
        })
    }
}

fn invalid_transport(message: &str, location: &Location) -> Diagnostic {
    let help =
        "un servidor tiene un solo transporte: `[stdio]`, un programa, o `[http]`, una dirección";
    Diagnostic::error(INVALID_TRANSPORT, message, help).at(location.clone())
}

fn read_stdio(entry: &Entry, own: &mut Findings) -> Option<(McpTransport, Location)> {
    let entries = own.keep(entry.table(&MANIFEST_CODES))?;
    let at = entry.key_location.clone();
    let fields = Fields::new(
        entries,
        at,
        &["command", "args", "env"],
        &MANIFEST_CODES,
        own,
    );
    let command = fields.required("command", own)?;
    let text = own.keep(command.text(&MANIFEST_CODES))?;
    let location = command.node.location.clone();
    if text.trim().is_empty() {
        let empty = Diagnostic::error(INVALID_VALUE, "`command` está vacío", "escribe el programa");
        own.push(empty.at(location.clone()));
    }
    let command = own.keep(read_template(text, &location));
    let args = fields.get("args").map(|entry| texts(entry, own));
    let args = args.unwrap_or_default().into_iter();
    let args: Vec<Template> = args
        .filter_map(|(text, location)| own.keep(read_template(text, location)))
        .collect();
    let env = fields.get("env").map(|entry| {
        read_settings(entry, own, |name, _| {
            let is_part = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
            let starts_well = !name.starts_with(|first: char| first.is_ascii_digit());
            let is_name = !name.is_empty() && starts_well && name.bytes().all(is_part);
            (!is_name).then(|| {
                Diagnostic::error(
                    INVALID_ENV_NAME,
                    format!("`{name}` no puede ser el nombre de una variable"),
                    "usa letras, números y guiones bajos, sin empezar por un número",
                )
            })
        })
    });
    let transport = McpTransport::Stdio {
        command: command?,
        args,
        env: env.unwrap_or_default(),
    };
    Some((transport, location))
}

fn read_http(entry: &Entry, own: &mut Findings) -> Option<(McpTransport, Location)> {
    let entries = own.keep(entry.table(&MANIFEST_CODES))?;
    let at = entry.key_location.clone();
    let fields = Fields::new(entries, at, &["url", "headers"], &MANIFEST_CODES, own);
    let url = fields.required("url", own)?;
    let text = own.keep(url.text(&MANIFEST_CODES))?;
    let location = url.node.location.clone();
    let url = own.keep(read_template(text, &location));
    if url.as_ref().is_some_and(|url| Address::of(url).is_none()) {
        own.push(
            Diagnostic::error(
                INVALID_URL,
                "la dirección del servidor no es válida",
                "empieza por `https://` o `http://` y no lleva usuario ni contraseña",
            )
            .at(location.clone()),
        );
    }
    let headers = fields.get("headers").map(|entry| {
        read_settings(entry, own, |name, value| {
            let is_part =
                |byte: u8| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte);
            let is_name = !name.is_empty() && name.bytes().all(is_part);
            (!is_name || value.contains(char::is_control)).then(|| {
                Diagnostic::error(
                    INVALID_VALUE,
                    "una cabecera tiene un nombre o un valor que HTTP no admite",
                    "usa letras, números y guiones en el nombre, y una sola línea en el valor",
                )
            })
        })
    });
    let transport = McpTransport::Http {
        url: url?,
        headers: headers.unwrap_or_default(),
    };
    Some((transport, location))
}

fn read_settings(
    entry: &Entry,
    own: &mut Findings,
    check: impl Fn(&str, &str) -> Option<Diagnostic>,
) -> BTreeMap<String, Setting> {
    let mut settings = BTreeMap::new();
    for setting in own.keep(entry.table(&MANIFEST_CODES)).unwrap_or_default() {
        let Some(text) = own.keep(setting.text(&MANIFEST_CODES)) else {
            continue;
        };
        if let Some(problem) = check(&setting.key, text) {
            own.push(problem.at(setting.key_location.clone()));
            continue;
        }
        if let Some(template) = own.keep(read_template(text, &setting.node.location)) {
            let location = setting.key_location.clone();
            settings.insert(setting.key.clone(), Setting { template, location });
        }
    }
    settings
}

fn read_template(text: &str, location: &Location) -> Result<Template, Diagnostic> {
    let template = Template::parse(text).map_err(|_| {
        Diagnostic::error(
            UNKNOWN_PLACEHOLDER,
            "hay un placeholder que no existe",
            "usa `${project_dir}` o `${env:VAR}`; para escribir `${` tal cual, `$${`",
        )
        .at(location.clone())
    })?;
    if template.0.contains(&TemplatePart::PackRoot) {
        return Err(Diagnostic::error(
            UNSUPPORTED_PLACEHOLDER,
            "un servidor todavía no puede usar archivos del pack",
            "usa un programa instalado aparte, por ejemplo con `npx` o `uvx`",
        )
        .at(location.clone()));
    }
    Ok(template)
}

/// What matters of the address of a server.
pub(crate) struct Address {
    pub(crate) is_secure: bool,
    /// Name or number, without the port. A variable counts as a name that nobody knows.
    pub(crate) host: String,
}

impl Address {
    /// Reads an address, unless it is not valid or carries a user.
    pub(crate) fn of(url: &Template) -> Option<Self> {
        const UNKNOWN: &str = "${…}";
        let parts = url.0.iter().enumerate().map(|(index, part)| match part {
            TemplatePart::Literal(text) => Some(text.as_str()),
            _ if index == 0 => None,
            _ => Some(UNKNOWN),
        });
        let parts = parts.collect::<Option<Vec<&str>>>()?;
        let is_visible =
            |text: &&str| !text.contains(|c: char| c.is_whitespace() || c.is_control());
        if !parts.iter().all(is_visible) {
            return None;
        }
        let first = parts.first()?.to_ascii_lowercase();
        let is_secure = first.starts_with("https://");
        let scheme = if is_secure { "https://" } else { "http://" };
        let rest = first.strip_prefix(scheme)?.to_owned();
        let has_end = rest.contains(['/', '?', '#']);
        let rest = if has_end {
            rest
        } else {
            rest + &parts[1..].concat()
        };
        let authority = rest.split(['/', '?', '#']).next()?;
        let host = match authority.strip_prefix('[') {
            Some(inside) => inside.split(']').next()?,
            None => authority.split(':').next()?,
        };
        let is_valid = !host.is_empty() && !authority.contains('@');
        is_valid.then(|| Self {
            is_secure,
            host: host.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::testing::{found, parse};

    fn server(text: &str) -> McpServer {
        let pack = parse(&[("mcp/db.toml", text)]).unwrap().value;
        pack.mcp_servers.into_iter().next().unwrap()
    }

    fn literal(text: &str) -> TemplatePart {
        TemplatePart::Literal(text.to_owned())
    }

    fn env(name: &str) -> TemplatePart {
        TemplatePart::Env(name.to_owned())
    }

    #[test]
    fn reads_stdio_server() {
        let text = "description = \"Base\"\n\n[stdio]\ncommand = \"srv\"\nargs = [\"--readonly\", \"${project_dir}\"]\n\
                    env = { DATABASE_URL = \"${env:DATABASE_URL}\", LOG = \"debug\" }\n\
                    [extensions.claude]\ntimeout = 5\n";
        let server = server(text);
        assert_eq!(server.meta.id.to_string(), "p:mcp/db");
        assert_eq!(server.meta.description.as_deref(), Some("Base"));
        assert_eq!(server.meta.extensions["claude"]["timeout"].value, 5);
        let McpTransport::Stdio {
            command,
            args,
            env: variables,
        } = &server.transport
        else {
            panic!("{:?}", server.transport)
        };
        assert_eq!(command.0, [literal("srv")]);
        let expected = [
            Template(vec![literal("--readonly")]),
            Template(vec![TemplatePart::ProjectDir]),
        ];
        assert_eq!(args.as_slice(), expected);
        assert_eq!(variables["DATABASE_URL"].template.0, [env("DATABASE_URL")]);
        assert_eq!(variables["LOG"].template.0, [literal("debug")]);
        assert_eq!((server.location.line, server.location.column), (4, 11));
    }

    #[test]
    fn reads_http_server_with_header() {
        let text = "[http]\nurl = \"https://mcp.example.com/mcp\"\n\
                    headers = { Authorization = \"Bearer ${env:EXAMPLE_TOKEN}\" }\n";
        let server = server(text);
        let McpTransport::Http { url, headers } = &server.transport else {
            panic!("{:?}", server.transport)
        };
        assert_eq!(url.0, [literal("https://mcp.example.com/mcp")]);
        let header = &headers["Authorization"];
        assert_eq!(
            header.template.0,
            [literal("Bearer "), env("EXAMPLE_TOKEN")]
        );
        assert_eq!((header.location.line, header.location.column), (3, 13));
    }

    #[test]
    fn rejects_two_transports() {
        let stdio = "[stdio]\ncommand = \"a\"\n";
        let http = "[http]\nurl = \"https://a\"\n";
        let error = |text: &str| found(&[("mcp/db.toml", text)]);
        assert_eq!(
            error(&format!("{stdio}{http}")),
            ["pack.invalid_transport p/mcp/db.toml:3:2"]
        );
        assert_eq!(
            error("description = \"x\"\n"),
            ["pack.invalid_transport p/mcp/db.toml:1:1"]
        );
        assert_eq!(error("[stdio]\n"), ["pack.missing_field p/mcp/db.toml:1:2"]);
        assert_eq!(error("[http]\n"), ["pack.missing_field p/mcp/db.toml:1:2"]);
        assert_eq!(
            error("[stdio]\ncommand = \" \"\n"),
            ["pack.invalid_value p/mcp/db.toml:2:11"]
        );
        assert_eq!(
            error("[stdio]\ncommand = \"a\"\nurl = \"b\"\n"),
            ["pack.unknown_field p/mcp/db.toml:3:1"]
        );
    }

    #[test]
    fn rejects_pack_root() {
        for field in [
            "command = \"${pack_root}/a\"",
            "command = \"a\"\nargs = [\"${pack_root}/a\"]",
            "command = \"a\"\nenv = { A = \"${pack_root}\" }",
        ] {
            let errors = found(&[("mcp/db.toml", &format!("[stdio]\n{field}\n"))]);
            assert_eq!(errors.len(), 1);
            assert!(
                errors[0].starts_with("pack.unsupported_placeholder"),
                "{errors:?}"
            );
        }
        let errors = found(&[("mcp/db.toml", "[stdio]\ncommand = \"${x}\"\n")]);
        assert_eq!(errors, ["pack.unknown_placeholder p/mcp/db.toml:2:11"]);
    }

    #[test]
    fn rejects_url_without_http_scheme() {
        let error = |url: &str| found(&[("mcp/db.toml", &format!("[http]\nurl = \"{url}\"\n"))]);
        for url in [
            "",
            "mcp.example.com",
            "ftp://a",
            "ws://a",
            "https://",
            "https:///a",
            "${env:URL}/mcp",
            "https://user:clave@a/mcp",
            "https://${env:USER}:${env:CLAVE}@a/mcp",
            "https://?x",
            "https://a b/",
        ] {
            assert_eq!(error(url), ["pack.invalid_url p/mcp/db.toml:2:7"], "{url}");
        }
        for url in [
            "https://${env:HOST}/mcp",
            "HTTPS://a",
            "http://localhost:3000/a@b",
            "https://a/mcp?org=${env:ORG}",
            "https://a?x=1",
        ] {
            let text = format!("[http]\nurl = \"{url}\"\n");
            assert!(parse(&[("mcp/db.toml", &text)]).is_ok(), "{url}");
        }
    }

    #[test]
    fn rejects_invalid_names() {
        for (fields, code) in [
            (
                "[stdio]\ncommand = \"a\"\nenv = { \"A B\" = \"x\" }",
                "pack.invalid_env_name",
            ),
            (
                "[stdio]\ncommand = \"a\"\nenv = { \"1A\" = \"x\" }",
                "pack.invalid_env_name",
            ),
            (
                "[http]\nurl = \"https://a\"\nheaders = { \"A B\" = \"x\" }",
                "pack.invalid_value",
            ),
            (
                "[http]\nurl = \"https://a\"\nheaders = { \"A\\n\" = \"x\" }",
                "pack.invalid_value",
            ),
            (
                "[http]\nurl = \"https://a\"\nheaders = { A = \"x\\ny\" }",
                "pack.invalid_value",
            ),
        ] {
            let errors = found(&[("mcp/db.toml", fields)]);
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert!(errors[0].starts_with(code), "{errors:?}");
        }
        let errors = found(&[("mcp/a/b.toml", "")]);
        assert_eq!(errors, ["pack.unexpected_file p/mcp/a/b.toml:1:1"]);
    }

    #[test]
    fn errors_never_carry_the_text_of_the_file() {
        for text in [
            "[stdio]\ncommand = \"a\"\nenv = { A = \"abc123\", B = \"${x}\" }\n",
            "[stdio]\ncommand = \"a\"\nenv = { A = \"abc123\" oops }\n",
            "nada = \"abc123\"\n[stdio]\ncommand = \"a\"\n",
            "[stdio]\ncommand = \"a\"\nenv = { A = \"x${abc123\" }\n",
            "[stdio]\ncommand = \"a\"\nargs = [\"${abc123}\"]\n",
        ] {
            for error in parse(&[("mcp/db.toml", text)]).unwrap_err().into_vec() {
                assert!(error.hides_source, "{error:?}");
                assert!(!format!("{error:?}").contains("abc123"), "{error:?}");
            }
        }
    }
}
