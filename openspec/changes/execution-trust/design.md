# Design

## Context

**Goals:** una sola puerta entre el plan y la aplicación, que no dependa del tipo de recurso.

**Non-goals:** concesiones de hooks y MCP como recursos.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::trust` | Hash de confianza, `Approvals`, pendientes | `target`, `id` |
| `hydor-target-claude::{extensions, embedded, foreign}` | Concesiones y rutas ajenas | `hydor-core` |
| `hydor-fs::approvals` | Leer y escribir el archivo del usuario | `atomic` |
| `hydor-cli::ui::trust` | Mostrar lo que pide un recurso, en `plan` y en la pregunta | `hydor-core` |
| `hydor-cli::app::sync` | Exigir las aprobaciones antes de `apply` | Todos |

## Interfaces

```rust
pub struct Approvals(BTreeMap<ResourceId, ContentHash>);
impl Approvals { pub fn of(desired: &DesiredState) -> Self; }
pub enum TrustReason { New, Changed }
pub struct TrustRequest { pub resource: ResourceId, pub reason: TrustReason, pub grants: Vec<Grant>, pub hash: ContentHash }
pub fn pending(desired: &DesiredState, approvals: &Approvals) -> Vec<TrustRequest>;

pub type Ask<'a> = &'a mut dyn FnMut(&TrustRequest) -> bool;

impl ApprovalStore {
    pub fn new(data: &Path, root: &Path) -> Result<Self, Diagnostic>;
    pub fn read(&self) -> Result<Approvals, Diagnostic>;
}
```

- `app::sync` recibe las respuestas de `--yes` y `--approve` y, si hay una persona, una función que pregunta. Sin ella, lo que falta detiene el `sync`.
- `TargetPlan` lleva las aprobaciones que tienen que quedar guardadas; `hydor-fs::apply` las escribe entre el state y el lock.
- `plan_hash` incluye el hash de cada recurso pendiente: `--expect-plan` con `--yes` no puede aprobar otra cosa.
- Los casos de uso reciben la raíz y la carpeta de datos en `Place`; solo `lib.rs` lee variables de entorno.
- En terminal, una pregunta por recurso, con `s` o `n`; Intro sin texto es que no.
- `Change` gana `trust: Option<TrustRequest>` y `Action` gana `Approve`.
- La ruta del proyecto se canoniza y se escribe con `/`; en Windows, con la letra de unidad en mayúscula y sin `\\?\`.

## Errors

Códigos nuevos: `trust.required`, `trust.changed`, `trust.store_invalid`, `cli.unknown_resource`, `cli.invalid_data_folder`, `target.claude.foreign_executable_path`. Desaparece `target.claude.needs_trust`: el snapshot del catálogo lo muestra. Un archivo de aprobaciones ilegible es `trust.store_invalid`: se nombra su ruta y no se sobrescribe.

## Data

`docs/specs/lock-and-state.md`, «Aprobaciones». Se escribe después del state y antes del lock, y se quitan las de recursos que ya no se desean. `clean` las borra cuando no queda nada registrado.

## Concurrency

Dentro del bloqueo del proyecto: cada proyecto tiene su archivo.

## Dependencies

| Package and version | License | Purpose | Why not existing |
| --- | --- | --- | --- |
| `etcetera` 0.11.0 | MIT OR Apache-2.0 | Carpetas de datos, caché y configuración en cada sistema | La biblioteca estándar solo da la carpeta personal |

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Proyecto → aprobaciones | Aprobaciones falsificadas en el repositorio | No se leen del proyecto |
| Pack → terminal | Texto que oculta el comando | Se escapan los caracteres de control y se muestra entero, sin recortar |
| Pack → agente | Campo o valor desconocido | Lista cerrada de inofensivos |
| Pack → agente | Script de otro recurso | `foreign_executable_path` |

## Observability

- `-v` indica cuántas aprobaciones estaban vigentes y cuántas faltaban.

## Performance

N/A.

## Decisions

- El hash cubre todos los artefactos del recurso, no solo el campo con la concesión: el cuerpo de una skill dice al agente cómo usar las herramientas que se le conceden.
- `HYDOR_DATA_DIR` sustituye la carpeta de datos; las pruebas lo usan siempre.

## Risks

- Demasiadas preguntas (RSK-7) → una por recurso y solo cuando cambia; se revisa con los primeros usuarios.

## Architecture feedback

None

## Open questions

None
