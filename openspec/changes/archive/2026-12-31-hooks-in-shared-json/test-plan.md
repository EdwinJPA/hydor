# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| shared-json / Conservar lo ajeno | unit | `hydor-fs/src/json_edit.rs`: `round_trip_preserves_bytes`, con 2 y 4 espacios, tabuladores, `CRLF`, comentarios, sin salto final y arreglo vacío; `inline_containers_keep_data` para la excepción de NFR-3 |
| shared-json / Limpiar, Archivo creado por Hydor | e2e | `hydor-cli/tests/hooks.rs`: `clean_restores_settings`, `clean_removes_created_settings` |
| shared-json / Entradas sin identificador | unit | `hydor-core/src/entries.rs`: `row_a01_adopts` … `rows_a09_to_a11_release`; `src/reconcile.rs`: `row_a08_blocks_unless_forced`, `row_a10_keeps_the_whole_resource`, `row_a11_keeps_what_an_edited_entry_could_use`, `row_13_blocks_once_per_file`, `event_change_moves_entry` |
| shared-json / Entradas sin identificador | e2e | `hydor-cli/tests/hooks.rs`: `identical_user_hook_survives_clean`, `reformatted_file_has_no_changes`, `edited_hook_blocks_sync` |
| shared-json / Archivo no válido | e2e | `hydor-cli/tests/hooks.rs`: `row_13_reports_invalid_json`, `creates_missing_containers` |
| pack-format / Lectura de hooks | unit | `hydor-core/src/pack/hook.rs`: `reads_shell_hook`, `rejects_command_and_program`, `rejects_file_and_folder_with_same_name`, `rejects_zero_timeout` |
| pack-format / Placeholders | unit | `hydor-core/src/interpolate.rs`: `splits_placeholders`, `escapes_dollar_brace`, `rejects_unknown_placeholder`; `hydor-core/src/pack/hook.rs`: `rejects_missing_asset`; `skill_body_is_not_interpolated` |
| claude-output / Hook en Claude Code | unit | `hydor-target-claude/src/hook.rs`: `renders_exec_hook`, `quotes_paths_in_shell`, `uses_claude_event`, `grant_shows_rendered_command` |
| claude-output / Hooks portables | unit | `hydor-target-claude/src/hook.rs`: `warns_about_ignored_matcher`, `rejects_placeholders_that_the_shell_does_not_expand`; `hydor-core/src/validate.rs`: `env_requires_shell`, `env_in_exec_is_rejected`, `warns_about_script_program` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-3 | `clean_restores_settings` | Idéntico |
| NFR-4 | `foreign_entries_survive`, con secuencias al azar sobre un arreglo compartido | 0 cambios ajenos en 1.000 casos |
| NFR-5 | `recovers_from_every_checkpoint` con JSON, y `recovers_after_later_edit` | 100 % |
| NFR-6 | `grant_shows_rendered_command` y `hook_asset_change_asks_again` | 100 % |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| `docs/specs/pack.md`, ejemplos de hook | consumer | `hydor-core/tests/docs.rs`: `documented_hooks_parse` |
| `docs/architecture/target-claude.md`, entrada de hook | provider | `hydor-target-claude/tests/docs.rs`: `documented_hook_entry_matches` |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Pack → agente | Cambiar solo `check.sh` | `hook_asset_change_asks_again` |
| Pack → settings | `extensions.claude.command` | `rejects_typed_field_in_hook_extensions` |

## Doubles and fixtures

Los formatos de la prueba de ida y vuelta están en la propia prueba: git podría cambiar los finales de línea de un archivo.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Hook activo | Instalar un hook que escribe en un archivo, editar algo con Claude Code y ver el archivo, en Windows y en otro sistema |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
