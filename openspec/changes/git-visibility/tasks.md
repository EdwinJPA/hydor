# Tasks

## 1. Preparación

- [ ] 1.1 Leer `findings.md` de `worktree-include-spike` y confirmar o corregir `design.md`; EXP-1 figura respondida

## 2. Bloques

- [ ] 2.1 Escribir `row_b1_appends` a `row_b6_removes` y `round_trip_preserves_file`; fallan
- [ ] 2.2 Implementar `managed_block`; pasan

## 3. Repositorio y patrones

- [ ] 3.1 Escribir las pruebas de `git_layout` (normal, worktree, submódulo, subcarpeta, sin git), `rejects_fake_git_dir` y `patterns_match_git`; fallan
- [ ] 3.2 Implementar `git_layout` y los patrones; pasan en los tres sistemas

## 4. Recorrido completo

- [ ] 4.1 Escribir las pruebas de `git_visibility.rs`; fallan
- [ ] 4.2 Añadir los bloques a `reconcile`, `apply`, `recover` y `clean`; pasan
- [ ] 4.3 Ampliar `clean_restores_original_tree`, `foreign_content_survives` y `recovers_from_every_checkpoint`; pasan
- [ ] 4.4 Comprobar `docs/architecture/target-claude.md` contra el código y corregir la diferencia

## 5. Validation loop

- [ ] 5.1 Every final gate passes
- [ ] 5.2 Evaluate every scenario, with another agent if the user approved it
- [ ] 5.3 Review the diff, and its security if needed, with another agent if the user approved it
- [ ] 5.4 Fix serious findings and repeat, three rounds at most
- [ ] 5.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate git-visibility --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
