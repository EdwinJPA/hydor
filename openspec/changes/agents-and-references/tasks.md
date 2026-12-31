# Tasks

## 1. Lectura

- [x] 1.1 Escribir las pruebas de `pack/resources.rs` y ; fallan
- [x] 1.2 Implementar `Agent<RawRef>` y su lectura; pasan

## 2. Referencias

- [x] 2.1 Escribir las pruebas de `select.rs` y `select.rs`; fallan
- [x] 2.2 Sustituir `assemble` por `link` y `validate`; pasan, y las de los cambios anteriores también
- [x] 2.3 Escribir `explains_unresolved_reference`; ajustar el mensaje al ejemplo de `docs/specs/cli.md`; pasa

## 3. Claude Code

- [x] 3.1 Escribir las pruebas de `agent.rs`; fallan
- [x] 3.2 Implementar la traducción y la lista de campos inofensivos de agents; pasan
- [x] 3.3 Añadir un agent al pack `reference` y actualizar el hash esperado; pasa en los tres sistemas
- [x] 3.4 Comprobar `docs/architecture/ir.md` y `docs/architecture/target-claude.md` contra el código y corregir la diferencia

## 4. Validation loop

- [ ] 4.1 Every final gate passes. En Windows, todas; falta `check.yml` en Linux y macOS
- [x] 4.2 Evaluate every scenario, with another agent if the user approved it
- [x] 4.3 Review the diff, and its security if needed, with another agent if the user approved it
- [x] 4.4 Fix serious findings and repeat, three rounds at most
- [ ] 4.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate agents-and-references --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
