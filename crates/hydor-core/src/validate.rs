//! What cannot work in any tool, or fails in some system.

use crate::diagnostic::{Code, Diagnostic, Findings};
use crate::interpolate::{Template, TemplatePart};
use crate::ir::{Hook, HookRun, McpServer, McpTransport};
use crate::pack::mcp::Address;

/// A hook uses variables without saying which shell writes them.
pub const SHELL_REQUIRED_FOR_ENV: Code = Code::new("validate.shell_required_for_env");
/// A hook without a shell uses variables, which nobody would expand.
pub const ENV_IN_EXEC: Code = Code::new("validate.env_in_exec");
/// A hook runs a script as if it were a program.
pub const EXEC_SCRIPT_NOT_PORTABLE: Code = Code::new("validate.exec_script_not_portable");

/// A secret is written in a pack.
pub const LITERAL_SECRET: Code = Code::new("validate.literal_secret");
/// What goes to a server travels without encryption.
pub const INSECURE_URL: Code = Code::new("validate.insecure_url");

/// Every code of this module.
pub const CODES: &[Code] = &[
    SHELL_REQUIRED_FOR_ENV,
    ENV_IN_EXEC,
    EXEC_SCRIPT_NOT_PORTABLE,
    LITERAL_SECRET,
    INSECURE_URL,
];

/// Checks one server.
pub(crate) fn check_server(server: &McpServer, findings: &mut Findings) {
    let settings = match &server.transport {
        McpTransport::Stdio { env, .. } => env,
        McpTransport::Http { url, headers } => {
            let address = Address::of(url).filter(|address| {
                let is_local = ["localhost", "127.0.0.1", "::1"].contains(&address.host.as_str());
                !address.is_secure && !is_local
            });
            if let Some(address) = address {
                findings.push(
                    Diagnostic::warning(
                        INSECURE_URL,
                        format!("lo que se envía a `{}` viaja sin cifrar", address.host),
                        "usa `https://` si el servidor lo admite",
                    )
                    .at(server.location.clone())
                    .hiding_source(),
                );
            }
            headers
        }
    };
    for (name, setting) in settings {
        let mut parts = setting.template.0.iter();
        let has_text = parts.clone().next().is_some();
        let has_variable = parts.any(|part| matches!(part, TemplatePart::Env(_)));
        if is_sensitive(name) && has_text && !has_variable {
            let variable = name.to_uppercase().replace('-', "_");
            findings.push(
                Diagnostic::error(
                    LITERAL_SECRET,
                    format!("el valor de `{name}` está escrito en el pack, y parece un secreto"),
                    format!("ponlo en una variable de entorno y escribe `${{env:{variable}}}`; si llegó a un repositorio, cámbialo"),
                )
                .at(setting.location.clone())
                .hiding_source(),
            );
        }
    }
}

/// Whether the name of a variable or a header is usually the one of a secret.
fn is_sensitive(name: &str) -> bool {
    const LAST_WORDS: &[&str] = &[
        "apikey",
        "authorization",
        "cookie",
        "key",
        "password",
        "secret",
        "token",
    ];
    let name = name.to_lowercase();
    let last = name.rsplit(['_', '-']).next().unwrap_or_default();
    LAST_WORDS.contains(&last)
}

/// Checks one hook.
pub(crate) fn check_hook(hook: &Hook, findings: &mut Findings) {
    let has_env = |template: &Template| {
        let mut parts = template.0.iter();
        parts.any(|part| matches!(part, TemplatePart::Env(_)))
    };
    match &hook.run {
        HookRun::Shell {
            command,
            shell: None,
        } if has_env(command) => findings.push(
            Diagnostic::error(
                SHELL_REQUIRED_FOR_ENV,
                "usa `${env:VAR}` sin decir con qué shell se ejecuta",
                "añade `shell = \"bash\"` o `shell = \"powershell\"`: cada uno escribe las variables distinto",
            )
            .at(hook.location.clone()),
        ),
        HookRun::Shell { .. } => {}
        HookRun::Exec { program, args } => {
            if has_env(program) || args.iter().any(has_env) {
                findings.push(
                    Diagnostic::error(
                        ENV_IN_EXEC,
                        "con `program` no hay shell que expanda `${env:VAR}`",
                        "lee la variable dentro del programa, o usa `command` con `shell`",
                    )
                    .at(hook.location.clone()),
                );
            }
            if is_script(program) {
                findings.push(
                    Diagnostic::warning(
                        EXEC_SCRIPT_NOT_PORTABLE,
                        "el programa es un script, que Windows no puede ejecutar así",
                        "usa el intérprete como programa: `program = \"bash\"` y el script en `args`",
                    )
                    .at(hook.location.clone()),
                );
            }
        }
    }
}

