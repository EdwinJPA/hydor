# Tasks

## 1. State y lock

- [x] 1.1 Escribir las pruebas de `state.rs` y `lock.rs`, con el rechazo de destinos ajenos; fallan
- [x] 1.2 Implementar `state`, `lock` y `Target::may_own` para Claude Code; pasan

## 2. Reconciliación

- [x] 2.1 Escribir `row_01_creates` a `row_12_blocks`, `row_14_forgets_blocked` y `kept_artifact_keeps_whole_resource`; fallan las que no existían
- [x] 2.2 Completar `reconcile` con el state; pasan
- [x] 2.3 Escribir las cuatro pruebas de mayúsculas, carpetas y dueño; implementar el orden y los bloqueos; pasan

## 3. Aplicación

- [x] 3.1 Escribir las pruebas de `apply.rs` y `lock.rs`; fallan
- [x] 3.2 Implementar `atomic`, `store`, `ProjectLock` y `apply` con diario; pasan
- [x] 3.3 Escribir `recovers_from_every_checkpoint` y `recovers_after_pack_change`; fallan
- [x] 3.4 Implementar `State::recover`; pasan

## 4. Comandos

- [x] 4.1 Escribir las pruebas de `sync.rs` y `ownership.rs`; fallan
- [x] 4.2 Implementar `app::sync` y `--expect-plan`; pasan
- [x] 4.3 Escribir `status_reports_every_situation`; implementar `hydor status`; pasa
- [x] 4.4 Completar el escenario «Con cambios» de `plan --check` con state; pasa
- [x] 4.5 Añadir `-v` y `-vv` con `tracing`; `hydor sync -v` escribe etapas en `stderr` y nada más en `stdout`

## 5. Determinismo y documentos

- [x] 5.1 Crear el pack `reference` y `generated_tree_has_expected_hash`; pasa en Windows (los otros dos, en 6.1)
- [x] 5.2 Comprobar `docs/specs/lock-and-state.md` y `docs/specs/cli.md` contra el código y corregir la diferencia

## 6. Validation loop

- [ ] 6.1 Every final gate passes. En Windows, todas; falta `check.yml` en Linux y macOS
- [x] 6.2 Evaluate every scenario, with another agent if the user approved it
- [x] 6.3 Review the diff, and its security if needed, with another agent if the user approved it
- [x] 6.4 Fix serious findings and repeat, three rounds at most
- [ ] 6.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate sync-and-state --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
