# Context

## Request

- **Goal:** instalar servidores MCP de packs en `.mcp.json`, sin secretos y sin pisar los del equipo.
- **Why now:** `hooks-in-shared-json` ya edita JSON compartido; `.mcp.json` es el archivo que los equipos commitean.
- **Origin:** incremento `trusted-execution`, slice S7, de `docs/architecture/roadmap.md`.
- **Constraints:** sin servidores con assets propios en el MVP; NFR-14.

## Sources

- `docs/specs/pack.md`: `mcp/<name>.toml`.
- `docs/architecture/ir.md`: `McpServer`, `ValueRef` y heurística de secretos.
- `docs/architecture/target-claude.md`: `type`, expansión y placeholders.
- `docs/specs/lock-and-state.md`: filas 1 a 14 para claves.
- `docs/adr/0007`.
- [MCP](https://code.claude.com/docs/en/mcp).

## Stack

- Producto: Rust 1.100.1, edición 2024, Cargo. Skill `rust-developer`.

## Quality gates

Definidas por `workspace-foundation` en `.github/workflows/check.yml`:

- **Format, lint, types:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Tests:** `cargo test --workspace --all-features`
- **Build:** `cargo doc --workspace --no-deps`, con `RUSTDOCFLAGS="-D warnings"`
- **Dependency audit:** `cargo deny check`

## Sibling changes

- `hooks-in-shared-json`: aporta `json_edit` e `interpolate`.
- `agents-and-references`: aporta `link`, que aquí gana `mcp_servers`.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

Ninguna.

**Read at:** f0ee574, con la arquitectura de `hydor-architecture` publicada y sin commitear. El código que cita lo crean los cambios anteriores: se relee antes de empezar.
