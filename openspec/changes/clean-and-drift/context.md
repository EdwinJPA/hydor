# Context

## Request

- **Goal:** deshacer lo que hizo Hydor con un comando y resolver conflictos y ediciones manuales sin perder nada por accidente.
- **Why now:** cierra el incremento `safe-apply`: sin `clean` ni salida ante un bloqueo, probar Hydor da miedo.
- **Origin:** incremento `safe-apply`, slices S3 y S12, de `docs/architecture/roadmap.md`.
- **Constraints:** ADR-0010; sin `forget`.

## Sources

- `docs/specs/lock-and-state.md`: `clean` y filas forzadas.
- `docs/specs/cli.md`: `clean`, `sync --force`, `plan --diff`.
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

- `sync-and-state`: aporta `reconcile`, `apply` y el state.
- `hooks-in-shared-json` y `git-visibility`: repiten las pruebas de reversibilidad sobre JSON y bloques.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

Ninguna.

**Read at:** f0ee574, con la arquitectura de `hydor-architecture` publicada y sin commitear. El código que cita lo crean los cambios anteriores: se relee antes de empezar.
