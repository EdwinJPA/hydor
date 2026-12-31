# Design

## Context

**Goals:** que una `Ir` con referencias rotas no se pueda construir.

**Non-goals:** `mcp_servers`, perfiles y aprobaciones.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::pack::agent` | Leer agents con referencias sin resolver | `markdown` |
| `hydor-core::select::link` | Resolver referencias entre packs | `ir` |
| `hydor-core::select::validate` | Nombres únicos | `ir` |
| `hydor-target-claude::agent` | Traducir | `frontmatter`, `extensions` |

## Interfaces

```rust
pub struct Agent<R = ResourceRef> { pub meta: Meta, pub prompt: String, pub model: Option<String>, pub skills: Vec<R> }
pub struct RawRef { pub text: String, pub location: Location }
pub struct ResourceRef { pub id: ResourceId, pub location: Location }

pub struct Catalog { /* recursos de todos los packs, ya enlazados */ }
pub fn link(packs: Vec<ParsedPack>) -> Result<Checked<Catalog>, Diagnostics>;
pub fn validate(catalog: &Catalog) -> Result<Checked<Ir>, Diagnostics>;
```

`ParsedPack` contiene `Agent<RawRef>` e `Ir`, `Agent<ResourceRef>`. `link` sustituye a `assemble`. `validate` recibirá la selección del perfil en `profile-selection`.

## Errors

Códigos nuevos: `validate.unresolved_ref`, `validate.ambiguous_ref`, `validate.wrong_ref_kind`, `validate.duplicate_name`, `pack.empty_body`, `target.claude.skill_not_preloadable`. La ayuda de `unresolved_ref` propone el nombre más parecido, si hay uno a distancia de edición 2 o menos.

## Data

N/A.

## Concurrency

N/A.

## Dependencies

Ninguna nueva. La distancia de edición son unas líneas.

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Pack → agente | `permissionMode`, `hooks` o servidores en línea | Lista de inofensivos y campo tipado |

## Observability

N/A.

## Performance

N/A.

## Decisions

- Un parámetro de tipo para la referencia, en vez de un `Option` dentro: el compilador impide usar una sin resolver.
- Los nombres se resuelven a un id y el target escribe el corto: la unicidad por tipo garantiza que no es ambiguo.

## Risks

- Claude Code precarga como máximo 32 skills por agent → no se comprueba; queda en la documentación del target.

## Architecture feedback

None

## Open questions

None
