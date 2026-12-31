# Context

## Request

- **Goal:** `hydor sync` aplica el plan, registra lo que generó y se recupera si el proceso muere; `hydor status` lo muestra.
- **Why now:** es el mayor riesgo del producto (RSK-1): decidir qué se escribe y qué se borra.
- **Origin:** incremento `safe-apply`, slices S2, S3 y S12, de `docs/architecture/roadmap.md`.
- **Constraints:** CON-3; ADR-0010.

## Sources

- `docs/specs/lock-and-state.md`: formatos, tabla de reconciliación, orden de aplicación y recuperación.
- `docs/specs/cli.md`: `sync`, `status` y códigos de salida.
- `docs/architecture/crosscutting.md`: resiliencia, concurrencia y observabilidad.
- `docs/adr/0010`.

## Stack

- Producto: Rust 1.100.1, edición 2024, Cargo. Skill `rust-developer`.

## Quality gates

Definidas por `workspace-foundation` en `.github/workflows/check.yml`:

- **Format, lint, types:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Tests:** `cargo test --workspace --all-features`
- **Build:** `cargo doc --workspace --no-deps`, con `RUSTDOCFLAGS="-D warnings"`
- **Dependency audit:** `cargo deny check`

## Sibling changes

- `first-skill-plan`: aporta `Plan`, `observe` y la salida.
- `clean-and-drift`: añade `clean`, `--force` y `--diff`.
- `execution-trust`: añade las aprobaciones entre el plan y la aplicación.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

Ninguna.

**Read at:** f0ee574, con la arquitectura de `hydor-architecture` publicada y sin commitear. El código que cita lo crean los cambios anteriores: se relee antes de empezar.
