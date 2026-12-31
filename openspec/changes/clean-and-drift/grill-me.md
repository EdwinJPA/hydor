# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Qué hace `clean` con lo adoptado y lo editado | Lo conserva y lo nombra; `--force` lo borra | `hydor-architecture/grill-me.md`, Q9 |
| Cómo se sale de un bloqueo | Perfil, `--force` o `--force=<destino>` | Q15 |
| Qué pasa con `hydor.lock` al limpiar | Se conserva | `docs/specs/lock-and-state.md` |
| State si queda algo conservado | Se guarda solo con esos registros | `docs/specs/lock-and-state.md` |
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
