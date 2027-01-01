# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Cómo se lee un pack | `ls-tree` y `cat-file` sobre un repositorio bare | ADR-0013 |
| Protocolos | `https`, `ssh` y `file`; `usuario@host:ruta` es `ssh` | `docs/specs/manifest.md` |
| URL con credenciales | Error | `hydor-architecture/grill-me.md`, Q10 |
| Qué hace `update` | Cambia solo `hydor.lock` | Q10 |
| Tag que cambia en el remoto | Se usa el commit del lock | `docs/specs/lock-and-state.md` |
| `plan --check` sin state | Comprueba lock y lo que se commitea | Q14 |
| Rendimiento | Mediana menor de 500 ms con 200 recursos | NFR-8 |
| Revisión final | Con otros agentes, también de seguridad | Q4 |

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
