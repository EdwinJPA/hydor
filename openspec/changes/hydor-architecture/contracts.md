# Contracts

Los contratos viven en `docs/specs/` (ADR-0015). Aquí está lo que cambia en cada uno; los JSON de ejemplo de `schemas/` son la forma exacta.

## Interfaces

| Interface | Provider | Consumers | Style and version | Schema |
| --- | --- | --- | --- | --- |
| Manifiesto | Usuario | `hydor-core` | TOML, `schema_version = 1` | `docs/specs/manifest.md` |
| Pack [modified] | Autor de packs | `hydor-core` | Carpeta con TOML y Markdown, 1 | `docs/specs/pack.md` |
| Lock [modified] | `hydor-fs` | `hydor-source` | TOML, 1 | `docs/specs/lock-and-state.md` |
| State [modified] | `hydor-fs` | `hydor-core` | JSON, 1 | `schemas/state.example.json` |
| Aprobaciones [new] | `hydor-fs` | `hydor-core` | JSON, 1 | `schemas/approvals.example.json` |
| Salida `--json` [modified] | `hydor-cli` | Integración continua, app gráfica | JSON, 1 | `schemas/plan.example.json` |
| Trait `Target` [modified] | `hydor-core` | Targets | Rust, interno | Más abajo |
| Configuración de Claude Code [modified] | Anthropic | `hydor-target-claude` | Archivos | `docs/architecture/target-claude.md` |

### Trait `Target` [modified]

```rust
pub trait Target {
    fn id(&self) -> TargetId;
    fn capabilities(&self) -> Capabilities;
    fn may_own(&self, destination: &Destination) -> bool;
    fn render(&self, ir: &Ir, options: &TargetOptions) -> Result<Checked<DesiredState>, Diagnostics>;
}

pub struct DesiredState { pub artifacts: Vec<Artifact>, pub grants: BTreeMap<ResourceId, Vec<Grant>> }

pub struct Artifact { pub resource: ResourceId, pub visibility: Visibility, pub content: ArtifactContent }

pub enum Visibility { Private, Shared }

pub enum ArtifactContent {
    File { path: RelPath, bytes: Vec<u8>, executable: bool },
    JsonKey { file: RelPath, pointer: JsonPointer, value: serde_json::Value },
    JsonEntry { file: RelPath, array: JsonPointer, value: serde_json::Value },
}

pub struct Grant { pub kind: GrantKind, pub detail: String }

pub enum GrantKind { RunsCommand, WidensPermissions, UnknownField }
```

- `may_own` dice si el target podría generar ese destino. Un state que registra otro, también en el diario, es `state.foreign_destination`.
- `Visibility::Shared` marca lo que se commitea: `.mcp.json` y, con `hooks_file = "project"`, `settings.json`. Lo demás es `Private` y se oculta a git.
- Un hook guarda en `pointer` el arreglo de su evento, por ejemplo `/hooks/PostToolUse`.

`Checked<T>` lleva el valor y los avisos. `Diagnostics` lleva al menos un error y todos los que se encontraron.

### Pack [modified]

- `RelPath` rechaza además: los caracteres `< > : " | ? *`, los de control, los componentes que acaban en punto o espacio y la barra invertida (H10).
- Dos destinos generados que solo difieren en mayúsculas son un error `target.destination_collision` (H10).
- Un asset no puede llamarse `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` ni `.mcp.json`, ni estar dentro de una carpeta `.claude`, sin distinguir mayúsculas: `pack.reserved_name`. Así se cumple CON-3.
- Normalización, la misma para el hash y para lo que se escribe: un archivo que es UTF-8 válido y sin bytes `NUL` es texto y sus `CRLF` pasan a `LF`; el resto se copia igual. El BOM inicial se quita solo en los archivos que Hydor interpreta, no en los assets.
- Un hook puede llevar `extensions.claude.event`, que en Claude Code sustituye al evento neutral. `event` sigue siendo obligatorio.
- Límites de NFR-9, con código `pack.limit_exceeded`.
- Un archivo que es un puntero de Git LFS es un error `pack.lfs_pointer`.

### Lock [modified]

