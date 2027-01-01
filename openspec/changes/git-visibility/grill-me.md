# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Qué se oculta | Los artefactos `Private`, `.hydor/` y `settings.local.json` si Hydor escribe en él | `docs/architecture/target-claude.md` |
| Cómo se localiza el archivo de exclusión | Leyendo `.git`, `gitdir` y `commondir`, sin ejecutar git | `docs/architecture/target-claude.md` |
| Bloque editado | Se restaura y las líneas ajenas se conservan fuera | `docs/specs/lock-and-state.md`, B4 |
| Sin git | No hay bloques; se informa | `docs/architecture/target-claude.md` |
| Proyecto en una subcarpeta | Se oculta, sin `.worktreeinclude` | `docs/architecture/target-claude.md` |
| Revisión final | Con otros agentes | `hydor-architecture/grill-me.md`, Q4 |

## Phases

- context: Repository
- proposal: Repository
- specs: Repository
- design: Repository
- test-plan: Repository
- tasks: Repository

## Questions

Ninguna: las decisiones de este cambio están publicadas y confirmadas en `openspec/changes/archive/2026-12-31-hydor-architecture/grill-me.md`.

## Accepted assumptions

Ninguna nueva.

## Later questions

Ninguna.

**Status:** Ready, 2026-12-30
