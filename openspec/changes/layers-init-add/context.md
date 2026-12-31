# Context

## Request

- **Goal:** empezar un proyecto con dos comandos y dejar que cada persona ajuste lo suyo sin tocar lo del equipo.
- **Why now:** es lo último que separa el MVP de alguien que no ha leído la documentación.
- **Origin:** incremento `daily-use`, slice S11, de `docs/architecture/roadmap.md`.
- **Constraints:** las capas no pueden cambiar fuentes ni perfiles.

## Sources

- `docs/specs/manifest.md`: «Capas» y su precedencia.
- `docs/specs/cli.md`: `init` y `add`.
- `docs/adr/0004`.

## Stack

- Producto: Rust 1.100.1, edición 2024, Cargo. Skill `rust-developer`.

## Quality gates

Definidas por `workspace-foundation` en `.github/workflows/check.yml`:

- **Format, lint, types:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Tests:** `cargo test --workspace --all-features`
- **Build:** `cargo doc --workspace --no-deps`, con `RUSTDOCFLAGS="-D warnings"`
- **Dependency audit:** `cargo deny check`

## Sibling changes

- `profile-selection`: aporta `project.profile`.
- `git-sources-and-lock`: aporta la resolución que usa `add`.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

Ninguna.

**Read at:** f0ee574, con la arquitectura de `hydor-architecture` publicada y sin commitear. El código que cita lo crean los cambios anteriores: se relee antes de empezar.
