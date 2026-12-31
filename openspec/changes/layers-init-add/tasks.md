# Tasks

## 1. Capas

- [ ] 1.1 Escribir las pruebas de `layers.rs`; fallan
- [ ] 1.2 Implementar `load_manifest` y su uso en todos los comandos; pasan

## 2. Crear

- [ ] 2.1 Escribir las pruebas de `init.rs`; fallan
- [ ] 2.2 Implementar `hydor init`; pasan

## 3. Añadir

- [ ] 3.1 Escribir las pruebas de `manifest_edit.rs`; fallan
- [ ] 3.2 Implementar `add_source`; pasan
- [ ] 3.3 Escribir las pruebas de `add.rs`; implementar `hydor add`; pasan

## 4. Primer uso

- [ ] 4.1 Escribir `init_add_sync_in_empty_folder`; pasa
- [ ] 4.2 Definir en `docs/specs/cli.md` el `data` de `init` y `add`, y escribir «Empezar» en `README.md`; sus comandos se ejecutaron tal como están escritos

## 5. Validation loop

- [ ] 5.1 Every final gate passes
- [ ] 5.2 Evaluate every scenario, with another agent if the user approved it
- [ ] 5.3 Review the diff, and its security if needed, with another agent if the user approved it
- [ ] 5.4 Fix serious findings and repeat, three rounds at most
- [ ] 5.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate layers-init-add --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
