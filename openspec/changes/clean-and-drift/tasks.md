# Tasks

## 1. Forzar

- [x] 1.1 Escribir las pruebas `forced_*`, `row_12_ignores_force` y `force_managed_keeps_conflict`; fallan
- [x] 1.2 Implementar `Force` en `reconcile`; pasan
- [x] 1.3 Escribir las pruebas de `force.rs`; añadir la opción y las ayudas con el comando exacto; pasan

## 2. Limpiar

- [x] 2.1 Escribir las pruebas de `clean.rs`; fallan
- [x] 2.2 Implementar `Mode::Clean` y `app::clean`; pasan
- [x] 2.3 Escribir `foreign_content_survives` con 1.000 casos; corregir lo que encuentre en su origen; pasa

## 3. Diferencias

- [x] 3.1 Escribir las pruebas de `diff.rs`; fallan
- [x] 3.2 Implementar `ui::diff` y los campos `before` y `after`; pasan
- [x] 3.3 Comprobar `docs/specs/cli.md` contra el código y corregir la diferencia

## 4. Validation loop

- [ ] 4.1 Every final gate passes. En Windows, todas; falta `check.yml` en Linux y macOS
- [x] 4.2 Evaluate every scenario, with another agent if the user approved it
- [x] 4.3 Review the diff, and its security if needed, with another agent if the user approved it
- [x] 4.4 Fix serious findings and repeat, three rounds at most
- [ ] 4.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate clean-and-drift --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
