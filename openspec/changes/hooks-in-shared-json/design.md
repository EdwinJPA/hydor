# Design

## Context

**Goals:** que el archivo del usuario solo cambie donde escribe Hydor, y que sus entradas pasen por la misma reconciliación, diario y pruebas que los archivos.

**Non-goals:** claves de objeto (`mcp-servers`).

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::interpolate` | Partir un texto en literales y placeholders | `diagnostic` |
| `hydor-core::pack::hook` | Leer hooks | `interpolate` |
| `hydor-core::canonical` | Hash de un valor JSON | `id` |
| `hydor-core::reconcile` | Filas 13 y A1 a A11 | `canonical` |
| `hydor-target-claude::{hook, placeholders}` | Entradas y sintaxis por shell | `hydor-core` |
| `hydor-fs::json_edit` | Texto de entrada y ediciones → texto de salida, sin disco | `jsonc-parser` |

## Interfaces

```rust
pub struct Template(Vec<TemplatePart>);
pub enum TemplatePart { Literal(String), PackRoot, ProjectDir, Env(String) }

pub struct Hook { pub meta: Meta, pub event: HookEvent, pub matcher: Option<String>, pub run: HookRun, pub timeout: Option<NonZeroU32>, pub assets: Vec<Asset> }
pub enum HookRun { Shell { command: Template, shell: Option<ShellKind> }, Exec { program: Template, args: Vec<Template> } }

pub enum JsonEdit {
    InsertEntry { array: JsonPointer, value: serde_json::Value },
    ReplaceEntry { array: JsonPointer, index: usize, value: serde_json::Value },
    RemoveEntry { array: JsonPointer, index: usize },
    RemoveContainer { pointer: JsonPointer },
}
pub fn apply_edits(text: &str, edits: &[JsonEdit]) -> Result<Edited, JsonEditError>;
pub struct Edited { pub text: String, pub created: Vec<JsonPointer> }
```

- `FileOp` gana `EditJson { path, before, edits }`: una operación por archivo.
- `Observed` gana, por archivo JSON, los hashes de las entradas de cada arreglo que interesa, o el error de lectura.
- `apply_edits` inserta con coma final desactivada, sigue la sangría del archivo y no añade salto de línea final si no lo había.
- Bash: `"${CLAUDE_PROJECT_DIR}/…"` y `"$VAR"`. PowerShell: `"${CLAUDE_PROJECT_DIR}/…"` y `$env:VAR`. Exec: sin comillas.

## Errors

Códigos nuevos: `pack.invalid_run`, `pack.invalid_timeout`, `pack.unknown_event`, `pack.unknown_placeholder`, `pack.missing_asset`, `pack.duplicate_resource`, `validate.shell_required_for_env`, `validate.env_in_exec`, `validate.exec_script_not_portable`, `target.claude.matcher_ignored`, `fs.invalid_json`, `fs.entry_missing`.

## Data

- `json_entries` y `created.json_containers`, de `docs/specs/lock-and-state.md`.
- El diario guarda el hash del archivo antes y después y las ocurrencias de cada valor.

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

- `-vv` muestra el puntero de cada edición, no el valor.

## Performance

N/A.

## Decisions

- Todas las ediciones de un archivo se aplican en una sola escritura: así el diario decide con un hash por archivo.
- Las entradas se quitan de mayor a menor índice, para que los demás no cambien.

## Risks

- `jsonc-parser` cambia el formato que conserva (RSK-9) → versión exacta y pruebas de ida y vuelta.

## Architecture feedback

None

## Open questions

None
