# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Qué pide aprobación | Todo lo que no está en la lista cerrada de inofensivos | ADR-0012 |
| Herramientas exentas | `Read`, `Grep` y `Glob` | `hydor-architecture/grill-me.md`, Q8 |
| Dónde se guarda | Carpeta de datos del usuario, por ruta del proyecto | Q12 |
| Qué invalida una aprobación | Cualquier cambio en los artefactos del recurso o en su destino | `docs/specs/lock-and-state.md` |
| Sin terminal o con `--json` | Código 3 si falta alguna | `docs/specs/cli.md` |
| Si el `sync` falla | No se guarda ninguna aprobación nueva | `docs/specs/lock-and-state.md` |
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
