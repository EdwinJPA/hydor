# Context

## Request

- **Goal:** usar packs publicados en git, fijados para todo el equipo, y que `plan` siga siendo rápido.
- **Why now:** hasta aquí solo hay packs locales; compartirlos es la razón de ser del producto.
- **Origin:** incremento `shareable-projects`, slice S9, de `docs/architecture/roadmap.md`.
- **Constraints:** ADR-0004 y ADR-0013; las pruebas no usan la red.

## Sources

- `docs/specs/manifest.md`: `[sources]`.
- `docs/specs/lock-and-state.md`: `hydor.lock` y su hash.
- `docs/specs/cli.md`: `update` y `status --check-updates`.
- `docs/architecture/data.md`: caché.
- `docs/adr/0013`.

## Stack

- Producto: Rust 1.100.1, edición 2024, Cargo. Skill `rust-developer`.

## Quality gates

Definidas por `workspace-foundation` en `.github/workflows/check.yml`:

- **Format, lint, types:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Tests:** `cargo test --workspace --all-features`
- **Build:** `cargo doc --workspace --no-deps`, con `RUSTDOCFLAGS="-D warnings"`
- **Dependency audit:** `cargo deny check`

## Sibling changes

- `sync-and-state`: aporta `Lock` con fuentes `path`.
- `layers-init-add`: usa esta resolución en `hydor add`.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

- ASM-1 y ASM-3 se validan aquí: versión mínima de git y petición de un commit por SHA. Non-blocking: las dos tienen alternativa en el diseño.

**Read at:** f0ee574, con la arquitectura de `hydor-architecture` publicada y sin commitear. El código que cita lo crean los cambios anteriores: se relee antes de empezar.
