# Design

## Context

**Goals:** los bloques pasan por el mismo plan, diario y limpieza que lo demás.

**Non-goals:** modificar `.gitignore`, limpiar bloques de worktrees borrados.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::blocks` | Patrones a partir de los artefactos `Private`; filas B1 a B6 sobre un texto; plan de los bloques | `id`, `diagnostic` |
| `hydor-fs::git_layout` | Localizar repositorio, prefijo, worktree y archivo de exclusión | — |
| `hydor-fs::blocks` | Leer los dos archivos y aplicar un bloque sobre su contenido actual | `git_layout`, `store` |

## Interfaces

```rust
// hydor-core::blocks
pub struct Repository { pub id: String, pub prefix: String }
pub struct Block { pub file: BlockFile, pub id: String, pub lines: BTreeSet<String>, pub registered: Option<BlockRecord> }
impl Block { pub fn rewrite(&self, text: Option<&str>) -> Result<Rewritten, BrokenBlock>; }
pub fn patterns(files: impl IntoIterator<Item = (&ResourceId, &RelPath)>, prefix: &str) -> BTreeSet<String>;
pub struct BlockPlan { pub edits: Vec<BlockEdit>, pub records: Vec<BlockRecord>, pub blockers: Vec<Diagnostic>, pub notes: Vec<Diagnostic> }
impl Blocks<'_> { pub fn plan(&self, texts: &BlockTexts) -> BlockPlan; }

// hydor-fs
pub fn git_layout(root: &Path) -> Option<GitLayout>;
pub fn read_blocks(root: &Path, git: Option<&GitLayout>) -> BlockTexts;
```

- La carpeta de una skill o de los assets de un hook se oculta entera, por ejemplo `/.claude/skills/review/`; los archivos sueltos, uno a uno.
- El cierre del bloque lleva un resumen de sus líneas: si coincide, no hay ninguna ajena, aunque falte el state. Si no, son las que no están registradas ni se desean.
- Los patrones escapan `\`, `*`, `?` y `[`. Los demás caracteres especiales de `.gitignore` solo importan al principio de una línea, que siempre es `/`, o al final, que nunca es un espacio.
- `Plan` gana `blocks`. Cada bloque nombra su archivo con `BlockFile::{Exclude, WorktreeInclude}`: el plan nunca lleva una ruta de fuera del proyecto.

## Errors

Códigos nuevos: `fs.block_restored`, `fs.broken_block`, `fs.block_left`, `fs.worktree_unsupported`.

## Data

`blocks` del state, de `docs/specs/lock-and-state.md`.

## Concurrency

El archivo de exclusión es común a los worktrees y el bloqueo del proyecto no los cubre. `info/hydor.lock` lo protege mientras se lee, se cambia el bloque y se escribe, así que dos `sync` a la vez no se pisan.

## Dependencies

Ninguna nueva.

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Repositorio → máquina | `.git` como archivo que apunta a otra carpeta o a otra máquina | Solo se acepta una carpeta con `HEAD` y `objects`; no se sigue un symlink ni una ruta de red |
| Repositorio → archivo de exclusión | Nombres de carpeta con caracteres de patrón o saltos de línea | Se escapan; lo que no cabe en una línea se sustituye por `*` |

## Observability

N/A: la de `sync-and-state`.

## Performance

N/A.

## Decisions

- Los bloques forman una parte propia del plan, `blocks`, y no son operaciones de un recurso: ninguno los pide ni se aprueban.
- El state guarda las líneas de cada bloque, no un hash: al quitar un recurso, su línea ya no sale de ningún artefacto y parecería del usuario.
- Sin git no se avisa: no hay nada que ocultar, y el aviso saldría en cada orden.
- `plan` en un worktree nuevo solo muestra que falta su bloque. Con hooks o servidores, también pide sus aprobaciones, que son por carpeta.
- EXP-1 confirma el diseño: Claude Code copia lo que solo ignora `.git/info/exclude`.
- Claude Code crea los worktrees en `.claude/worktrees/`, así que una fuente `path` de fuera del repositorio no se encuentra desde ellos. Lo generado llega igual; no se reescribe la ruta, porque el manifiesto es del equipo.
- No se ejecuta git para localizar el repositorio: `sync` funciona sin git instalado y no paga un proceso.
- Se ignora por recurso y no con un solo `/.claude/`: el equipo puede tener sus propias skills commiteadas al lado.

## Risks

- Otra versión de Claude Code deja de copiar lo que ignora `.git/info/exclude` → `.claude/.gitignore` con el mismo bloque; cambia `git_layout`, no lo demás.

## Architecture feedback

None

## Open questions

None
