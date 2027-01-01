# Context

## Request

- **Goal:** workspace de Rust con sus compuertas en marcha en Windows, macOS y Linux, para que cada cambio posterior nazca comprobado.
- **Why now:** es el primer cambio de la hoja de ruta; los demás dependen de él.
- **Origin:** incremento `walking-skeleton`, slice S0.3, de `docs/architecture/roadmap.md`.
- **Constraints:** CON-1, CON-2, CON-5, CON-7 de `docs/architecture/requirements.md`.

## Sources

- `docs/architecture/overview.md`: crates y reglas de dependencia.
- `docs/architecture/crosscutting.md`: compuertas, cadena de suministro y niveles de prueba.
- `docs/architecture/risks.md`: comprobaciones automáticas que crea este cambio.
- `docs/adr/0001-rust-workspace-multi-crate.md`.

## Stack

- Producto: Rust 1.100.1, edición 2024, Cargo. Skill `rust-developer`.
- Integración continua: GitHub Actions. Sin skill.

## Quality gates

No existen: los crea este cambio. Comandos de `docs/architecture/crosscutting.md`, probados con Cargo 1.100.1 en un workspace desechable, salvo `cargo deny`:

- **Format, lint, types:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Tests:** `cargo test --workspace --all-features`
- **Build:** `cargo doc --workspace --no-deps`, con `RUSTDOCFLAGS="-D warnings"`
- **Dependency audit:** `cargo deny check`; `cargo-deny` no está instalado en esta máquina

## Sibling changes

- `first-skill-plan`: construye sobre este workspace.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

- No hay remoto de git: blocking solo para la tarea 4.3, que necesita que el usuario cree el repositorio.
- Instalar `cargo-deny` 0.22.3 en local: non-blocking; la integración continua lo instala.

**Read at:** f0ee574
