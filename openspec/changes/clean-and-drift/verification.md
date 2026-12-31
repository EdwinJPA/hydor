# Verification

Comprobado el 2026-12-31 en Windows 11 con Rust 1.100.1 y git 2.56.1. Las pruebas citadas se ejecutaron con `cargo test --workspace --all-features`, junto con las demás compuertas: `fmt`, `clippy`, `doc` y `deny`, todas con código 0.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| ownership / Limpiar lo generado | `clean_restores_original_tree`, `clean_without_state_is_a_no_op` | Pasan las 2 |
| ownership / Conservar al limpiar | `clean_keeps_edited_file_and_record`, `clean_keeps_adopted_file`, `clean_needs_neither_manifest_nor_packs` | Pasan las 3 |
| ownership / Forzar | `forced_row_03`, `forced_row_07`, `forced_row_10`, `sync_force_keeps_adopted`, `force_never_lifts_blocked_paths_or_other_case`, `clean_keeps_the_record_of_what_it_keeps`, `clean_force_deletes_everything_it_can` | Pasan las 7 |
| ownership / Forzar un destino | `forces_named_conflict`, `force_only_replaces_what_hydor_manages`, `rejects_unknown_destination` | Pasan las 3 |
| plan-preview / Diferencias | `shows_changed_lines`, `json_diff_has_before_and_after`, `without_diff_there_is_no_content` | Pasan las 3 |
| NFR-3 | `clean_restores_original_tree` | Pasa |
| NFR-4 | `foreign_content_survives` | Pasa |
| `--json` de `clean` | `clean_reports_operations`, `clean_keeps_edited_file_and_record` | Pasan las 2 |
| `--force=../x` y `--force=CLAUDE.md` | `rejects_unknown_destination` | Pasa |

## Review

- Agente `acceptance-evaluator`, con el binario: los 11 escenarios. Encontró que `clean` dejaba `.hydor/sync.lock` tras matar un `sync`; corregido.
- Revisado con `sync-and-state`: mismos hallazgos y correcciones.

## Pending

- `check.yml` no se ha ejecutado, porque no hay repositorio en GitHub: Linux y macOS están sin probar. La tarea de las compuertas y la de esta verificación se marcan cuando termine en verde.
