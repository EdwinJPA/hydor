# Context

## Request

- **Goal:** que ningún pack instale algo que ejecuta o amplía permisos sin que el usuario lo apruebe para ese contenido exacto.
- **Why now:** tiene que existir antes que los hooks y MCP; hasta aquí, esos recursos son un error.
- **Origin:** incremento `trusted-execution`, cambio nuevo, de `docs/architecture/roadmap.md`.
- **Constraints:** ADR-0012; `--json` nunca pregunta.

## Sources

- `docs/adr/0012`: qué es una concesión y dónde se guarda la aprobación.
- `docs/architecture/target-claude.md`: campos inofensivos y conocidos.
- `docs/specs/lock-and-state.md`: archivo de aprobaciones y su hash.
- `docs/specs/cli.md`: `--yes`, `--approve`, `trust` en `--json` y código 3.
- `docs/adr/0008`.

## Stack

- Producto: Rust 1.100.1, edición 2024, Cargo. Skill `rust-developer`.

## Quality gates

Definidas por `workspace-foundation` en `.github/workflows/check.yml`:

- **Format, lint, types:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Tests:** `cargo test --workspace --all-features`
- **Build:** `cargo doc --workspace --no-deps`, con `RUSTDOCFLAGS="-D warnings"`
- **Dependency audit:** `cargo deny check`

## Sibling changes

- `hooks-in-shared-json` y `mcp-servers`: declaran sus propias concesiones.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

Ninguna.

**Read at:** f0ee574, con la arquitectura de `hydor-architecture` publicada y sin commitear. El código que cita lo crean los cambios anteriores: se relee antes de empezar.
