# Tasks

## 1. State y lock

- [ ] 1.1 Escribir `documented_state_round_trips`, `documented_lock_parses`, `rejects_future_state_version` y el rechazo de destinos ajenos; fallan
- [ ] 1.2 Implementar `state`, `lock` y `Target::may_own` para Claude Code; pasan

## 2. Reconciliación

- [ ] 2.1 Escribir `row_01_creates` a `row_12_blocks`, `row_14_forgets_blocked` y `kept_artifact_keeps_whole_resource`; fallan las que no existían
- [ ] 2.2 Completar `reconcile` con el state; pasan
- [ ] 2.3 Escribir las cuatro pruebas de mayúsculas, carpetas y dueño; implementar el orden y los bloqueos; pasan

## 3. Aplicación

- [ ] 3.1 Escribir las pruebas de `apply.rs` y `lock.rs`; fallan
- [ ] 3.2 Implementar `atomic`, `store`, `ProjectLock` y `apply` con diario; pasan
- [ ] 3.3 Escribir `recovers_from_every_checkpoint` y `recovers_after_pack_change`; fallan
- [ ] 3.4 Implementar `State::recover`; pasan

## 4. Comandos

- [ ] 4.1 Escribir las pruebas de `sync.rs` y `ownership.rs`; fallan
- [ ] 4.2 Implementar `app::sync` y `--expect-plan`; pasan
- [ ] 4.3 Escribir `status_reports_edited_resource`; implementar `hydor status`; pasa
- [ ] 4.4 Completar el escenario «Con cambios» de `plan --check` con state; pasa
- [ ] 4.5 Añadir `-v` y `-vv` con `tracing`; `hydor sync -v` escribe etapas en `stderr` y nada más en `stdout`

## 5. Determinismo y documentos

- [ ] 5.1 Crear el pack `reference` y `generated_tree_has_expected_hash`; pasa en los tres sistemas
- [ ] 5.2 Comprobar `docs/specs/lock-and-state.md` y `docs/specs/cli.md` contra el código y corregir la diferencia

## 6. Validation loop

- [ ] 6.1 Every final gate passes
- [ ] 6.2 Evaluate every scenario, with another agent if the user approved it
- [ ] 6.3 Review the diff, and its security if needed, with another agent if the user approved it
- [ ] 6.4 Fix serious findings and repeat, three rounds at most
- [ ] 6.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate sync-and-state --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
