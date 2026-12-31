# Tasks

## 1. Change

- [ ] 1.1 Escribir las pruebas de `select/profile.rs` (`includes_then_excludes`, `empty_include_means_all`, `matches_kind_across_packs`, `rejects_partial_wildcard`, `reports_unmatched_pattern`); fallan
- [ ] 1.2 Implementar `Pattern`, `Profile` y la selección entre `link` y `validate`; pasan
- [ ] 1.3 Escribir `excluded_reference_does_not_move` en `select/validate.rs` y las pruebas de `hydor-cli/tests/profile.rs` (`profile_option_overrides_manifest`, `leaving_profile_removes_skill`, `status_lists_not_included`); fallan
- [ ] 1.4 Implementar `validate.excluded_ref`, `--profile` y `included` en `status`; pasan, y el mensaje coincide con el ejemplo de `docs/specs/cli.md`

## 2. Validation

- [ ] 2.1 Run every gate of proposal.md; verify all pass
- [ ] 2.2 Review the full diff, with another agent if the user approved it, and fix serious findings
- [ ] 2.3 Write verification.md with the evidence for each acceptance criterion, then mark every task as done, this one included

## Closing

- Run `openspec validate profile-selection --strict` and archive the change.
