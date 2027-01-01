# Design

## Context

**Goals:** dos recursos nuevos sin tocar `reconcile`, `apply` ni la salida.

**Non-goals:** agents, referencias y concesiones.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::pack::markdown` | Separar frontmatter y cuerpo; compartido con skills | `diagnostic` |
| `hydor-core::pack::resources` | Leer cada tipo; también skills y agents | `markdown` |
| `hydor-core::ir` | `Rule`, `Command`, `Glob` | `id` |
| `hydor-target-claude::{rule, command, file}` | Traducir; `file` es el artefacto de un solo archivo | `frontmatter`, `extensions`, `embedded` |

## Interfaces

```rust
pub struct Rule { pub meta: Meta, pub body: String, pub paths: Vec<Glob> }
pub struct Command { pub meta: Meta, pub body: String, pub argument_hint: Option<String> }
pub struct Glob(String);
impl Glob { pub fn parse(text: &str) -> Option<Self>; }
```

`Glob::parse` rechaza el texto vacío, la barra inicial, la barra invertida y los componentes `..`. No interpreta el patrón: lo hace Claude Code.

## Errors

Códigos nuevos: `pack.invalid_glob`, `pack.unexpected_file`, `target.claude.name_collision`, `target.claude.unsupported_field`.

## Data

N/A: los artefactos de archivo ya existen.

## Concurrency

N/A.

## Dependencies

Ninguna nueva.

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Pack → agente | Command con comandos incrustados o `allowed-tools` | Misma comprobación que las skills |

## Observability

N/A.

## Performance

N/A.

## Decisions

- `Glob` no valida la sintaxis del patrón: una biblioteca de patrones podría rechazar lo que Claude Code acepta.
- Un `.md` dentro de una subcarpeta de `rules/` o `commands/` es un error y no se ignora: el usuario creería que se instaló.

## Risks

- Claude Code unifica commands y skills y cambia la colisión → está en una sola función del target.

## Architecture feedback

None

## Open questions

None
