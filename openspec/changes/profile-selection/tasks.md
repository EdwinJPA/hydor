# Tasks

## 1. Change

- [x] 1.1 Escribir las pruebas de `profile.rs` (`includes_then_excludes`, `empty_include_means_all`, `matches_kind_across_packs`, `rejects_partial_wildcard`, `reports_unmatched_pattern`); fallan
- [x] 1.2 Implementar `Pattern`, `Profile` y la selección, entre resolver las referencias y comprobar los nombres; pasan
- [x] 1.3 Escribir `excluded_reference_does_not_move` en `select.rs` y las pruebas de `hydor-cli/tests/profile.rs` (`profile_option_overrides_manifest`, `leaving_profile_removes_skill`, `status_lists_not_included`); fallan
- [x] 1.4 Implementar `validate.excluded_ref`, `--profile` y `included` en `status`; pasan, y el mensaje coincide con el ejemplo de `docs/specs/cli.md`

## 2. Validation

- [ ] 2.1 Run every gate of proposal.md; verify all pass. En Windows, todas; falta `check.yml` en Linux y macOS
- [x] 2.2 Review the full diff, with another agent if the user approved it, and fix serious findings
- [ ] 2.3 Write verification.md with the evidence for each acceptance criterion, then mark every task as done, this one included

## Closing

- Run `openspec validate profile-selection --strict` and archive the change.
