# Architecture review

**Reviewer:** agente independiente `software-architect`, sin el historial. Tres vueltas, el 2026-12-30.

## Traceability

| Requirement | ADRs | Components | Data and contracts | Increment |
| --- | --- | --- | --- | --- |
| FR-1 | 0004, 0009 | `manifest`, `store` | `manifest.md` | 0, 5 |
| FR-2 | 0007, 0009 | `pack`, `ir` | `pack.md`, normalización | 0, 2, 3 |
| FR-3 | 0007, 0009 | `select`, `diagnostic` | `ir.md`, «Validación» | 2, 3, 4 |
| FR-4 | 0008, 0009 | `reconcile`, `app`, `ui` | `schemas/plan.example.json` | 0, 1 |
| FR-5 | 0010 | `apply`, `store` | Diario, lock de fuentes `path` | 1 |
| FR-6 | 0010 | `reconcile`, `observe`, `apply` | Filas 1 a 14 y A1 a A11 | 1, 3 |
| FR-7 | 0012 | `target`, `trust`, `store`, `ui` | `schemas/approvals.example.json` | 3 |
| FR-8 | 0009, 0012 | `hydor-target-claude` | `target-claude.md` | 0, 2, 3, 7 |
| FR-9 | 0011 | `json_edit` | `created.json_containers` | 3 |
| FR-10 | Ninguno; basta la spec | `select` | `manifest.md` | 4 |
| FR-11 | 0004, 0013 | `hydor-source`, `lock` | Lock, caché | 1, 4 |
| FR-12 | 0010 | `managed_block` | B1 a B6, «Git» | 5 |
| FR-13 | 0004 | `app`, `store` | `cli.md` | 5 |
| FR-14 | 0008 | `ui`, `diagnostic` | Sobre `--json` | 0 a 7 |
| FR-15 | 0014 | Actions, Releases | `infrastructure.md` | 6 |
| NFR-1 | 0009, 0011, 0013 | `hydor-core`, `hydor-source`, target | Hash del lock | 1, 4 |
| NFR-2 | 0009, 0010 | `reconcile`, `store` | Filas 5 y A3 | 1 |
| NFR-3 | 0010, 0011 | `apply`, `json_edit`, `managed_block` | `created`, `blocks` | 1, 3, 5 |
| NFR-4 | 0009, 0010, 0011 | `reconcile`, `apply` | Tablas de `data.md` | 1, 3 |
| NFR-5 | 0010 | `apply`, `store` | `pending` | 1, 3 |
| NFR-6 | 0012 | `target`, `trust`, `store` | Aprobaciones | 3 |
| NFR-7 | 0010, 0013 | `id`, `observe`, `apply` | `RelPath`, «Git» | 1 |
| NFR-8 | 0013 | `hydor-source`, `app` | Caché | 4 |
| NFR-9 | Ninguno; Q8 | `pack`, `hydor-source` | `pack.limit_exceeded` | 0 |
| NFR-10 | 0001 | Todos | `check.yml` | 0 |
| NFR-11 | 0009 | `target` | Trait `Target` | 0, 9 |
| NFR-12 | 0008, 0009 | `diagnostic` | Catálogo de códigos | 0, 2 |
| NFR-13 | Ninguno; CON-2 y CON-7 | `cargo deny` | N/A | 0 |
| NFR-14 | 0007 | `ir`, `ui` | «Sensitive data» | 3, 4 |

## Priority scenarios

### NFR-1

- **Satisfied by:** lectura por objetos, normalización única y escritura determinista.
- **Depends on decision:** ADR-0013, ADR-0009.
- **Harms:** cambiar la forma de leer cambia todos los locks.
- **Threatened by:** el perfil personal aplicado a archivos commiteados.
- **Checked by:** hash esperado del árbol en tres sistemas.

### NFR-2

- **Satisfied by:** filas 5 y A3.
- **Depends on decision:** ADR-0010.
- **Harms:** nada relevante.
- **Threatened by:** cambios de mayúsculas en Windows y macOS.
- **Checked by:** segundo `sync` sin fechas nuevas.

### NFR-3

- **Satisfied by:** `created`, `blocks` y árbol concreto.
- **Depends on decision:** ADR-0010, ADR-0011.
- **Harms:** complica el state.
- **Threatened by:** JSON en una sola línea, excepción declarada.
- **Checked by:** árbol idéntico tras `sync` y `clean`.

