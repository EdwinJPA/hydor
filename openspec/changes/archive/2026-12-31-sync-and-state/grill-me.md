# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Qué hacer en cada caso | Filas 1 a 12 y 14 | `docs/specs/lock-and-state.md` |
| Archivo gestionado que falta | Se vuelve a crear | `hydor-architecture/grill-me.md`, Q10 |
| Adoptado que deja de desearse | Se conserva y se avisa | Q13 |
| Dos `sync` a la vez | El segundo termina con `fs.locked` y código 1 | Q8, `docs/architecture/c4.md` |
| Destino que cambia tras el plan | `plan.changed`, código 3 | `docs/specs/lock-and-state.md` |
| Cuándo se escribe el lock | Al final, solo si todo salió bien | `docs/specs/lock-and-state.md` |
| Revisión final | Con otros agentes | Q4 |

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
