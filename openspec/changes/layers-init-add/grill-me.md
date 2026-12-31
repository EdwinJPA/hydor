# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Precedencia | Local, proyecto, usuario | `docs/specs/manifest.md` |
| Qué admite cada capa | Usuario y local: `project.profile` y `[targets.*]` | `docs/specs/manifest.md` |
| `init` con un manifiesto existente | No lo sobrescribe | `docs/specs/cli.md` |
| Fuente git sin referencia | Error: el manifiesto exige `tag`, `rev` o `branch` | `docs/specs/manifest.md` |
| Quién escribe el lock | Solo `sync` y `update`; `add` no | `docs/specs/lock-and-state.md` |
| Edición de `hydor.toml` | `toml_edit`, conserva comentarios | `docs/architecture/strategy.md` |
| Revisión final | Con otros agentes | `hydor-architecture/grill-me.md`, Q4 |

## Phases

- context: Repository
- proposal: Repository
- specs: Repository
- design: Repository
- test-plan: Repository
- tasks: Repository

## Questions

Ninguna: las decisiones de este cambio están publicadas y confirmadas en `openspec/changes/hydor-architecture/grill-me.md`.

## Accepted assumptions

Ninguna nueva.

## Later questions

Ninguna.

**Status:** Ready, 2026-12-30