El hash de un pack cubre solo `hydor-pack.toml` y las seis carpetas de recursos (H8). Se calcula con SHA-256 sobre `hydor-pack-v1\0` y, por cada archivo ordenado por los bytes de su ruta: longitud de la ruta (u64, little-endian), ruta, longitud del contenido (u64, little-endian) y contenido normalizado.

Las fuentes `path` llevan entrada en el lock desde el primer `sync`. `rev` admite un SHA abreviado; el lock guarda siempre el completo.

`hydor.lock` lo escribe `hydor-fs` con el valor que devuelve `hydor-source` (H12).

### State [modified]

- Cada artefacto lleva `origin`: `created` o `adopted`.
- `created` guarda las carpetas y los contenedores JSON que creó Hydor. El puntero vacío es el archivo entero.
- `json_array_entries` pasa a llamarse `json_entries`, y `managed_blocks`, a `blocks`, con hash y lo que hubo que crear.
- `pending` es el diario; `null` si no hay nada a medias.
- `trust` sale del state y pasa al archivo de aprobaciones (ADR-0012).
- El hash de un valor JSON se calcula sobre su forma con claves ordenadas y sin espacios.
- Reconciliación, bloques, `clean` y recuperación: `data.md`.

### Aprobaciones [new]

Un archivo por proyecto en la carpeta de datos del usuario. El hash de cada recurso es SHA-256 sobre `hydor-trust-v1\0` y, por cada artefacto ordenado por destino: tipo (un byte), ruta, puntero, bit ejecutable (un byte) y contenido; los textos y contenidos, precedidos de su longitud (u64, little-endian).

### Línea de comandos [modified]

- Desaparece `sync --adopt-existing`.
- `clean --force`: borra también lo adoptado y lo editado a mano.
- Desaparece `hydor forget` (Q15).
- `--force=<destino>`, repetible: sobrescribe ese archivo, o esa clave con la forma `<archivo>#<puntero>`, aunque no sea de Hydor. `--force` sin valor sobrescribe solo el drift.
- `--approve <id>` vale para cualquier recurso con concesiones, no solo hooks y MCP.
- `status --check-updates`: faltaba en la tabla de opciones.
- `plan` con conflictos o drift los muestra y sale con código 3. `plan --check` da prioridad al 3 sobre el 2.
- Adoptar o tener aprobaciones pendientes no cuenta como cambio para `plan --check`: el disco ya está bien.
- En un proyecto sin state, `plan --check` no cuenta los artefactos `Private` que faltan: comprueba los packs, que `hydor.lock` corresponda al manifiesto y los artefactos `Shared` (Q14). Los bloques que faltan tampoco cuentan.
- `update` cambia solo `hydor.lock`.

### Salida `--json` [modified]

- `trust_reason` y `executes` dejan paso a `trust`: `null`, o el motivo (`new` o `changed`) y la lista de concesiones.
- `action` admite además `adopt`, y `approve` para lo que ya está en disco y solo espera aprobación.
- `op` admite además `remove_json`.
- `kept` de `clean` usa los motivos `adopted`, `edited` y `blocked`.
- `plan` añade `blockers`, con código, destino y recurso, y `summary.adopt`.
- Los códigos propios de Claude pasan de `validate.*` a `target.claude.*`: `matcher_ignored` y `unknown_extension_field`.

### Configuración de Claude Code [modified]

- Un servidor MCP HTTP se escribe con `"type": "http"`; sin él, Claude Code lo omite (H9). Uno stdio, con `"type": "stdio"`.
- `skills` y `mcpServers` de un agent se escriben como lista de nombres. Queda cerrado el punto 3 de S0.2 (H15).
- Lo que se escribe en un JSON compartido sigue el formato del archivo; se retira la regla de 2 espacios y `LF` (ADR-0011).
- Un agent que precarga una skill con `by_model = false` genera el aviso `target.claude.skill_not_preloadable` (H15).
- El frontmatter se escribe con un campo por línea: primero los tipados, en el orden de la tabla; después, `extensions.claude` por orden alfabético. Las cadenas, entre comillas dobles; los valores anidados, en JSON.
- `.worktreeinclude` incluye también `/.hydor/state.json`, para que Hydor reconozca lo suyo en el worktree (H14).
- `target.claude.foreign_executable_path` es un error en todo texto que genera una concesión: `run` de un hook, transporte de MCP, comandos incrustados, `hooks` del frontmatter y `allowed-tools`. Salta con una ruta a `.claude/` fuera de la carpeta del propio recurso, o con `..` detrás de `${pack_root}` o de esa carpeta (ADR-0012).
- Un command no admite `name` ni `paths` en `extensions.claude`.

