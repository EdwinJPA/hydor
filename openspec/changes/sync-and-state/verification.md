# Verification

Comprobado el 2026-12-31 en Windows 11 con Rust 1.100.1 y git 2.56.1. Las pruebas citadas se ejecutaron con `cargo test --workspace --all-features`, junto con las demás compuertas: `fmt`, `clippy`, `doc` y `deny`, todas con código 0.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| ownership / todas las filas | `row_01_creates`, `row_12_blocks`, `row_14_forgets_blocked`, `kept_artifact_keeps_whole_resource` | Pasan las 4 |
| ownership / mayúsculas, archivo que pasa a carpeta y al revés, cambio de dueño | `renames_when_only_case_changes`, `file_becomes_folder`, `folder_becomes_file`, `owner_moves_to_other_pack` | Pasan las 4 |
| apply-changes / Primer sync, El pack cambia | `first_sync_writes_and_records`, `pack_change_updates_and_removes` | Pasan las 2 |
| apply-changes / Segundo sync | `second_sync_touches_nothing` | Pasa |
| apply-changes / Recuperación | `recovers_from_every_checkpoint`, `recovers_after_pack_change`, `recovers_when_the_pack_goes_back`, `edit_after_death_is_not_lost` | Pasan las 4 |
| apply-changes / Fallo de una operación | `failed_write_keeps_completed_records` | Pasa |
| apply-changes / Un solo escritor | `second_writer_is_rejected` | Pasa |
| apply-changes / Plan esperado | `expect_plan_rejects_other_plan` | Pasa |
| apply-changes / Árbol de referencia | `generated_tree_has_expected_hash` | Pasa |
| apply-changes / Estado visible | `status_reports_every_situation` | Pasa |
| ownership / Conflicto, Adopción, Ediciones | `conflict_changes_nothing`, `lost_state_is_adopted`, `undesired_adopted_file_is_kept`, `edited_file_blocks_update`, `undesired_edited_file_is_kept`, `deleted_file_is_restored` | Pasan las 6 |
| ownership / Cambios durante la ejecución | `edit_after_plan_is_preserved` | Pasa |
| ownership / Dentro del proyecto | `never_writes_through_symlink`, `forbidden_files_are_untouched` | Pasan las 2 |
| ownership / State no fiable | `forged_state_is_rejected`, `forged_journal_is_rejected`, `invalid_state_is_not_overwritten` | Pasan las 3 |
| NFR-1 | `generated_tree_has_expected_hash` | Pasa |
| NFR-2 | `second_sync_touches_nothing` | Pasa |
| NFR-4 | `edit_after_plan_is_preserved` | Pasa |
| NFR-5 | `recovers_from_every_checkpoint` | Pasa |
| NFR-7 | `never_writes_through_symlink` | Pasa |
| State | `state_round_trips` | Pasa |
| Lock | `reads_what_it_writes` | Pasa |
| `--json` de `sync` y `status` | `pack_change_updates_and_removes` | Pasa |
| State con `CLAUDE.md`, `../x` y `src/main.rs`, en registros, temporales y bloques | `forged_state_is_rejected`, `forged_journal_is_rejected` | Pasan las 2 |
| `.claude` y `.claude/skills` enlazados, también creados tras el plan | `never_writes_through_symlink` | Pasa |

## Review

- Agente `acceptance-evaluator`, con el binario: 20 de 21 escenarios. El otro, «Árbol de referencia», compara tres sistemas y solo había Windows. En 47 procesos matados con el diario a medias, la orden siguiente se recuperó.
- Agente `revisor-arquitectura`, junto con `clean-and-drift`: dos críticos y cinco importantes. Los críticos: un enlace en `.hydor/*.tmp` hacía que `sync` sobrescribiera un archivo ajeno, y una carpeta se borraba a través de un enlace. Los siete están corregidos con su prueba.
- En la revisión de `hooks-in-shared-json` se repitió la recuperación con el binario: 640 procesos matados, 138 con el diario a medias, sin pérdidas.

## Continuous integration

`check.yml` termina en verde en Ubuntu 24.04, Windows Server 2025 y macOS 26 con el commit `b13d49b` (ejecución 53057819898). En macOS falló `two_writers_never_coincide`: el sistema contesta «argumento no válido» si la carpeta del bloqueo desaparece. Corregido en `9c6f806`.
