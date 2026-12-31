# Tasks

## 1. Concesiones

- [x] 1.1 Escribir las pruebas de `extensions.rs`, con `every_grant_kind_requires_approval`; fallan
- [x] 1.2 Convertir los errores `needs_trust` en concesiones y añadir `foreign_executable_path`; pasan

## 2. Aprobaciones

- [x] 2.1 Escribir `any_byte_invalidates_approval`, `documented_approvals_round_trip` y las pruebas de `pending`; fallan
- [x] 2.2 Implementar `trust` y `approvals`; pasan

## 3. Sync

- [x] 3.1 Escribir las pruebas de `trust.rs`; fallan
- [x] 3.2 Exigir las aprobaciones en `app::sync`, con `--yes` y `--approve`; pasan
- [x] 3.3 Escribir `empty_answer_means_no` y `prompt_shows_control_characters`; implementar `ui::trust`; pasan
- [x] 3.4 Añadir `trust` a `plan` en texto y JSON; `trust_matches_documented_shape` pasa
- [x] 3.5 Comprobar `docs/specs/cli.md` y `docs/architecture/target-claude.md` contra el código, y la lista de campos contra la documentación vigente de Claude Code; corregir la diferencia

## 4. Validation loop

- [ ] 4.1 Every final gate passes. En Windows, todas; falta `check.yml` en Linux y macOS
- [x] 4.2 Evaluate every scenario, with another agent if the user approved it
- [x] 4.3 Review the diff, and its security if needed, with another agent if the user approved it
- [x] 4.4 Fix serious findings and repeat, three rounds at most
- [ ] 4.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate execution-trust --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
