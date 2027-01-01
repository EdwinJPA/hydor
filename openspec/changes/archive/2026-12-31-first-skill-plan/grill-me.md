# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Quién calcula el plan | `reconcile`, en `hydor-core` | ADR-0009 |
| Forma de los errores | `Diagnostic` propio en el núcleo; `miette` solo en `hydor-cli` | `docs/architecture/strategy.md` |
| Lector de YAML | `serde-saphyr` | `docs/architecture/strategy.md` |
| Escritura del frontmatter | Un campo por línea, cadenas entre comillas dobles, valores anidados en JSON | `docs/architecture/target-claude.md` |
| Límites de un pack | 5.000 archivos, 10 MiB por archivo, 50 MiB en total | NFR-9 |
| Concesiones antes de `execution-trust` | Error | `docs/architecture/roadmap.md` |
| Revisión final | Con otros agentes | `openspec/changes/hydor-architecture/grill-me.md`, Q4 |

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
