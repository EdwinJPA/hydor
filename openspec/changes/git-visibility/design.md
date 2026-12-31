# Design

## Context

**Goals:** los bloques pasan por el mismo plan, diario y limpieza que lo demás.

**Non-goals:** modificar `.gitignore`, limpiar bloques de worktrees borrados.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::blocks` | Patrones a partir de los artefactos `Private`; filas B1 a B6 | `target`, `state` |
| `hydor-fs::git_layout` | Localizar repositorio, prefijo, worktree y archivo de exclusión | — |
| `hydor-fs::managed_block` | Leer y sustituir un bloque en un texto, sin disco | — |

## Interfaces

```rust
pub struct GitLayout { pub exclude_file: PathBuf, pub prefix: RelPrefix, pub worktree: Option<String> }
pub fn git_layout(project_root: &Path) -> std::io::Result<Option<GitLayout>>;

pub fn exclude_patterns(desired: &DesiredState, prefix: &RelPrefix) -> Vec<String>;
pub fn worktree_patterns(desired: &DesiredState) -> Vec<String>;

pub enum BlockState { Missing, Present { lines: Vec<String> }, Broken }
pub fn read_block(text: &str, id: &str) -> BlockState;
pub fn write_block(text: &str, id: &str, lines: &[String], foreign: &[String]) -> String;
pub fn remove_block(text: &str, id: &str, foreign: &[String], remove_newline: bool) -> String;
```

- Una carpeta que contiene solo artefactos de un recurso se oculta entera, por ejemplo `/.claude/skills/review/`; los archivos sueltos, uno a uno.
- Las líneas ajenas son las del bloque que no salen de los artefactos registrados en el state.
- Los patrones escapan los caracteres especiales de `.gitignore`: `#`, `!`, `*`, `?`, `[`, `\` y el espacio final.
- `FileOp` gana `WriteBlock { file: BlockFile, before, text }`, con `BlockFile::{Exclude, WorktreeInclude}`: el plan nunca lleva una ruta libre de fuera del proyecto.

## Errors

Códigos nuevos: `fs.block_restored`, `fs.broken_block`, `fs.no_git`, `fs.worktree_unsupported`.

## Data

`blocks` del state, de `docs/specs/lock-and-state.md`.

## Concurrency

El archivo de exclusión es común a los worktrees y el bloqueo del proyecto no los cubre. La comprobación previa a la escritura detecta que otro lo cambió y se repite la lectura una vez antes de fallar con `plan.changed`.

## Dependencies

Ninguna nueva.

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Repositorio → máquina | `.git` como archivo que apunta a otra carpeta | El archivo de exclusión solo se acepta si su carpeta contiene `HEAD` y `objects`; no se sigue un symlink |

## Observability

N/A: la de `sync-and-state`.

## Performance

N/A.

## Decisions

- No se ejecuta git para localizar el repositorio: `sync` funciona sin git instalado y no paga un proceso.
- Se ignora por recurso y no con un solo `/.claude/`: el equipo puede tener sus propias skills commiteadas al lado.

## Risks

- EXP-1 no confirma el diseño → `.claude/.gitignore` con el mismo `managed_block`; cambia `git_layout`, no lo demás.

## Architecture feedback

None

## Open questions

None
