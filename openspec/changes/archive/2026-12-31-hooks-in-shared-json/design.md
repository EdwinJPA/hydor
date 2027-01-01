# Design

## Context

**Goals:** que el archivo del usuario solo cambie donde escribe Hydor, y que sus entradas pasen por la misma reconciliación, diario y pruebas que los archivos.

**Non-goals:** claves de objeto (`mcp-servers`).

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::interpolate` | Partir un texto en literales y placeholders | `diagnostic` |
| `hydor-core::pack::hook` | Leer hooks | `interpolate` |
| `hydor-core::json` | Punteros, hash de un valor y ediciones | `id` |
| `hydor-core::entries` | Emparejar lo deseado, lo registrado y lo que hay en un arreglo | `json`, `state` |
| `hydor-core::reconcile` | Filas 13 y A1 a A11 | `entries` |
| `hydor-core::validate` | Lo que no puede funcionar en ninguna herramienta | `ir` |
| `hydor-target-claude::{hook, placeholders}` | Entradas y sintaxis por shell | `hydor-core` |
| `hydor-fs::json_edit` | Texto de entrada y ediciones → texto de salida, sin disco | `jsonc-parser` |

## Interfaces

```rust
pub struct Template(Vec<TemplatePart>);
pub enum TemplatePart { Literal(String), PackRoot, ProjectDir, Env(String) }

pub struct Hook { pub meta: Meta, pub event: HookEvent, pub matcher: Option<String>, pub run: HookRun, pub location: Location, pub timeout: Option<NonZeroU32>, pub assets: Vec<Asset> }
pub enum HookRun { Shell { command: Template, shell: Option<ShellKind> }, Exec { program: Template, args: Vec<Template> } }

pub enum JsonEdit {
    Insert(serde_json::Value),
    Replace { index: usize, old: ContentHash, value: serde_json::Value },
    Remove { index: usize, old: ContentHash },
}
fn apply_edits(text: Option<&str>, edits: &[(&JsonPointer, &JsonEdit)], ours: &BTreeSet<JsonPointer>) -> Result<Edited, InvalidJson>;
struct Edited { text: Option<String>, containers: BTreeSet<JsonPointer> }
```

- `FileOp` gana `EditJson { path, array, edit, visibility, before }`: una operación por entrada, porque cada una es de un recurso. `hydor-fs` junta todas las de un archivo en una sola escritura.
- `apply_edits` recibe los contenedores que creó Hydor y quita los que quedan vacíos; sin texto, el archivo se borra.
- `Target` gana `may_edit(file, array)`, con la misma función que `may_own`.
- `Observed` gana, por archivo JSON, los valores de las entradas de cada arreglo que interesa y cuáles tienen un comentario dentro, o el error de lectura.
- `apply_edits` inserta con coma final solo si el archivo ya las usa (ADR-0016), sigue la sangría del archivo y no añade salto de línea final si no lo había.
- Bash: `"${CLAUDE_PROJECT_DIR}/…"` y `"$VAR"`. PowerShell: `"${CLAUDE_PROJECT_DIR}/…"` y `${env:VAR}`. Exec: sin comillas.

## Errors

Códigos nuevos: `pack.invalid_run`, `pack.invalid_timeout`, `pack.unknown_event`, `pack.unknown_placeholder`, `pack.missing_asset`, `pack.duplicate_resource`, `validate.shell_required_for_env`, `validate.env_in_exec`, `validate.exec_script_not_portable`, `target.claude.matcher_ignored`, `target.claude.placeholder_not_expanded`, `fs.invalid_json`, `fs.entry_missing`. Un JSON que no se entiende se señala con su posición, sin mostrar la línea: puede tener secretos.

## Data

- `json_entries` y `created.json_containers`, de `docs/specs/lock-and-state.md`.
- El diario guarda el hash del archivo después, todas las entradas y contenedores de Hydor que tendría, y cuántas veces estaba cada valor que se quita o se sustituye.

## Concurrency

Claude Code escribe en `settings.local.json` mientras se usa. La comprobación previa a la escritura lo detecta: `plan.changed`.

## Dependencies

| Package and version | License | Purpose | Why not existing |
| --- | --- | --- | --- |
| `jsonc-parser` 0.35.0 fijada con `=`, `cst` | MIT | Editar conservando el texto | `serde_json` reescribe el archivo entero |

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Pack → agente | Hook que ejecuta algo distinto de lo que se muestra | La concesión se genera desde la entrada ya traducida |
| Pack → agente | Ruta a un script de otro recurso | `foreign_executable_path` |
| Pack → settings | `extensions.claude` que sobrescribe `command` | Los campos tipados no se admiten en `extensions` |

## Observability

- `-vv` muestra cada archivo escrito, no los valores. El plan ya muestra el puntero de cada edición.

## Performance

N/A.

## Decisions

- El texto nuevo se calcula antes de escribir nada: si el archivo cambió desde el plan, no se aplica ninguna parte.
- El hash del plan no incluye posiciones ni el resto del archivo: que Claude Code escriba otra clave no invalida `--expect-plan`.
- Todas las ediciones de un archivo se aplican en una sola escritura: así el diario decide con un hash por archivo.
- Cada entrada se localiza por su índice antes de cambiar ninguna: así el orden no importa.
- El editor se llevaría el comentario que sigue a lo que se quita. En ese caso se deja una marca en su lugar, con un texto que no está en el archivo ni en lo que se escribe, y se corta al final.

## Risks

- `jsonc-parser` cambia el formato que conserva (RSK-9) → versión exacta y pruebas de ida y vuelta.

## Architecture feedback

None

## Open questions

None
