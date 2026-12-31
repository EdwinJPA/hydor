# Proposal

## Why

Un pack de equipo trae más de lo que necesita cada proyecto. Sin perfiles, usarlo obliga a instalarlo entero o a partirlo en varios.

## What Changes

- `[profiles.<nombre>]` con `include` y `exclude`, y `project.profile`.
- Opción global `--profile <nombre>`.
- Error por patrones que no coinciden y por referencias a recursos excluidos.
- `status` muestra también los recursos que el perfil no incluye.

**Out of scope:** elegir perfil en la capa local (`layers-init-add`).

## Context

- **Files:** `crates/hydor-core/src/manifest.rs`, `crates/hydor-core/src/{profile,select}.rs`, `crates/hydor-cli/src/args.rs`, `crates/hydor-cli/src/app/status.rs`
- **Stack skill:** `rust-developer`
- **Gates:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`. Definidas por `workspace-foundation` en `.github/workflows/check.yml`
- **Origin:** incremento `shareable-projects`, slice S8, de `docs/architecture/roadmap.md`

## Decisions

- Forma de los patrones, precedencia y errores: publicadas en `docs/specs/manifest.md`.
- Códigos nuevos: `manifest.invalid_pattern`, `manifest.unknown_profile`, `validate.excluded_ref`, `validate.unmatched_pattern`.
- Los patrones sin coincidencias solo se comprueban en el perfil activo; los mal escritos, en todos.
- Otro agente revisa el diff al terminar: sí (`hydor-architecture/grill-me.md`, Q4).

## Acceptance

- Un perfil con `include = ["harness:*"]` y `exclude = ["harness:hook/format-js"]` instala todo el pack menos ese hook.
- Sin perfil, o con `include` vacío, se incluye todo.
- Un patrón que no coincide con nada termina con código 1 y señala su posición.

## Capabilities

- `profile-selection`: new
- `resource-validation`: modified
