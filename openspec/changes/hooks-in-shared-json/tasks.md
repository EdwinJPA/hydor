# Tasks

## 1. Edición de JSON

- [ ] 1.1 Crear los siete formatos y escribir `round_trip_preserves_bytes` e `inline_containers_keep_data`; fallan
- [ ] 1.2 Implementar `apply_edits`; pasan

## 2. Reconciliación de entradas

- [ ] 2.1 Escribir `row_a01_adopts` a `row_a11_forgets`, `event_change_moves_entry` y la fila 13; fallan
- [ ] 2.2 Implementar `canonical` y las filas en `reconcile`; pasan
- [ ] 2.3 Ampliar `observe`, `apply` y el diario con `EditJson`; `recovers_from_every_checkpoint` y `recovers_after_later_edit` pasan con JSON

## 3. Lectura

- [ ] 3.1 Escribir las pruebas de `interpolate.rs`, `pack/hook.rs` y `documented_hooks_parse`; fallan
- [ ] 3.2 Implementar `Template` y la lectura de hooks; pasan

## 4. Claude Code

- [ ] 4.1 Escribir las pruebas de `hook.rs` y `documented_hook_entry_matches`; fallan
- [ ] 4.2 Implementar la traducción, los assets, las concesiones y `hooks_file`; pasan

## 5. Recorrido completo

- [ ] 5.1 Escribir las pruebas de `tests/hooks.rs`; pasan
- [ ] 5.2 Ampliar `foreign_content_survives` con settings; pasa con 1.000 casos
- [ ] 5.3 Añadir un hook con asset al pack `reference` y actualizar el hash esperado; pasa en los tres sistemas
- [ ] 5.4 Comprobar `docs/architecture/target-claude.md` contra el código y la documentación vigente de hooks; corregir la diferencia

## 6. Validation loop

- [ ] 6.1 Every final gate passes
- [ ] 6.2 Evaluate every scenario, with another agent if the user approved it
- [ ] 6.3 Review the diff, and its security if needed, with another agent if the user approved it
- [ ] 6.4 Fix serious findings and repeat, three rounds at most
- [ ] 6.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate hooks-in-shared-json --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
