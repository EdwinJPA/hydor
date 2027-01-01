# Design

## Context

**Goals:** compuertas reales desde el primer día, con lo mínimo dentro de cada crate.

**Non-goals:** tipos del modelo, `clap` y comandos: llegan con `first-skill-plan`.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `crates/hydor-core/src/lib.rs` | Núcleo puro, vacío | Nada del workspace |
| `crates/hydor-source/src/lib.rs` | Fuentes, vacío | `hydor-core` |
| `crates/hydor-fs/src/lib.rs` | Disco del proyecto, vacío | `hydor-core` |
| `crates/hydor-target-claude/src/lib.rs` | Traducción, vacío | `hydor-core` |
| `crates/hydor-cli/src/lib.rs` | `run`, punto de entrada comprobable | Todos |
| `crates/hydor-cli/src/main.rs` | Llama a `run` | `hydor-cli` |
| `crates/hydor-cli/tests/architecture.rs` | Reglas entre crates y pureza | `toml` |
| `crates/hydor-cli/tests/version.rs` | El binario responde | Nada |

La última columna es lo permitido, no lo declarado: un crate declara cada dependencia cuando la usa, porque Cargo avisa de las que sobran.

Archivos de la raíz:

- `Cargo.toml`: `resolver = "3"`; `members = ["crates/*"]`; `[workspace.package]` con `version = "0.1.0"`, `edition = "2024"`, `rust-version = "1.100"` y `publish = false`; `[workspace.dependencies]`; perfil `release` con `lto = "thin"`, `codegen-units = 1` y `strip = true`.
- `[workspace.lints]`: `unsafe_code = "forbid"` y `missing_docs = "warn"` en `rust`; `unwrap_used`, `expect_used`, `panic` y `print_stdout` en `deny` en `clippy`; `unused_dependencies = "deny"` en `cargo`. Cada crate lleva `[lints] workspace = true`; `hydor-cli` permite `print_stdout` solo en su módulo de salida, con `reason`.
- `clippy.toml`: `allow-unwrap-in-tests`, `allow-expect-in-tests` y `allow-panic-in-tests` en `true`. No cubren las funciones auxiliares de `tests/`: cada archivo de integración que las tenga lleva `#![allow(clippy::unwrap_used, reason = "test helpers may panic")]`.
- `rust-toolchain.toml`: canal `1.100.1`, perfil `minimal`, componentes `rustfmt` y `clippy`.
- `rustfmt.toml`: `newline_style = "Unix"`.
- `.cargo/config.toml`: `rustdocflags` con `-D warnings`, para que `cargo doc` falle igual en local y en la integración continua.
- `deny.toml`: licencias de `docs/architecture/crosscutting.md`, `[licenses.private] ignore = true` e `include-dev = true`, avisos de seguridad como error también en dependencias transitivas, `[bans] multiple-versions = "warn"` y `wildcards = "deny"`, y `[sources]` solo con crates.io.

## Interfaces

```rust
pub fn run(args: impl IntoIterator<Item = std::ffi::OsString>) -> std::process::ExitCode;
```

Con `--version` escribe `hydor 0.1.0` y sale con 0. Con cualquier otra cosa escribe el uso en `stderr` y sale con 1.

Prueba de arquitectura, con funciones puras que se prueban con ejemplos que incumplen:

```rust
fn forbidden_edges(manifests: &BTreeMap<String, toml::Table>, shared: &toml::Table) -> Vec<String>;
fn impure_uses(crate_name: &str, sources: &BTreeMap<String, String>) -> Vec<String>;
```

- Aristas permitidas: las de `overview.md`. Mira `dependencies`, `build-dependencies` y `target.*.dependencies`, no `dev-dependencies`. Una dependencia renombrada cuenta con su nombre real.
- Usos prohibidos en `hydor-core` y `hydor-target-*`: `std::fs`, `std::process`, `std::net`, `std::env`, `std::io`, `std::os`, `std::path`, `std::*`, `SystemTime`, `Instant`, `HashMap`, `HashSet` y `RandomState`.

## Errors

N/A: sin errores de usuario todavía.

## Data

N/A: no lee ni escribe datos.

## Concurrency

N/A: un hilo.

## Dependencies

| Package and version | License | Purpose | Why not existing |
| --- | --- | --- | --- |
| `toml` 1.2.3, desarrollo | MIT OR Apache-2.0 | Leer los `Cargo.toml` en la prueba | La biblioteca estándar no lee TOML; el producto la usará en el cambio siguiente |
| `cargo-deny` 0.22.3, herramienta | MIT OR Apache-2.0 | Licencias y avisos | Cargo no lo comprueba |

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Acciones de terceros en la integración continua | Código alterado en un tag | Solo `actions/checkout`, fijada por SHA; `persist-credentials: false`; `contents: read` |
| Dependencias | Licencia o vulnerabilidad | `cargo deny check` en cada cambio |

## Observability

N/A: llega con `first-skill-plan`.

## Performance

N/A: NFR-8 se mide en `git-sources-and-lock`.

## Decisions

- Comprobar la pureza leyendo el código en una prueba, en vez de `disallowed-methods` de Clippy: Clippy obliga a enumerar cada función y la prueba prohíbe el módulo entero.
- Sin pruebas triviales por crate: no detectan nada. Las dos que hay comprueban algo real.
- `check.yml` instala Rust con el `rustup` del runner y `rust-toolchain.toml`, sin una acción más.

## Risks

- La prueba de pureza mira texto y un alias podría escaparse → la revisión de código y el agente `revisor-arquitectura` lo cubren.

## Architecture feedback

None

## Open questions

None
