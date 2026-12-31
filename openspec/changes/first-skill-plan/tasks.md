# Tasks

## 1. Tipos base

- [x] 1.1 Escribir `rejects_unsafe_paths`, `rel_path_never_escapes` y las pruebas de `Name` (`a--b`, `-x`, 64 y 65 caracteres); fallan
- [x] 1.2 Implementar `diagnostic` e `id`; pasan

## 2. Manifiesto

- [x] 2.1 Escribir las cuatro pruebas de `manifest.rs`; fallan
- [x] 2.2 Implementar `parse_manifest` con posiciones; pasan

## 3. Pack

- [x] 3.1 Crear los fixtures y escribir las pruebas de `pack.rs` y `documented_skill_parses`; fallan
- [x] 3.2 Implementar `PackTree`, su hash y `parse_pack`; pasan
- [x] 3.3 Escribir las pruebas de `hydor-source/tests/path.rs`; fallan
- [x] 3.4 Implementar `read_path_pack` con límites; pasan

## 4. Claude Code

- [x] 4.1 Escribir las pruebas de `frontmatter.rs`, `skill.rs` y `extensions.rs`; fallan
- [x] 4.2 Implementar `ClaudeTarget::render` para skills; pasan
- [x] 4.3 Escribir `rejects_destinations_that_differ_in_case`; implementarlo en `DesiredState::new`; pasa

## 5. Plan de punta a punta

- [x] 5.1 Escribir las pruebas de `reconcile` para las filas 1, 2, 3 y 12, y de `observe` con symlink y con otras mayúsculas; fallan
- [x] 5.2 Implementar `observe`, `reconcile` y `Plan::hash`; pasan
- [x] 5.3 Escribir `plans_first_skill` y `plan_leaves_project_untouched`; fallan
- [x] 5.4 Implementar `clap`, `app::plan` y `ui::text`; pasan
- [x] 5.5 Escribir las pruebas de `json.rs` y `code_catalog`; implementar `ui::json`; pasan
- [x] 5.6 Escribir el resto de `plan.rs` y `fake_target.rs`; pasan
- [x] 5.7 Comprobar que `docs/specs/cli.md` y `docs/architecture/ir.md` describen lo que hace el código; corregir la diferencia

## 6. Validation loop

- [ ] 6.1 Every final gate passes. En Windows, todas; falta `check.yml` en Linux y macOS
- [x] 6.2 Evaluate every scenario, with another agent if the user approved it
- [x] 6.3 Review the diff, and its security if needed, with another agent if the user approved it
- [x] 6.4 Fix serious findings and repeat, three rounds at most
- [ ] 6.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate first-skill-plan --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
