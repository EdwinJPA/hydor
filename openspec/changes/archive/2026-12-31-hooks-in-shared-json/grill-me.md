# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Archivo de destino | `settings.local.json`; con `hooks_file = "project"`, `settings.json` | `docs/specs/manifest.md` |
| Cómo se edita | Árbol concreto con `jsonc-parser` | ADR-0011 |
| Entrada editada o borrada | Filas A4 y A8 | `docs/specs/lock-and-state.md` |
| Variables de entorno | Obligan a declarar `shell`; en forma exec son un error | `docs/architecture/target-claude.md` |
| Eventos que no son neutrales | `extensions.claude.event` | `docs/specs/pack.md` |
| Assets | Ejecutables, en `.claude/hydor/<pack>/<hook>/` | `docs/architecture/target-claude.md` |
| Revisión final | Con otros agentes, también de seguridad | `hydor-architecture/grill-me.md`, Q4 |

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
