# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Destinos y frontmatter | `.claude/rules/<name>.md` y `.claude/commands/<name>.md` | `docs/architecture/target-claude.md` |
| Skill y command con el mismo nombre | Error `target.claude.name_collision` | `docs/architecture/target-claude.md` |
| `description` de una rule | Se guarda en la IR y no se escribe: Claude Code solo lee `paths` | `docs/architecture/target-claude.md` |
| Campos que un command no admite | `name` y `paths` | `docs/architecture/target-claude.md` |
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
