# Context

## Request

- **Goal:** distribuir rules y commands con el mismo camino que las skills.
- **Why now:** `safe-apply` ya aplica y limpia; añadir recursos de un solo archivo comprueba que la tubería no estaba hecha a medida de las skills.
- **Origin:** incremento `text-resources`, slices S4 y S5, de `docs/architecture/roadmap.md`.
- **Constraints:** los commands con concesiones siguen siendo un error hasta `execution-trust`.

## Sources

- `docs/specs/pack.md`: `rules/<name>.md` y `commands/<name>.md`.
- `docs/architecture/ir.md`: `Rule` y `Command`.
- `docs/architecture/target-claude.md`: destinos, frontmatter y colisiones.

## Stack

- Producto: Rust 1.100.1, edición 2024, Cargo. Skill `rust-developer`.

## Quality gates

Definidas por `workspace-foundation` en `.github/workflows/check.yml`:

- **Format, lint, types:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Tests:** `cargo test --workspace --all-features`
- **Build:** `cargo doc --workspace --no-deps`, con `RUSTDOCFLAGS="-D warnings"`
- **Dependency audit:** `cargo deny check`

## Sibling changes

- `agents-and-references`: completa los recursos de texto.
- `execution-trust`: permite commands con concesiones.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

Ninguna.

**Read at:** f0ee574, con la arquitectura de `hydor-architecture` publicada y sin commitear. El código que cita lo crean los cambios anteriores: se relee antes de empezar.
