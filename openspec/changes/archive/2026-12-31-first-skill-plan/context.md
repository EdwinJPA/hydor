# Context

## Request

- **Goal:** `hydor plan` lee un pack local con una skill y muestra qué escribiría, en texto y en JSON.
- **Why now:** es el camino más corto de punta a punta y fija los tipos que usan todos los demás cambios.
- **Origin:** incremento `walking-skeleton`, slices S0.4 y S1, de `docs/architecture/roadmap.md`.
- **Constraints:** CON-3, CON-7; hasta `execution-trust`, un recurso con concesiones es un error.

## Sources

- `docs/specs/manifest.md`, `docs/specs/pack.md`, `docs/specs/cli.md`: formatos.
- `docs/architecture/ir.md`: IR, `Name`, `RelPath` y validación.
- `docs/architecture/target-claude.md`: destino, frontmatter y campos inofensivos.
- `docs/adr/0008`, `docs/adr/0009`, `docs/adr/0015`.

## Stack

- Producto: Rust 1.100.1, edición 2024, Cargo. Skill `rust-developer`.

## Quality gates

Definidas por `workspace-foundation` en `.github/workflows/check.yml`:

- **Format, lint, types:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Tests:** `cargo test --workspace --all-features`
- **Build:** `cargo doc --workspace --no-deps`, con `RUSTDOCFLAGS="-D warnings"`
- **Dependency audit:** `cargo deny check`

## Sibling changes

- `workspace-foundation`: tiene que estar terminado.
- `sync-and-state`: añade el state a `reconcile` y aplica el plan.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

Ninguna.

Desde el 2026-12-30, el usuario delega las decisiones que surjan al implementar. Se anotan en `design.md`.

**Read at:** f0ee574, con la arquitectura de `hydor-architecture` publicada y sin commitear. El código que cita lo crean los cambios anteriores: se relee antes de empezar.
