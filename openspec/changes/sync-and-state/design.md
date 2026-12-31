# Design

## Context

**Goals:** una función pura que decide y un aplicador que solo obedece, comprobable en cada punto de corte.

**Non-goals:** `clean`, `--force` y `--diff` (`clean-and-drift`); aprobaciones (`execution-trust`); JSON compartido (`hooks-in-shared-json`).

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::state` | `State`, `Origin`, `Journal`, lectura, comprobación de destinos y recuperación | `id`, `target` |
| `hydor-core::lock` | `Lock`, lectura y escritura en TOML | `id` |
| `hydor-core::reconcile` | Filas 1 a 12 y 14, regla de recurso completo y orden de las operaciones | `state`, `target` |
| `hydor-fs::store` | Leer y escribir state y lock; `ProjectLock` | `hydor-core` |
| `hydor-fs::observe` | Observar también lo registrado y el diario | `hydor-core` |
| `hydor-fs::apply` | Diario, comprobación previa, operaciones y cierre | `store` |
| `hydor-fs::atomic` | Temporal, permisos, cambio de nombre y reintento en Windows | — |
| `hydor-cli::app::{sync, status}` | Casos de uso | Todos |

## Interfaces

```rust
pub enum Origin { Created, Adopted }
pub struct Record { pub hash: ContentHash, pub resource: ResourceId, pub origin: Origin }
impl State {
    pub fn parse(source: &SourceText, targets: &[&dyn Target]) -> Result<Self, Diagnostics>;
    pub fn to_json(&self) -> String;
    pub fn recover(self, observed: &Observed, folders: &BTreeSet<RelPath>) -> Recovered;
}
pub struct Recovered { pub state: State, pub temps: Vec<RelPath> }

pub fn reconcile(target: TargetId, desired: &DesiredState, current: Current<'_>) -> TargetPlan;
pub struct Current<'a> { pub records: &'a BTreeMap<RelPath, Record>, pub folders: &'a BTreeSet<RelPath>, pub temps: &'a [RelPath], pub observed: &'a Observed }
pub struct Change { pub resource: ResourceId, pub action: Action, pub operations: Vec<FileOp>, pub adopted: Vec<RelPath> }
pub enum Action { Create, Update, Delete, Adopt }
pub enum FileOp {
    Write { path: RelPath, bytes: Vec<u8>, executable: bool, before: Option<ContentHash> },
    Delete { path: RelPath, before: ContentHash },
}

pub struct Job<'a> { pub root: &'a Path, pub plan: &'a Plan, pub state: &'a State, pub temps: &'a [RelPath], pub lock: &'a str }
pub enum Stop { Failed { path: Option<RelPath>, error: Box<Diagnostic> }, Interrupted }
pub fn apply(job: Job<'_>) -> Result<(), Stop>;
pub fn apply_until(job: Job<'_>, checkpoint: &mut dyn FnMut() -> ControlFlow<()>) -> Result<(), Stop>;

pub struct ProjectLock(std::fs::File);
impl ProjectLock { pub fn acquire(root: &Path) -> Result<Self, Diagnostics>; }
```

- `apply_until` existe para las pruebas de corte: llama a `checkpoint` tras cada paso, y un `Break` devuelve el control sin limpiar nada, como si el proceso hubiera muerto.
- `Plan` se ordena por destino; `apply` ejecuta el orden de `docs/specs/lock-and-state.md`.
- Lo que se olvida no es un cambio: aparece como aviso en `TargetPlan::notes`.
- `TargetPlan::records` es lo que quedará registrado cuando todo se aplique; si algo falla, cada operación pendiente conserva su registro anterior.

## Errors

- Códigos nuevos: `fs.drift`, `fs.locked`, `fs.kept_adopted`, `fs.kept_edited`, `fs.kept_blocked`, `state.invalid`, `state.unsupported_version`, `state.foreign_destination`, `lock.invalid`, `lock.unsupported_version`, `plan.changed`.
- La ayuda de `fs.drift` nombra dos salidas: excluir el recurso para conservar la versión propia, y `--force` para la del pack. `--force` llega en `clean-and-drift`; hasta entonces la ayuda solo ofrece la primera.

## Data

- State y lock: `docs/specs/lock-and-state.md`. Se escriben solo si su contenido cambia.
- `.hydor/state.json` y `.hydor/sync.lock` se crean en el primer `sync` que tiene algo que registrar.
- Sin migraciones: es la primera versión.

## Concurrency

- `ProjectLock` usa `File::try_lock` sobre `.hydor/sync.lock`; el sistema lo libera al morir el proceso.
- Si otra ejecución borra `.hydor/` mientras se pide el bloqueo, se reintenta. Windows contesta entonces «acceso denegado» y macOS, «argumento no válido».
- Nada de `.hydor/` se abre si es un enlace, y un temporal que ya existe se borra en vez de abrirse: un repositorio puede traerlos.
- `plan` y `status` no lo toman y pueden ver un `sync` a medias: aplican la recuperación en memoria, sin escribirla.

## Dependencies

| Package and version | License | Purpose | Why not existing |
| --- | --- | --- | --- |
| `tracing` 0.1.45, `tracing-subscriber` 0.3.24 | MIT | `-v` y `-vv` hacia `stderr` | La biblioteca estándar no registra por niveles |

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Repositorio → Hydor | State commiteado que registra archivos ajenos, o con un diario que los nombra | `Target::may_own` y la forma del temporal, antes de usar nada |
| Proyecto → disco | Symlink en el destino o en una carpeta superior | Se comprueba al observar y justo antes de escribir |
| Usuario o agente → proyecto | Edición durante el `sync` | `before` se compara con el disco antes de cada operación |

## Observability

- `-v`: etapa y duración. `-vv`: cada operación con su ruta. Nunca contenido de archivos.

## Performance

N/A: NFR-8 se mide en `git-sources-and-lock`.

## Decisions

- Sin `tempfile` en el producto: el nombre del temporal lo fija el diario, y `std::fs::rename` ya sustituye el archivo también en Windows.
- El nombre del temporal va en el diario, en vez de buscar restos por patrón: así nunca se borra un archivo que Hydor no creó.
- Los archivos nuevos se crean con modo `0644`, o `0755` si son ejecutables. Uno que se actualiza conserva su modo.
- El cambio de nombre se reintenta en Windows hasta 5 veces en 500 ms si otro proceso tiene el archivo abierto.

## Risks

- Un antivirus retiene el archivo más de 500 ms → `fs.io` con una ayuda que lo explica, y el diario permite repetir.

## Architecture feedback

None

## Open questions

None
