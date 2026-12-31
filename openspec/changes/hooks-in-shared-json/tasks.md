# Tasks

## 1. Edición de JSON

- [x] 1.1 Escribir `round_trip_preserves_bytes` e `inline_containers_keep_data`; fallan
- [x] 1.2 Implementar `apply_edits`; pasan

## 2. Reconciliación de entradas

- [x] 2.1 Escribir `row_a01_adopts` a `rows_a09_to_a11_release`, `event_change_moves_entry` y la fila 13; fallan
- [x] 2.2 Implementar `json::hash` y las filas en `reconcile`; pasan
- [x] 2.3 Ampliar `observe`, `apply` y el diario con `EditJson`; `recovers_from_every_checkpoint` y `recovers_after_later_edit` pasan con JSON

## 3. Lectura

- [x] 3.1 Escribir las pruebas de `interpolate.rs`, `pack/hook.rs` y `documented_hooks_parse`; fallan
- [x] 3.2 Implementar `Template` y la lectura de hooks; pasan

## 4. Claude Code

- [x] 4.1 Escribir las pruebas de `hook.rs` y `documented_hook_entry_matches`; fallan
- [x] 4.2 Implementar la traducción, los assets, las concesiones y `hooks_file`; pasan

## 5. Recorrido completo

- [x] 5.1 Escribir las pruebas de `tests/hooks.rs`; pasan
- [x] 5.2 Escribir `foreign_entries_survive`; pasa con 1.000 casos
- [x] 5.3 Añadir un hook con asset al pack `reference` y actualizar el hash esperado; pasa en Windows (los otros dos, en 6.1)
- [x] 5.4 Comprobar `docs/architecture/target-claude.md` contra el código y la documentación vigente de hooks; corregir la diferencia

## 6. Validation loop

- [ ] 6.1 Every final gate passes. En Windows, todas; falta `check.yml` en Linux y macOS
- [x] 6.2 Evaluate every scenario, with another agent if the user approved it
- [x] 6.3 Review the diff, and its security if needed, with another agent if the user approved it
- [x] 6.4 Fix serious findings and repeat, three rounds at most
- [ ] 6.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate hooks-in-shared-json --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
