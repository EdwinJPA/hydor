# Tasks

## 1. Preparación

- [ ] 1.1 Leer `findings.md` de `worktree-include-spike` y confirmar o corregir `design.md`; EXP-1 figura respondida. Pendiente: el experimento necesita permiso del usuario

## 2. Bloques

- [x] 2.1 Escribir `row_b1_appends` a `row_b6_removes`; fallan
- [x] 2.2 Implementar `hydor-core::blocks`; pasan

## 3. Repositorio y patrones

- [x] 3.1 Escribir las pruebas de `git_layout` (normal, worktree, submódulo, subcarpeta, sin git), `rejects_fake_git_dir` y `patterns_match_git`; fallan
- [x] 3.2 Implementar `git_layout` y los patrones; pasan en Windows (los otros dos, en 5.1)

## 4. Recorrido completo

- [x] 4.1 Escribir las pruebas de `git_visibility.rs`; fallan
- [x] 4.2 Añadir los bloques a `reconcile`, `apply`, `recover` y `clean`; pasan
- [x] 4.3 Escribir `both_files_go_back_to_what_they_were` y ampliar `recovers_from_every_checkpoint`; pasan
- [x] 4.4 Comprobar `docs/architecture/target-claude.md` contra el código y corregir la diferencia

## 5. Validation loop

- [ ] 5.1 Every final gate passes. En Windows, todas; falta `check.yml` en Linux y macOS
- [x] 5.2 Evaluate every scenario, with another agent if the user approved it
- [x] 5.3 Review the diff, and its security if needed, with another agent if the user approved it
- [x] 5.4 Fix serious findings and repeat, three rounds at most
- [ ] 5.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate git-visibility --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
