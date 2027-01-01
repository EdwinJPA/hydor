# Tasks

## 1. Workspace

- [x] 1.1 Crear `Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml` y los cinco crates con `[lints] workspace = true`; `cargo check --workspace` termina sin avisos
- [x] 1.2 Añadir `/target/` si falta en `.gitignore` y versionar `Cargo.lock`; `git status` muestra `Cargo.lock` y no `target/`

## 2. Binario

- [x] 2.1 Escribir `prints_version` y `unknown_argument_exits_with_one` en `crates/hydor-cli/tests/version.rs`; fallan
- [x] 2.2 Implementar `run` y `main`; pasan y `cargo run -p hydor-cli -- --version` escribe `hydor 0.1.0`

## 3. Reglas de arquitectura

- [x] 3.1 Escribir `detects_target_depending_on_fs`, `detects_std_fs_in_core` y `detects_hash_map_in_target`; fallan
- [x] 3.2 Implementar `forbidden_edges` e `impure_uses`; pasan
- [x] 3.3 Añadir `workspace_respects_dependency_rules` y `pure_crates_have_no_io` sobre el workspace real; pasan, y fallan al añadir a mano `use std::fs;` en `hydor-core`

## 4. Integración continua

- [x] 4.1 Escribir `deny.toml`; `cargo deny check` pasa (instalar `cargo-deny` 0.22.3 con permiso)
- [x] 4.2 Escribir `.github/workflows/check.yml` con la matriz `ubuntu-24.04`, `windows-2025` y `macos-26`, las cuatro compuertas de Cargo, y `cargo deny check` solo en Linux; el YAML se valida al subirlo
- [x] 4.3 Con el repositorio creado y el permiso del usuario para subir, comprobar que `check.yml` termina en verde en los tres sistemas
- [x] 4.4 Actualizar «Desarrollo» de `README.md` y «Comandos» de `CLAUDE.md` con las compuertas reales; los comandos escritos funcionan

## 5. Validation loop

- [x] 5.1 Every final gate passes
- [x] 5.2 Evaluate every scenario, with another agent if the user approved it
- [x] 5.3 Review the diff, and its security if needed, with another agent if the user approved it
- [x] 5.4 Fix serious findings and repeat, three rounds at most
- [x] 5.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate workspace-foundation --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