fn is_script(program: &Template) -> bool {
    let Some(TemplatePart::Literal(end)) = program.0.last() else {
        return false;
    };
    let end = end.to_ascii_lowercase();
    let mut extensions = [".sh", ".ps1", ".py", ".cmd", ".bat"].iter();
    extensions.any(|extension| end.ends_with(extension))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::testing::parse;

    fn found(run: &str) -> Vec<Code> {
        let text = format!("event = \"stop\"\n[run]\n{run}\n");
        let files = [
            ("hooks/h/hook.toml", text.as_str()),
            ("hooks/h/check.sh", "ls\n"),
        ];
        let hook = parse(&files).unwrap().value.hooks.remove(0);
        let mut findings = Findings::default();
        check_hook(&hook, &mut findings);
        let found = match findings.into_result(Some(())) {
            Ok(checked) => checked.notes,
            Err(errors) => errors.into_vec(),
        };
        found.into_iter().map(|found| found.code).collect()
    }

    #[test]
    fn env_requires_shell() {
        let run = "command = \"echo ${env:TOKEN}\"";
        assert_eq!(found(run), [SHELL_REQUIRED_FOR_ENV]);
        assert_eq!(found(&format!("{run}\nshell = \"bash\"")), []);
        assert_eq!(found("command = \"echo ${project_dir}\""), []);
    }

    #[test]
    fn env_in_exec_is_rejected() {
        assert_eq!(
            found("program = \"a\"\nargs = [\"b\", \"${env:TOKEN}\"]"),
            [ENV_IN_EXEC]
        );
        assert_eq!(found("program = \"${env:HOME}/a\""), [ENV_IN_EXEC]);
    }

    #[test]
    fn warns_about_script_program() {
        for program in ["${pack_root}/check.sh", "a.PS1", "b.py", "c.cmd", "d.bat"] {
            let run = format!("program = \"{program}\"");
            assert_eq!(found(&run), [EXEC_SCRIPT_NOT_PORTABLE], "{program}");
        }
        assert_eq!(
            found("program = \"bash\"\nargs = [\"${pack_root}/check.sh\"]"),
            []
        );
        assert_eq!(found("program = \"tool.exe\""), []);
    }

    /// Diagnostics of a server.
    fn server(text: &str) -> Vec<Diagnostic> {
        let files = [("mcp/db.toml", text)];
        let server = parse(&files).unwrap().value.mcp_servers.remove(0);
        let mut findings = Findings::default();
        check_server(&server, &mut findings);
        match findings.into_result(Some(())) {
            Ok(checked) => checked.notes,
            Err(errors) => errors.into_vec(),
        }
    }

    fn stdio(name: &str, value: &str) -> Vec<Diagnostic> {
        server(&format!(
            "[stdio]\ncommand = \"a\"\nenv = {{ {name} = \"{value}\" }}\n"
        ))
    }

    fn http(name: &str, value: &str) -> Vec<Diagnostic> {
        server(&format!(
            "[http]\nurl = \"https://a\"\nheaders = {{ {name} = \"{value}\" }}\n"
        ))
    }

    #[test]
    fn rejects_literal_secret_without_showing_it() {
        for name in [
            "API_TOKEN",
            "api_key",
            "DB_PASSWORD",
            "X_SECRET",
            "TOKEN",
            "password",
            "APIKEY",
        ] {
            let found = stdio(name, "abc123");
            assert_eq!((found.len(), found[0].code), (1, LITERAL_SECRET), "{name}");
            assert!(!format!("{:?}", found[0]).contains("abc123"));
            assert!(found[0].hides_source);
            assert!(found[0].message.contains(name));
            let expected = format!("${{env:{}}}", name.to_uppercase());
            assert!(
                found[0].help.as_ref().unwrap().contains(&expected),
                "{:?}",
                found[0].help
            );
        }
        for name in [
            "Authorization",
            "cookie",
            "X-Api-Key",
            "Proxy-Authorization",
            "PRIVATE-TOKEN",
        ] {
            let found = http(name, "Bearer abc123");
            assert_eq!((found.len(), found[0].code), (1, LITERAL_SECRET), "{name}");
        }
        assert_eq!(
            stdio("API_TOKEN", "abc${project_dir}")[0].code,
            LITERAL_SECRET
        );
    }

    #[test]
    fn accepts_sensitive_name_with_variable() {
        assert_eq!(http("authorization", "token ${env:GH}"), []);
        assert_eq!(stdio("API_TOKEN", "${env:API_TOKEN}"), []);
        assert_eq!(stdio("API_TOKEN", ""), []);
    }

    #[test]
    fn accepts_ordinary_literal() {
        assert_eq!(stdio("LOG_LEVEL", "debug"), []);
        assert_eq!(stdio("KEYBOARD", "es"), []);
        assert_eq!(http("Accept", "text/plain"), []);
    }

    #[test]
    fn warns_about_plain_http_to_other_host() {
        let url = |url: &str| {
            let found = server(&format!("[http]\nurl = \"{url}\"\n"));
            found.iter().map(|found| found.code).collect::<Vec<_>>()
        };
        for other in [
            "http://mcp.example.com/mcp",
            "HTTP://10.0.0.1",
            "http://${env:HOST}/a",
            "http://localhost.evil.com",
            "http://127.0.0.1.evil.com",
        ] {
            assert_eq!(url(other), [INSECURE_URL], "{other}");
        }
        for local in [
            "http://localhost:3000/mcp",
            "http://127.0.0.1",
            "http://[::1]:80/a",
            "https://a",
        ] {
            assert_eq!(url(local), [], "{local}");
        }
    }
}