#### Campos inofensivos de `extensions.claude`

Solo estos quedan exentos de aprobación. Comprobados en la documentación de Claude Code el 2026-12-30.

| Recurso | Exentos |
| --- | --- |
| Skill y command | `when_to_use`, `argument-hint` (solo skill), `arguments`, `disallowed-tools`, `model`, `effort`, `context`, `agent`, `background`, `shell`, `metadata`, `license`, `compatibility`, `paths` (solo skill) y `allowed-tools` con `Read`, `Grep` o `Glob` |
| Agent | `tools`, `disallowedTools`, `maxTurns`, `autoCompactWindow`, `background`, `effort`, `isolation`, `color` y `permissionMode` con `default`, `manual`, `plan` o `dontAsk` |
| Rule | Ninguno: Claude Code solo lee `paths` |
| Hook y MCP | No aplica: siempre piden aprobación |

Conocidos pero no exentos: `hooks`, `allowed-tools` con otras herramientas, `memory`, `initialPrompt`, `omitClaudeMd`, `experimental` y `permissionMode` con `acceptEdits`, `auto` o `bypassPermissions`.

### Git [modified]

- El archivo de exclusión se localiza leyendo `.git`: si es una carpeta, dentro de ella; si es un archivo, por su `gitdir` y su `commondir`. Se busca también en las carpetas superiores.
- Es la única escritura permitida fuera de la raíz del proyecto, junto con la caché y las aprobaciones.
- Los patrones llevan delante la ruta del proyecto dentro del repositorio, y cada proyecto o worktree tiene su propio bloque, con el identificador de `data.md`.
- Sin git no hay bloques, y se informa con `fs.no_git`.
- `.claude/settings.local.json` se excluye si Hydor escribe en él.
- `.worktreeinclude` solo se usa si el proyecto es la raíz del repositorio; en una subcarpeta se informa con `fs.worktree_unsupported`, para no escribir fuera del proyecto.

## Compatibility

- Hasta la primera publicación no hay consumidores externos y los formatos siguen en la versión 1.
- Después: añadir un campo es compatible; quitarlo o cambiar su significado sube `schema_version`.

## Security

| Interface | Authentication | Authorization | Limits |
| --- | --- | --- | --- |
| Fuentes git | La de git del usuario | Protocolos `https`, `ssh` y `file`. `usuario@host:ruta` cuenta como `ssh`, y su usuario no es una credencial | NFR-9 |
| Pack | Hash en el lock | Concesiones (ADR-0012) | NFR-9 |
| State | Ninguna: un repositorio puede traerlo | Solo destinos que un target podría generar, y nunca aprobaciones | Un state que no se entiende es un error |
| Aprobaciones | Permisos del sistema de archivos | Solo el usuario | Una por recurso y contenido |

## Data exposed

| Interface | Fields | Owner entity |
| --- | --- | --- |
| Salida `--json` | Ids, rutas, descripciones, concesiones y diagnósticos | Plan, state |
| `.mcp.json`, `settings` | Definición de hooks y servidores, con nombres de variables | Artefacto |

## Errors

Un solo modelo: `Diagnostic`, con severidad, código, mensaje y, si aplican, ayuda, recurso y posición (archivo, línea y columna). Se acumulan y se ordenan por archivo, línea, columna y código.

## Failure

| Interface | Timeout | Retry | Idempotency |
| --- | --- | --- | --- |
| Fuentes git | El de git; se puede interrumpir | Ninguno automático | Repetir reutiliza la caché |
| Escritura del proyecto | Ninguno | Ninguno; en Windows, hasta 5 intentos en 500 ms si otro proceso tiene el archivo abierto | Diario |
| Bloqueo | No espera | El usuario repite | Sí |
