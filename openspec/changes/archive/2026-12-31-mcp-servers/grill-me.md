# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Destino | `/mcpServers/<name>` de `.mcp.json` | `docs/architecture/target-claude.md` |
| `type` | Siempre se escribe, `stdio` o `http` | `docs/architecture/target-claude.md` |
| Texto con variables | `ValueRef` por partes | ADR-0007 |
| Qué es un secreto literal | Nombre sensible sin ninguna variable | `docs/architecture/ir.md` |
| Servidor ya commiteado por otro | Se adopta y pide aprobación igual | `hydor-architecture/grill-me.md`, Q1 y Q12 |
| `${pack_root}` en un servidor | No existe en el MVP | `docs/architecture/target-claude.md` |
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
