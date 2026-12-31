# Verification

Comprobado el 2026-12-31 en Windows 11 con Rust 1.100.1 y git 2.56.1. Las pruebas citadas se ejecutaron con `cargo test --workspace --all-features`, junto con las demás compuertas: `fmt`, `clippy`, `doc` y `deny`, todas con código 0.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| execution-trust / Aprobación previa | `missing_approval_writes_nothing`, `json_never_prompts`, `empty_answer_means_no`, `one_no_stops_everything`, `every_yes_applies`, `a_change_while_asking_is_respected` | Pasan las 6 |
| execution-trust / Responder por adelantado | `approve_covers_only_named_resource`, `rejects_unknown_resource_id`, `yes_approves_all` | Pasan las 3 |
| execution-trust / Ligada al contenido | `asset_change_asks_again`, `approved_resource_does_not_ask_twice`, `unrelated_change_does_not_ask` | Pasan las 3 |
| execution-trust / Fuera del proyecto | `approvals_inside_project_are_ignored`, `failed_sync_stores_no_approval`, `unwanted_approvals_are_forgotten`, `clean_forgets_approvals_unless_it_keeps_something`, `invalid_approvals_are_not_overwritten`, `a_relative_data_folder_is_rejected` | Pasan las 6 |
| execution-trust / Ya presente en disco | `present_but_unapproved_is_reported` | Pasa |
| execution-trust / Lo desconocido pregunta | `unknown_field_needs_trust`, `other_tools_need_trust` | Pasan las 2 |
| execution-trust / Nada de otro recurso | `rejects_script_of_other_skill`, `rejects_parent_components`, `accepts_own_files`, `rejects_commands_of_other_resources` | Pasan las 4 |
| claude-output / Recursos que piden permisos | `hooks_grant_one_entry_per_command`, `every_sensitive_field_grants`, `read_only_tools_are_harmless`, `embedded_command_needs_trust`, `other_modes_need_trust` | Pasan las 5 |
| NFR-6 | `every_grant_kind_requires_approval` | Pasa |
| NFR-6 | `any_byte_invalidates_approval` | Pasa |
| Archivo de aprobaciones | `documented_approvals_round_trip` | Pasa |
| `trust` en `--json` | `trust_matches_documented_shape` | Pasa |
| State y archivo falsificados | `approvals_inside_project_are_ignored` | Pasa |
| Comando con retroceso y `ESC` | `prompt_shows_control_characters` | Pasa |

## Review

- Agente `acceptance-evaluator`, con el binario: los 22 escenarios, con las preguntas en una pseudoterminal real.
- Agente `security-auditor`: diez hallazgos, los más graves sobre comandos que no aparecían en la aprobación. Corregidos o aceptados en `docs/architecture/risks.md`.
- Agente `revisor-arquitectura`: ver `rules-and-commands`.
- El hash de confianza se comprobó con un cálculo independiente hecho desde la spec.

## Pending

- La carga en Claude Code real: gasta uso de la cuenta del usuario.
- `check.yml` no se ha ejecutado, porque no hay repositorio en GitHub: Linux y macOS están sin probar. La tarea de las compuertas y la de esta verificación se marcan cuando termine en verde.
