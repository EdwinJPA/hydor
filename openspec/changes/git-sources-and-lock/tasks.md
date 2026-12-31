# Tasks

## 1. Manifiesto y lock

- [x] 1.1 Escribir las pruebas de fuentes git en `manifest.rs`, `documented_manifest_parses` y `documented_lock_round_trips`; fallan
- [x] 1.2 Implementar `Source::Git`, `GitUrl` y las entradas git del lock; pasan

## 2. Git

- [x] 2.1 Crear `TestRepo` y escribir las pruebas de `git.rs`; fallan
- [x] 2.2 Implementar `SystemGit`; pasan en Windows (los otros dos, en 6.1)
- [x] 2.3 Escribir `redacts_credentials_from_git_output`; implementarlo; pasa

## 3. Caché y resolución

- [x] 3.1 Escribir las pruebas de `resolve.rs`; fallan
- [x] 3.2 Implementar `Cache` y `resolve`; pasan
- [x] 3.3 Escribir `several_runs_share_the_cache`; implementar los bloqueos; pasa

## 4. Comandos

- [x] 4.1 Escribir las pruebas de `git_sources.rs`; fallan
- [x] 4.2 Implementar `hydor update`, `status --check-updates` y la comprobación del lock en `plan --check`; pasan

## 5. Rendimiento y documentos

- [x] 5.1 Escribir `perf_plan` y añadirla a `check.yml` en Linux y Windows; la mediana es menor de 500 ms
- [x] 5.2 Definir en `docs/specs/cli.md` el `data` de `update` y comprobar `docs/specs/lock-and-state.md` contra el código

## 6. Validation loop

- [ ] 6.1 Every final gate passes. En Windows, todas; falta `check.yml` en Linux y macOS
- [x] 6.2 Evaluate every scenario, with another agent if the user approved it
- [x] 6.3 Review the diff, and its security if needed, with another agent if the user approved it
- [x] 6.4 Fix serious findings and repeat, three rounds at most
- [ ] 6.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate git-sources-and-lock --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
