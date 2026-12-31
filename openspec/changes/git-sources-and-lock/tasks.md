# Tasks

## 1. Manifiesto y lock

- [ ] 1.1 Escribir las pruebas de fuentes git en `manifest.rs`, `documented_manifest_parses` y `documented_lock_round_trips`; fallan
- [ ] 1.2 Implementar `Source::Git`, `GitUrl` y las entradas git del lock; pasan

## 2. Git

- [ ] 2.1 Crear `TestRepo` y escribir las pruebas de `git.rs`; fallan
- [ ] 2.2 Implementar `SystemGit`; pasan en los tres sistemas
- [ ] 2.3 Escribir `redacts_credentials_from_git_output`; implementarlo; pasa

## 3. Caché y resolución

- [ ] 3.1 Escribir las pruebas de `cache.rs` y `resolve.rs`; fallan
- [ ] 3.2 Implementar `Cache` y `resolve`; pasan
- [ ] 3.3 Escribir `two_processes_share_the_cache`; implementar los bloqueos; pasa

## 4. Comandos

- [ ] 4.1 Escribir las pruebas de `update.rs` y `offline.rs`; fallan
- [ ] 4.2 Implementar `hydor update`, `status --check-updates` y la comprobación del lock en `plan --check`; pasan

## 5. Rendimiento y documentos

- [ ] 5.1 Escribir `perf_plan` y añadirla a `check.yml` en Linux y Windows; la mediana es menor de 500 ms
- [ ] 5.2 Definir en `docs/specs/cli.md` el `data` de `update` y comprobar `docs/specs/lock-and-state.md` contra el código

## 6. Validation loop

- [ ] 6.1 Every final gate passes
- [ ] 6.2 Evaluate every scenario, with another agent if the user approved it
- [ ] 6.3 Review the diff, and its security if needed, with another agent if the user approved it
- [ ] 6.4 Fix serious findings and repeat, three rounds at most
- [ ] 6.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate git-sources-and-lock --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
