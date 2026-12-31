# Design

## Context

**Goals:** reutilizar todo lo de hooks; lo único nuevo es la clave de objeto y el modelo de MCP.

**Non-goals:** servidores con assets, SSE, WebSocket y autenticación OAuth.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::pack::mcp` | Leer servidores | `interpolate` |
| `hydor-core::select` | Referencias a servidores | `ir` |
| `hydor-core::validate` | Secretos literales y direcciones sin cifrar | `ir` |
| `hydor-core::reconcile` | Filas 1 a 14 para claves, con la misma decisión que los archivos | `json` |
| `hydor-target-claude::mcp` | Traducir | `extensions` |
| `hydor-fs::json_edit` | Insertar, sustituir y quitar propiedades | — |

## Interfaces

```rust
pub struct McpServer { pub meta: Meta, pub transport: McpTransport, pub location: Location }
pub enum McpTransport {
    Stdio { command: Template, args: Vec<Template>, env: BTreeMap<String, Setting> },
    Http { url: Template, headers: BTreeMap<String, Setting> },
}
pub struct Setting { pub template: Template, pub location: Location }

pub enum JsonEdit { /* lo anterior */ Set { old: Option<ContentHash>, value: serde_json::Value }, Unset { old: ContentHash } }
pub enum JsonPlace<'a> { Key(&'a JsonPointer), Array(&'a JsonPointer) }
pub struct Destination { pub path: RelPath, pub pointer: Option<JsonPointer> }
```

- `Agent` gana `mcp_servers: Vec<R>`, y `mcp_servers` deja de ser un campo desconocido.
- `Setting` usa `Template`, la secuencia de partes de los hooks, en vez del `ValueRef` de ADR-0007: es la misma idea y evita dos tipos iguales.
- `may_edit` recibe un `JsonPlace`: un state falsificado no puede registrar como clave el arreglo `/hooks/Stop`, que es de todos.
- Nombres sensibles: los de `docs/architecture/ir.md`.
- El editor de JSON se llevaría con la última clave el comentario que tenga detrás en la misma línea. En ese caso la clave se marca y se corta del texto, y el comentario se queda.
- `VAR` cumple `^[A-Za-z_][A-Za-z0-9_]*$`.

## Errors

Códigos nuevos: `pack.invalid_transport`, `pack.invalid_url`, `pack.invalid_env_name`, `validate.insecure_url`, `pack.unsupported_placeholder`, `validate.literal_secret`, `target.claude.literal_placeholder_in_mcp`, `target.claude.invalid_argument_name`. `Diagnostic` gana `hides_source`: todo lo que se dice de un archivo de `mcp/` da la posición sin mostrar la línea, porque un error de sintaxis también enseñaría el secreto que tiene al lado.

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
