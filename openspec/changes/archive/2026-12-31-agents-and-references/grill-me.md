# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Cómo se resuelve un nombre corto | Mismo pack; si no, coincidencia única en los demás; si hay varias, error | `docs/specs/pack.md` |
| Cuándo se resuelve | Antes del perfil, sobre todos los recursos | `docs/architecture/ir.md` |
| Forma de `skills` en Claude Code | Lista de nombres | `docs/architecture/target-claude.md` |
| Skill que no se puede precargar | Aviso `target.claude.skill_not_preloadable` | `docs/architecture/target-claude.md` |
| Dos recursos del mismo tipo y nombre | Error `validate.duplicate_name` | `docs/architecture/ir.md` |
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
