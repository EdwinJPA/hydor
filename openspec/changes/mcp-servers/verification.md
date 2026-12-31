# Verification

Comprobado el 2026-12-31 en Windows 11 con Rust 1.100.1 y git 2.56.1. Las pruebas citadas se ejecutaron con `cargo test --workspace --all-features`, junto con las demás compuertas: `fmt`, `clippy`, `doc` y `deny`, todas con código 0.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| pack-format / Lectura de servidores | `reads_http_server_with_header`, `rejects_two_transports`, `rejects_pack_root`, `rejects_url_without_http_scheme`, `errors_never_carry_the_text_of_the_file`, `warns_about_plain_http_to_other_host` | Pasan las 6 |
| resource-validation / Sin secretos | `rejects_literal_secret_without_showing_it`, `accepts_sensitive_name_with_variable`, `accepts_ordinary_literal` | Pasan las 3 |
| resource-validation / Referencias a servidores | `resolves_server_in_other_pack`, `locates_unresolved_server` | Pasan las 2 |
| shared-json / Claves de objeto | `json_key_rows`, `keys_of_a_file_that_cannot_be_used`, `rows_13_and_14_apply_to_keys_that_nobody_wants`, `keys_round_trip_preserves_bytes` | Pasan las 4 |
| shared-json / Claves de objeto | `team_server_is_untouched`, `reports_key_conflict`, `teammate_clone_adopts_committed_server` | Pasan las 3 |
| claude-output / Servidor MCP | `renders_http_server`, `renders_project_dir`, `rejects_literal_placeholder`, `grants_show_url_and_command` | Pasan las 4 |
| NFR-3, NFR-4 | `team_server_is_untouched`, `recovers_from_every_checkpoint`, `json_key_rows` | Pasan las 3 |
| NFR-6 | `grants_show_url_and_command`, `a_helper_is_a_command`, `a_new_address_asks_again` | Pasan las 3 |
| NFR-14 | `sentinel_value_never_appears` | Pasa |
| `docs/specs/pack.md`, ejemplos de MCP y de agent completo | `documented_servers_and_agent_parse` | Pasa |
| `docs/architecture/target-claude.md`, `.mcp.json` | `documented_server_matches` | Pasa |
| Secreto literal con `--json`, texto y `-vv` | `a_literal_secret_is_never_shown` | Pasa |
| `.mcp.json` commiteado con un servidor nuevo | `teammate_clone_adopts_committed_server` | Pasa |

## Review

- Agente `acceptance-evaluator`, con el binario: los 15 escenarios.
- Revisado con `hooks-in-shared-json`: mismos hallazgos y correcciones.
- Mutaciones: 27. Sobrevivieron cinco, y las cinco tienen ya su prueba.

## Pending

- Que Claude Code arranque los servidores instalados: gasta uso de la cuenta del usuario.
- `check.yml` no se ha ejecutado, porque no hay repositorio en GitHub: Linux y macOS están sin probar. La tarea de las compuertas y la de esta verificación se marcan cuando termine en verde.
