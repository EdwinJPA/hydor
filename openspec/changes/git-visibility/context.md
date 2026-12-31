# Context

## Request

- **Goal:** que lo generado no aparezca en `git status` y sí en los worktrees que crea Claude Code.
- **Why now:** con `sync` en uso diario, los archivos generados ensucian cada commit y faltan en los worktrees de los subagents.
- **Origin:** incremento `daily-use`, slice S10, de `docs/architecture/roadmap.md`.
- **Constraints:** no modificar archivos del equipo salvo el bloque de `.worktreeinclude`; NFR-7.

## Sources

- `docs/specs/lock-and-state.md`: filas B1 a B6 e identificador de los bloques.
- `docs/architecture/target-claude.md`: qué se oculta y cómo se localiza el repositorio.
- `docs/architecture/risks.md`: EXP-1.
- [Worktrees](https://code.claude.com/docs/en/worktrees).

## Stack

- Producto: Rust 1.100.1, edición 2024, Cargo. Skill `rust-developer`.

## Quality gates

Definidas por `workspace-foundation` en `.github/workflows/check.yml`:

- **Format, lint, types:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Tests:** `cargo test --workspace --all-features`
- **Build:** `cargo doc --workspace --no-deps`, con `RUSTDOCFLAGS="-D warnings"`
- **Dependency audit:** `cargo deny check`

## Sibling changes

- `worktree-include-spike`: responde EXP-1; tiene que terminar antes.
- `clean-and-drift`: su prueba de reversibilidad se amplía aquí.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

- EXP-1 sin respuesta: blocking. Si no confirma el diseño, `design.md` se revisa antes de la primera tarea.

**Read at:** f0ee574, con la arquitectura de `hydor-architecture` publicada y sin commitear. El código que cita lo crean los cambios anteriores: se relee antes de empezar.
