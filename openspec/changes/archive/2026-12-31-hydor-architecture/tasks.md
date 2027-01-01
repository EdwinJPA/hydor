# Publication

## 1. ADRs

- [x] 1.1 Copiar `adrs/` a `docs/adr/` (0009 a 0015); los números son únicos y los enlaces resuelven
- [x] 1.2 Marcar ADR-0002 como reemplazado por ADR-0009 y ADR-0006 por ADR-0010; es su única edición

## 2. Living documents

- [x] 2.1 Publicar requirements, strategy, c4, clients, data, infrastructure, crosscutting y risks en `docs/architecture/`; sin marcas y con una línea de historial
- [x] 2.2 Integrar domain.md en `docs/glossary.md` y `docs/architecture/domain.md`; cada término nuevo o cambiado aparece una vez
- [x] 2.3 Publicar roadmap.md en `docs/architecture/roadmap.md`, dejar en `docs/roadmap.md` un puntero, porque ADR-0005 lo enlaza y no se edita, y actualizar los demás enlaces
- [x] 2.4 Actualizar `docs/architecture/overview.md`, `ir.md` y `target-claude.md` con lo marcado en c4.md y contracts.md; el resto no cambia

## 3. Contracts

- [x] 3.1 Integrar contracts.md y `schemas/` en `docs/specs/` (ADR-0015); los JSON de ejemplo se leen
- [x] 3.2 Integrar las tablas de reconciliación, bloques, `clean` y recuperación en `docs/specs/lock-and-state.md`

## 4. Feedback

- [x] 4.1 N/A: no había elementos abiertos; crear `docs/architecture/feedback.md` con su cabecera

## 5. Handoff

- [x] 5.1 Actualizar `CLAUDE.md`, `README.md`, `docs/README.md`, `docs/vision.md`, la skill `implementar-slice` y el agente `revisor-arquitectura` donde citan la hoja de ruta, la fuente de verdad o quién escribe el lock
- [x] 5.2 Abrir los 15 cambios de la hoja de ruta con su schema y sus artefactos; `openspec status` los muestra completos

## 6. Verify

- [x] 6.1 Cada archivo publicado existe, sus enlaces relativos resuelven, `openspec list` muestra cada cambio y `openspec validate --changes --strict` pasa
