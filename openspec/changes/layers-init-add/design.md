# Design

## Context

**Goals:** una sola función combina las capas y cada valor recuerda de qué archivo viene.

**Non-goals:** asistente interactivo, `hydor link`, scope de usuario.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::manifest::layers` | Leer capas parciales y combinarlas | `manifest` |
| `hydor-fs::manifest_edit` | Texto de `hydor.toml` y fuente nueva → texto nuevo, sin disco | `toml_edit` |
| `hydor-cli::app::{init, add}` | Casos de uso | `resolve`, `manifest_edit` |

## Interfaces

```rust
pub struct Layers { pub user: Option<SourceText>, pub project: SourceText, pub local: Option<SourceText> }
pub fn load_manifest(layers: &Layers, known_targets: &BTreeSet<TargetId>) -> Result<Checked<Manifest>, Diagnostics>;

pub fn add_source(text: &str, name: &Name, source: &Source) -> Result<String, ManifestEditError>;
pub fn initial_manifest() -> &'static str;
```

- `load_manifest` sustituye a `parse_manifest` en la CLI.
- `Location.file` de cada valor es el de su capa: un error en la capa de usuario señala su archivo.
- El nombre de la fuente, sin `--name`, es el último segmento de la ruta o URL, sin `.git`, en minúsculas y con `_`, `.` y espacios convertidos en guion. Si no cumple `Name`, `cli.invalid_name` pide `--name`.
- Una ruta se guarda relativa al manifiesto y con `/`. Si está en otra unidad de Windows, se guarda absoluta con un aviso `manifest.absolute_path`.

## Errors

Códigos nuevos: `manifest.already_exists`, `manifest.duplicate_source`, `manifest.not_allowed_in_layer`, `manifest.absolute_path`, `cli.missing_reference`, `cli.invalid_name`.

## Data

`hydor.toml` se escribe con el mismo cambio de nombre atómico. `add` resuelve en la caché y no escribe el lock.

## Concurrency

`init` y `add` toman el bloqueo del proyecto solo si `.hydor/` ya existe; no lo crean.

## Dependencies

| Package and version | License | Purpose | Why not existing |
| --- | --- | --- | --- |
| `toml_edit` 0.25.22 | MIT OR Apache-2.0 | Añadir una fuente conservando el texto | `toml` pierde comentarios al volver a escribir |

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Argumento → manifiesto | URL con credenciales o transporte no admitido | La misma validación que el manifiesto, antes de escribir |

## Observability

- `-v` indica qué capas se leyeron.

## Performance

N/A.

## Decisions

- `add` valida antes de escribir: un manifiesto roto por un comando de Hydor sería culpa de Hydor.
- `HYDOR_CONFIG_DIR` sustituye la carpeta de configuración de usuario; las pruebas lo usan siempre.

## Risks

- La capa local hace que dos personas generen archivos distintos → solo cambia lo suyo, y NFR-1 lo declara: mismas capas, mismo resultado.

## Architecture feedback

None

## Open questions

None
