# Tasks

## 1. Rules

- [ ] 1.1 Escribir las pruebas de `pack/rule.rs`, `rule.rs` y `documented_rule_parses`; fallan
- [ ] 1.2 Extraer `pack::markdown` de la lectura de skills, sin cambiar sus pruebas; siguen pasando
- [ ] 1.3 Implementar la lectura y la traducción de rules; pasan

## 2. Commands

- [ ] 2.1 Escribir las pruebas de `pack/command.rs`, `command.rs`, `documented_command_parses` y `embedded_command_in_command_needs_trust`; fallan
- [ ] 2.2 Implementar la lectura y la traducción de commands; pasan
- [ ] 2.3 Escribir `rejects_skill_and_command_with_same_name`; implementarlo; pasa

## 3. Recorrido completo

- [ ] 3.1 Crear el fixture y `rules_and_commands_sync_and_clean`; pasa sin tocar `reconcile` ni `apply`
- [ ] 3.2 Añadir una rule y un command al pack `reference` y actualizar el hash esperado; pasa en los tres sistemas
- [ ] 3.3 Comprobar `docs/specs/pack.md` y `docs/architecture/target-claude.md` contra el código y corregir la diferencia

## 4. Validation loop

- [ ] 4.1 Every final gate passes
- [ ] 4.2 Evaluate every scenario, with another agent if the user approved it
- [ ] 4.3 Review the diff, and its security if needed, with another agent if the user approved it
- [ ] 4.4 Fix serious findings and repeat, three rounds at most
- [ ] 4.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate rules-and-commands --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