### NFR-4

- **Satisfied by:** tabla única, comprobación previa a cada escritura y validación del state.
- **Depends on decision:** ADR-0010.
- **Harms:** más paradas con código 3.
- **Threatened by:** la ventana de milisegundos antes de escribir, deuda aceptada.
- **Checked by:** prueba de propiedades con 1.000 casos.

### NFR-5

- **Satisfied by:** diario con hash anterior y posterior.
- **Depends on decision:** ADR-0010.
- **Harms:** dos escrituras del state por `sync`.
- **Threatened by:** ediciones entre la muerte y la repetición.
- **Checked by:** corte en cada punto.

### NFR-6

- **Satisfied by:** lista cerrada de inofensivos y aprobaciones fuera del proyecto.
- **Depends on decision:** ADR-0012.
- **Harms:** más confirmaciones (RSK-7).
- **Threatened by:** scripts que llaman a otros (RSK-10).
- **Checked by:** un caso por concesión y un byte que la invalida.

### NFR-7

- **Satisfied by:** `RelPath`, rechazo de symlinks y validación del state.
- **Depends on decision:** ADR-0010, ADR-0013.
- **Harms:** quien enlaza `.claude` queda bloqueado.
- **Threatened by:** proyectos en subcarpetas y worktrees.
- **Checked by:** destinos hostiles.

### NFR-10

- **Satisfied by:** suite completa en tres sistemas.
- **Depends on decision:** ADR-0001.
- **Harms:** costo de integración continua.
- **Threatened by:** falta el repositorio en GitHub (RSK-12).
- **Checked by:** `check.yml`.

### NFR-11

- **Satisfied by:** target que solo traduce, opciones sin tipar y códigos abiertos.
- **Depends on decision:** ADR-0009.
- **Harms:** las opciones de un target se validan más tarde.
- **Threatened by:** un target que necesite un artefacto distinto de archivo, clave o entrada.
- **Checked by:** target de prueba.

## Findings

Todos resueltos en los artefactos. El detalle de cada vuelta:

| Severity | Finding | Artifact | Resolution |
| --- | --- | --- | --- |
| Crítica | Editar un destino durante la confirmación lo perdía | `data.md`, `c4.md` | Comprobación justo antes de escribir, `plan.changed` |
| Crítica | Un repositorio podía traer aprobaciones y registros falsos | `contracts.md`, `adrs/0012` | Aprobaciones fuera del proyecto (Q12) y state validado, también el diario |
| Crítica | `sync` borraba lo adoptado | `data.md` | Filas 11 y A10 (Q13) |
| Crítica | La lista de concesiones dejaba pasar valores nuevos | `adrs/0012` | Lista cerrada de inofensivos |
| Crítica | Un recurso aprobado podía ejecutar scripts de otro | `adrs/0012`, `contracts.md` | `foreign_executable_path` |
| Importante, 20 de la primera vuelta | Diario, bloques, git, `forget`, mayúsculas, carpetas, JSON no válido, entradas editadas, cambio de dueño, `plan --check`, normalización y orden de la hoja de ruta | `data.md`, `contracts.md`, `roadmap.md` | Tablas y secciones nuevas (Q14, Q15) |
| Importante, 8 de la segunda vuelta | Recuperación tras otra edición, recurso completo, contenedor ausente, destino bloqueado sin desear, líneas en bloques, identificador de bloque y origen en A7 | `data.md` | Corregido |
| Importante, 2 de la tercera vuelta | Alcance de `--force` en «Recurso completo» y pérdida de líneas en B6 | `data.md` | Aplicado el texto propuesto por el revisor |
| Menor, 10 | Coherencia entre documentos | Varios | Corregido |

## Open questions

| Question | Responsible |
| --- | --- |
| EXP-1: `.worktreeinclude` y `.git/info/exclude` | Edwin J. Páez, antes de `git-visibility` |
| Licencia, cuentas de firma y si el repositorio será privado | Edwin J. Páez, antes de `release-binaries` |

## Verdict

APPROVED, en la tercera vuelta. El revisor condicionó la aprobación a aplicar sus dos textos sin cambios. Están aplicados; al de «Recurso completo» se le añadió su propia nota sobre avisar de que un hook conservado sigue activo.
