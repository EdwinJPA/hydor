# Tasks

## 1. Rules

- [x] 1.1 Escribir las pruebas de `pack/resources.rs`, `rule.rs` y `documented_rule_parses`; fallan
- [x] 1.2 Extraer `pack::markdown` de la lectura de skills, sin cambiar sus pruebas; siguen pasando
- [x] 1.3 Implementar la lectura y la traducción de rules; pasan

## 2. Commands

- [x] 2.1 Escribir las pruebas de `pack/resources.rs`, `command.rs`, `documented_command_parses` y `embedded_command_in_command_needs_trust`; fallan
- [x] 2.2 Implementar la lectura y la traducción de commands; pasan
- [x] 2.3 Escribir `rejects_skill_and_command_with_same_name`; implementarlo; pasa

## 3. Recorrido completo

- [x] 3.1 Escribir `text_resources_sync_and_clean`; pasa sin tocar `reconcile` ni `apply`
- [x] 3.2 Añadir una rule y un command al pack `reference` y actualizar el hash esperado; pasa en los tres sistemas
- [x] 3.3 Comprobar `docs/specs/pack.md` y `docs/architecture/target-claude.md` contra el código y corregir la diferencia

## 4. Validation loop

- [ ] 4.1 Every final gate passes. En Windows, todas; falta `check.yml` en Linux y macOS
- [x] 4.2 Evaluate every scenario, with another agent if the user approved it
- [x] 4.3 Review the diff, and its security if needed, with another agent if the user approved it
- [x] 4.4 Fix serious findings and repeat, three rounds at most
- [ ] 4.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate rules-and-commands --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
