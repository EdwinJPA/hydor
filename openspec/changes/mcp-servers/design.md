# Design

## Context

**Goals:** reutilizar todo lo de hooks; lo único nuevo es la clave de objeto y el modelo de MCP.

**Non-goals:** servidores con assets, SSE, WebSocket y autenticación OAuth.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::pack::mcp` | Leer servidores | `interpolate` |
| `hydor-core::select::{link, validate}` | Referencias a servidores; secretos literales | `ir` |
| `hydor-core::reconcile` | Filas 1 a 14 para claves | `canonical` |
| `hydor-target-claude::mcp` | Traducir | `placeholders` |
| `hydor-fs::json_edit` | Insertar, sustituir y quitar propiedades | — |

## Interfaces

```rust
pub struct McpServer { pub meta: Meta, pub transport: McpTransport }
pub enum McpTransport {
    Stdio { command: Template, args: Vec<Template>, env: BTreeMap<String, ValueRef> },
    Http { url: Template, headers: BTreeMap<String, ValueRef> },
}
pub struct ValueRef { pub parts: Vec<ValuePart> }
pub enum ValuePart { Literal(String), Env { var: String } }

pub enum JsonEdit { /* lo anterior */ SetKey { pointer: JsonPointer, value: serde_json::Value }, RemoveKey { pointer: JsonPointer } }
pub enum Destination { File(RelPath), JsonKey { file: RelPath, pointer: JsonPointer } }
```

- `Agent` gana `mcp_servers: Vec<R>`, y `mcp_servers` deja de ser un campo desconocido.
- Nombres sensibles, sin distinguir mayúsculas: terminan en `_TOKEN`, `_KEY`, `_SECRET` o `_PASSWORD`, o son `Authorization` o `Cookie`.
- `VAR` cumple `^[A-Za-z_][A-Za-z0-9_]*$`.

## Errors

Códigos nuevos: `pack.invalid_transport`, `pack.invalid_url`, `pack.invalid_env_name`, `validate.insecure_url`, `pack.unsupported_placeholder`, `validate.literal_secret`, `target.claude.literal_placeholder_in_mcp`. Un diagnóstico sobre un secreto muestra la clave y la posición, y `miette` no recibe el texto de esa línea.

## Data

`json_keys` del state. `.mcp.json` es `Shared`: no se oculta a git.

## Concurrency

Igual que hooks.

## Dependencies

Ninguna nueva.

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Pack → repositorio del equipo | Secreto commiteado | `validate.literal_secret` |
| Error → pantalla y registros | El propio diagnóstico muestra el secreto | No se incluye la línea |
| Pack → agente | Servidor que cambia de URL | La aprobación cubre la clave completa |

## Observability

Los nombres de variables se muestran; sus valores nunca se leen.

## Performance

N/A.

## Decisions

- `http://` hacia otra máquina es un aviso, no un error: hay servidores internos sin TLS, pero el usuario debe saber que las cabeceras viajan sin cifrar.

## Risks

- La heurística de secretos no detecta un secreto con nombre corriente → la documentación recomienda `${env:VAR}` siempre.

## Architecture feedback

None

## Open questions

None
