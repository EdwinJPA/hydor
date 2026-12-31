# Design

## Context

**Goals:** reutilizar `reconcile` y `apply` sin un segundo camino para borrar.

**Non-goals:** limpiar JSON compartido y bloques: llegan con sus cambios.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::reconcile` | `Mode` y `Force` | `state` |
| `hydor-cli::app::clean` | Reconciliar con el estado deseado vacío | `reconcile`, `apply` |
| `hydor-cli::ui::diff` | Diferencias en texto | `similar` |

## Interfaces

```rust
pub enum Mode { Sync, Clean }
pub struct Force { pub managed: bool, pub destinations: BTreeSet<RelPath> }
pub struct Current<'a> { /* lo anterior */ pub mode: Mode, pub force: &'a Force }
pub struct Kept { pub path: RelPath, pub resource: ResourceId, pub reason: KeptReason }
pub enum KeptReason { Adopted, Edited, Blocked }
```

- En `clap`, `--force` acepta un valor opcional solo con `=` (`require_equals`), repetible. `--force` y `--force=<destino>` juntos fuerzan lo gestionado y además esos destinos.
- `Mode::Clean` cambia tres filas: 10, 11 y 14 conservan el registro en vez de olvidarlo.
- Un destino acepta `/` y `\` en Windows y se normaliza a `RelPath`.
- `--diff` lee el contenido actual al presentar el plan; `Observed` solo guarda hashes.

## Errors

- Código nuevo: `cli.unknown_destination`.
- La ayuda de `fs.conflict` y `fs.drift` incluye el comando exacto con `--force=<destino>`.

## Data

Al terminar `clean` sin nada conservado se borra `.hydor/` entera. En Unix, `sync.lock` se borra con el bloqueo tomado, y quien ya lo tenía abierto ve que no tiene enlaces y vuelve a empezar. En Windows se abre sin permitir que otro lo borre: si alguien lo toma entre medias, el borrado falla y la carpeta se queda.

## Concurrency

Igual que `sync`.

## Dependencies

| Package and version | License | Purpose | Why not existing |
| --- | --- | --- | --- |
| `similar` 3.3.0 | Apache-2.0 | Diferencias por líneas | Un algoritmo de diferencias propio no aporta nada |

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Usuario → proyecto | `--force` con una ruta de fuera | Solo se aceptan destinos del plan |

## Observability

N/A: la de `sync-and-state`.

## Performance

N/A.

## Decisions

- `clean` no lee el manifiesto ni los packs: funciona aunque ya no estén.
- Un state sin nada registrado se borra, en vez de quedar vacío.
- Fila 5: si el disco tiene lo deseado pero no lo registrado, no lo escribió Hydor y pasa a `adopted`. Lo encontró la prueba de propiedades: una edición del usuario que después coincide con el pack se podía borrar.
- `clean` es `reconcile` con el estado deseado vacío, no un borrado aparte: comparte tabla, diario y pruebas.
- Un destino forzado que no está en el plan es un error y no se ignora: casi siempre es una errata.

## Risks

- El usuario usa `--force` sin leer → no afecta a lo ajeno, y la salida nombra lo que se sobrescribió.

## Architecture feedback

None

## Open questions

None
