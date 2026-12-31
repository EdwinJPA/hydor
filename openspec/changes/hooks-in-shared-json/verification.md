# Verification

Comprobado el 2026-12-31 en Windows 11 con Rust 1.100.1 y git 2.56.1. Las pruebas citadas se ejecutaron con `cargo test --workspace --all-features`, junto con las demás compuertas: `fmt`, `clippy`, `doc` y `deny`, todas con código 0.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| shared-json / Conservar lo ajeno | `round_trip_preserves_bytes`, `inline_containers_keep_data` | Pasan las 2 |
| shared-json / Limpiar, Archivo creado por Hydor | `clean_restores_settings`, `clean_removes_created_settings` | Pasan las 2 |
| shared-json / Entradas sin identificador | `row_a01_adopts`, `rows_a09_to_a11_release`, `row_a08_blocks_unless_forced`, `row_a10_keeps_the_whole_resource`, `row_a11_keeps_what_an_edited_entry_could_use`, `row_13_blocks_once_per_file`, `event_change_moves_entry` | Pasan las 7 |
| shared-json / Entradas sin identificador | `identical_user_hook_survives_clean`, `reformatted_file_has_no_changes`, `edited_hook_blocks_sync` | Pasan las 3 |
| shared-json / Archivo no válido | `row_13_reports_invalid_json`, `creates_missing_containers` | Pasan las 2 |
| pack-format / Lectura de hooks | `reads_shell_hook`, `rejects_command_and_program`, `rejects_file_and_folder_with_same_name`, `rejects_zero_timeout` | Pasan las 4 |
| pack-format / Placeholders | `splits_placeholders`, `escapes_dollar_brace`, `rejects_unknown_placeholder`, `rejects_missing_asset`, `skill_body_is_not_interpolated` | Pasan las 5 |
| claude-output / Hook en Claude Code | `renders_exec_hook`, `quotes_paths_in_shell`, `uses_claude_event`, `grant_shows_rendered_command` | Pasan las 4 |
| claude-output / Hooks portables | `warns_about_ignored_matcher`, `rejects_placeholders_that_the_shell_does_not_expand`, `env_requires_shell`, `env_in_exec_is_rejected`, `warns_about_script_program` | Pasan las 5 |
| NFR-3 | `clean_restores_settings` | Pasa |
| NFR-4 | `foreign_entries_survive` | Pasa |
| NFR-5 | `recovers_from_every_checkpoint`, `recovers_after_later_edit` | Pasan las 2 |
| NFR-6 | `grant_shows_rendered_command`, `hook_asset_change_asks_again` | Pasan las 2 |
| `docs/specs/pack.md`, ejemplos de hook | `documented_hooks_parse` | Pasa |
| `docs/architecture/target-claude.md`, entrada de hook | `documented_hook_entry_matches` | Pasa |
| Cambiar solo `check.sh` | `hook_asset_change_asks_again` | Pasa |
| `extensions.claude.command` | `rejects_typed_field_in_hook_extensions` | Pasa |

## Review

- Agente `acceptance-evaluator`, con el binario: los 24 escenarios.
- Agente `security-auditor`, junto con `mcp-servers`: dos altas, tres medias, cuatro bajas y una sospecha. Las diez, corregidas.
- Agente `revisor-arquitectura`: ningún crítico, tres importantes y tres menores. 3.000 secuencias al azar de `sync` y `clean` sin perder claves ni entradas. Se corrigieron todos, salvo los espacios dentro del contenedor editado, que pasan a ser una excepción declarada de NFR-3 (ADR-0016).
- Mutaciones: 33. Sobrevivieron cinco, y las cinco tienen ya su prueba.

## Pending

- Que Claude Code ejecute los hooks instalados: gasta uso de la cuenta del usuario.
- `check.yml` no se ha ejecutado, porque no hay repositorio en GitHub: Linux y macOS están sin probar. La tarea de las compuertas y la de esta verificación se marcan cuando termine en verde.
