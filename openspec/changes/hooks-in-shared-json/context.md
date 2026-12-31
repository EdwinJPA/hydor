# Context

## Request

- **Goal:** instalar hooks de packs en los settings de Claude Code sin tocar los del usuario.
- **Why now:** los hooks son el recurso más útil y el más delicado: conviven con los del usuario en un archivo compartido.
- **Origin:** incremento `trusted-execution`, slice S6, de `docs/architecture/roadmap.md`.
- **Constraints:** ADR-0011; el resto del archivo no cambia ni un byte.

## Sources

- `docs/specs/pack.md`: `hooks/<name>.toml` y `hooks/<name>/hook.toml`.
- `docs/architecture/ir.md`: `Hook`, placeholders y escape.
- `docs/architecture/target-claude.md`: eventos, shells, portabilidad y placeholders.
- `docs/specs/lock-and-state.md`: filas 13 y A1 a A11.
- `docs/adr/0011`, `docs/adr/0012`.
- [Hooks](https://code.claude.com/docs/en/hooks).

## Stack

- Producto: Rust 1.100.1, edición 2024, Cargo. Skill `rust-developer`.

## Quality gates

Definidas por `workspace-foundation` en `.github/workflows/check.yml`:

- **Format, lint, types:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Tests:** `cargo test --workspace --all-features`
- **Build:** `cargo doc --workspace --no-deps`, con `RUSTDOCFLAGS="-D warnings"`
- **Dependency audit:** `cargo deny check`

## Sibling changes

- `mcp-servers`: reutiliza `json_edit` y los placeholders para claves de objeto.
- `execution-trust`: exige la aprobación.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

Ninguna.

**Read at:** f0ee574, con la arquitectura de `hydor-architecture` publicada y sin commitear. El código que cita lo crean los cambios anteriores: se relee antes de empezar.
