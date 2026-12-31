# Design

## Context

**Goals:** la tubería completa con los tipos definitivos, aunque solo pase una skill.

**Non-goals:** state, escritura, perfiles, git, y los demás recursos. Un campo del manifiesto o del pack que todavía no se implementa no existe en los tipos, así que se reporta como clave desconocida.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::diagnostic` | `Diagnostic`, `Code`, `Diagnostics`, `Checked`, `Findings` | — |
| `hydor-core::document` | TOML y YAML como un mismo árbol con posiciones, y lectura estricta de tablas | `diagnostic` |
| `hydor-core::id` | `Name`, `RelPath`, `ResourceKind`, `ResourceId`, `TargetId`, `ContentHash` | `diagnostic` |
| `hydor-core::manifest` | Leer y validar `hydor.toml` | `id`, `diagnostic` |
| `hydor-core::pack` | `PackTree`, normalización, lectura de skills | `id`, `ir`, `diagnostic` |
| `hydor-core::ir` | `Ir`, `Skill`, `Asset`, `Meta` | `id` |
| `hydor-core::select` | Unir los packs en una `Ir` ordenada | `ir` |
| `hydor-core::target` | `Target`, `DesiredState`, `Artifact` | `ir` |
| `hydor-core::reconcile` | `Observed`, `Plan`; filas 1, 2, 3 y 12 | `target` |
| `hydor-source::path` | Leer del disco un `PackTree` con límites | `hydor-core` |
| `hydor-fs::observe` | Observar destinos | `hydor-core` |
| `hydor-target-claude` | `skill`, `frontmatter`, `extensions`, `embedded` | `hydor-core` |
| `hydor-cli::app` | `plan`, sin imprimir | Todos |
| `hydor-cli::ui` | `text`, `json`, `diagnostics`, `style` | `app` |

## Interfaces

```rust
pub struct Code(&'static str);
pub enum Severity { Error, Warning, Info }
pub struct Location { pub file: String, pub line: u32, pub column: u32 }
pub struct Diagnostic {
    pub severity: Severity, pub code: Code, pub message: String, pub help: Option<String>,
    pub resource: Option<ResourceId>, pub location: Option<Location>,
}
pub struct Diagnostics(Vec<Diagnostic>);
pub struct Checked<T> { pub value: T, pub notes: Vec<Diagnostic> }

impl Name { pub fn parse(text: &str) -> Result<Self, NameError>; }
impl RelPath { pub fn parse(text: &str) -> Result<Self, RelPathError>; pub fn join(&self, other: &RelPath) -> RelPath; pub fn case_key(&self) -> String; }

pub struct SourceText { pub file: String, pub text: String }
pub fn parse_manifest(source: &SourceText, known_targets: &BTreeSet<TargetId>) -> Result<Checked<Manifest>, Diagnostics>;
pub struct Manifest { pub project: Project, pub sources: BTreeMap<Name, Source>, pub targets: BTreeMap<TargetId, TargetOptions> }
pub enum Source { Path { path: String, location: Location } }
pub type TargetOptions = BTreeMap<String, LocatedValue>;
pub struct LocatedValue { pub value: serde_json::Value, pub key_location: Location, pub location: Location }

impl PackTree {
    pub fn new(label: impl Into<String>, files: impl IntoIterator<Item = (RelPath, Vec<u8>)>) -> Result<Self, Diagnostics>;
    pub fn hash(&self) -> ContentHash;
}
pub fn parse_pack(name: &Name, tree: &PackTree) -> Result<Checked<ParsedPack>, Diagnostics>;
pub fn assemble(packs: Vec<ParsedPack>) -> Ir;

pub enum Observation { Absent, Present(ContentHash), CaseAlias(RelPath), Blocked(BlockReason) }
pub struct Observed { pub files: BTreeMap<RelPath, Observation> }
pub fn reconcile(target: TargetId, desired: &DesiredState, observed: &Observed) -> TargetPlan;
pub struct Plan { pub targets: Vec<TargetPlan> }
impl Plan { pub fn hash(&self) -> ContentHash; }

pub fn read_path_pack(root: &std::path::Path, label: &str, limits: &Limits) -> Result<PackTree, Diagnostics>;
pub fn observe(root: &std::path::Path, destinations: &BTreeSet<RelPath>) -> Result<Observed, Diagnostics>;
```

El trait `Target`, `DesiredState`, `Artifact` y `Grant` son los de `docs/architecture/overview.md`, con lo que usa este cambio: `Artifact` solo es un archivo, y `may_own` llega con el state. `DesiredState` lleva además `mode`, que pide la salida `--json`, y `Grant`, la posición. `render` devuelve concesiones; `app::plan` las convierte en `target.claude.needs_trust` hasta `execution-trust`.

Frontmatter: `---\n`, una línea `<clave>: <valor en JSON>` por campo, `---\n` y el cuerpo. JSON escapa los caracteres que YAML trataría aparte, y `\u007f` y `\u0085` se escapan también.

Comando incrustado: `!` al principio de línea o tras un espacio, seguido de texto entre acentos graves, o un bloque delimitado que empieza por tres acentos graves y `!`.

`allowed-tools` admite texto o lista. El texto se separa por comas y espacios fuera de paréntesis; de cada elemento cuenta el nombre anterior al paréntesis.

## Errors

- `Diagnostics` tiene siempre al menos un error; se construye solo con `Diagnostics::from_errors`, que lo exige.
- Los lectores acumulan: un recurso inválido no impide leer los demás.
- `hydor-cli::ui::diagnostics` los presenta con el formato de `docs/specs/cli.md#mensajes-de-error`, y `ui::json`, en JSON.
- Códigos: `cli.usage`; `manifest.*` (`not_found`, `invalid_toml`, `unknown_key`, `unsupported_version`, `missing_field`, `invalid_value`, `invalid_targets`, `unknown_target`, `invalid_name`, `path_not_found`); `pack.*` (`missing_manifest`, `invalid_toml`, `invalid_frontmatter`, `unknown_field`, `missing_field`, `invalid_value`, `name_mismatch`, `missing_skill_file`, `unexpected_file`, `invalid_name`, `symlink`, `reserved_name`, `invalid_path`, `not_utf8`, `limit_exceeded`, `unsupported_version`); `source.io`; `target.destination_collision`; `target.claude.*` (`unknown_option`, `invalid_option`, `typed_field_in_extensions`, `unknown_extension_field`, `needs_trust`); `fs.*` (`conflict`, `blocked_path`, `io`).

## Data

Solo lectura. Hash del pack y normalización: `docs/specs/lock-and-state.md` y `docs/specs/pack.md`.

## Concurrency

N/A: un hilo y ninguna escritura.

## Dependencies

| Package and version | License | Purpose | Why not existing |
| --- | --- | --- | --- |
| `serde` 1.0.230, `serde_json` 1.0.158 | MIT OR Apache-2.0 | Modelos y salida JSON | No hay nada |
| `toml` 1.2.3 | MIT OR Apache-2.0 | Manifiestos, con posiciones | Pasa de desarrollo a producto |
| `serde-saphyr` 3.2.0 | MIT OR Apache-2.0 | Frontmatter YAML, con posiciones | `serde_yaml` no tiene mantenimiento |
| `sha2` 0.11.3 | MIT OR Apache-2.0 | Hashes | La biblioteca estándar no tiene SHA-256 |
| `clap` 4.6.10, `derive` | MIT OR Apache-2.0 | Argumentos y ayuda | Reemplaza el análisis a mano de `workspace-foundation` |
| Desarrollo: `insta` 1.49.0, `proptest` 1.12.0, `tempfile` 3.27.0 | MIT o Apache-2.0 | Pruebas | — |

`serde_json` va sin `preserve_order`: con él, el orden de las claves dejaría de ser estable.

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Pack → lector | Symlink o ruta que sale del pack | `symlink_metadata` en cada entrada y `RelPath` |
| Pack → memoria | Pack enorme o YAML con alias expansivos | Límites antes de leer; el presupuesto de `serde-saphyr` se deja activo |
| Pack → terminal | Secuencias de control | Se escapan en `ui::text` |
| Pack → agente | Concesiones | Error hasta `execution-trust` |

## Observability

N/A: `tracing` llega con `sync-and-state`.

## Performance

| NFR | Budget | Measurement |
| --- | --- | --- |
| NFR-9 | Límites sin cargar el archivo que los supera | Se compara `metadata().len()` antes de leer |

## Decisions

- `ParsedPack` separado de `Ir`: las referencias se resuelven al unir los packs, y así una `Ir` con referencias rotas no se puede construir.
- Sin `miette`, aunque estaba aprobada: escribe «help:» en inglés de forma fija y no sigue el formato publicado. El presentador propio son unas 40 líneas.
- Sin `assert_cmd`: `std::process::Command` y `CARGO_BIN_EXE_hydor` bastan.
- Un árbol común para TOML y YAML en vez de `derive(Deserialize)`: los errores salen en español, con posición y todos de una vez.
- YAML 1.2 estricto en booleanos: `yes` es texto, como en Claude Code.
- El catálogo de códigos se reúne en una prueba de `hydor-cli` a partir de una constante `CODES` por crate, no de un registro global.
- `CaseAlias` nace en la observación porque solo el disco sabe si dos nombres son el mismo archivo.

## Risks

- Las posiciones de `serde-saphyr` son relativas al frontmatter → se suma la línea del delimitador, con una prueba.
- Los finales de línea de los snapshots en Windows → `.gitattributes` ya fija `LF`.

## Architecture feedback

- Ningún cambio cubre la regla 7 de `docs/architecture/ir.md` (`capabilities`). Anotado en `docs/architecture/feedback.md`.

## Open questions

None
