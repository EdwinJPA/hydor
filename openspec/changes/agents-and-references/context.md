# Context

## Request

- **Goal:** distribuir agents que usan skills de cualquier pack, con referencias comprobadas.
- **Why now:** completa los recursos de texto e introduce las referencias entre recursos.
- **Origin:** incremento `text-resources`, slice S5, de `docs/architecture/roadmap.md`.
- **Constraints:** la referencia de un agent a un servidor MCP llega con `mcp-servers`; hasta entonces `mcp_servers` es un campo desconocido.

## Sources

- `docs/specs/pack.md`: `agents/<name>.md` y «Referencias entre recursos».
- `docs/architecture/ir.md`: `Agent` y «Validación».
- `docs/architecture/target-claude.md`: frontmatter de un agent y campos inofensivos.
- [Sub-agents](https://code.claude.com/docs/en/sub-agents): `skills` es una lista de nombres.

## Stack

- Producto: Rust 1.100.1, edición 2024, Cargo. Skill `rust-developer`.

## Quality gates

Definidas por `workspace-foundation` en `.github/workflows/check.yml`:

- **Format, lint, types:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Tests:** `cargo test --workspace --all-features`
- **Build:** `cargo doc --workspace --no-deps`, con `RUSTDOCFLAGS="-D warnings"`
- **Dependency audit:** `cargo deny check`

## Sibling changes

- `profile-selection`: añade el error por referencia a un recurso excluido.
- `mcp-servers`: añade `mcp_servers`.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

Ninguna.

**Read at:** f0ee574, con la arquitectura de `hydor-architecture` publicada y sin commitear. El código que cita lo crean los cambios anteriores: se relee antes de empezar.
