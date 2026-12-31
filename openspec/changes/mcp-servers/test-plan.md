# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| pack-format / Lectura de servidores | unit | `hydor-core/src/pack/mcp.rs`: `reads_http_server_with_header`, `rejects_two_transports`, `rejects_pack_root`, `rejects_url_without_http_scheme`, `errors_never_carry_the_text_of_the_file`; `src/validate.rs`: `warns_about_plain_http_to_other_host` |
| resource-validation / Sin secretos | unit | `hydor-core/src/validate.rs`: `rejects_literal_secret_without_showing_it`, `accepts_sensitive_name_with_variable`, `accepts_ordinary_literal` |
| resource-validation / Referencias a servidores | unit | `hydor-core/src/select.rs`: `resolves_server_in_other_pack`, `locates_unresolved_server` |
| shared-json / Claves de objeto | unit | `hydor-core/src/reconcile.rs`: filas 1 a 11 con claves, como tabla `json_key_rows`, y 12 a 14 en `keys_of_a_file_that_cannot_be_used` y `rows_13_and_14_apply_to_keys_that_nobody_wants`; `hydor-fs/src/json_edit.rs`: `keys_round_trip_preserves_bytes` |
| shared-json / Claves de objeto | e2e | `hydor-cli/tests/mcp.rs`: `team_server_is_untouched`, `reports_key_conflict`, `teammate_clone_adopts_committed_server` |
| claude-output / Servidor MCP | unit | `hydor-target-claude/src/mcp.rs`: `renders_http_server`, `renders_project_dir`, `rejects_literal_placeholder`, `grants_show_url_and_command` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-3, NFR-4 | `team_server_is_untouched`, `recovers_from_every_checkpoint` con claves, y `json_key_rows` | 0 diferencias |
| NFR-6 | `grants_show_url_and_command`, `a_helper_is_a_command` y `a_new_address_asks_again` | 100 % |
| NFR-14 | `sentinel_value_never_appears`: una variable con un valor único, y se busca en `stdout`, `stderr`, `-vv` y todos los archivos | 0 apariciones |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| `docs/specs/pack.md`, ejemplos de MCP y de agent completo | consumer | `hydor-core/tests/docs.rs`: `documented_servers_and_agent_parse` |
| `docs/architecture/target-claude.md`, `.mcp.json` | provider | `hydor-target-claude/tests/docs.rs`: `documented_server_matches` |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Error → pantalla | Secreto literal con `--json`, texto y `-vv` | `a_literal_secret_is_never_shown` |
| Repositorio → máquina | `.mcp.json` commiteado con un servidor nuevo | `teammate_clone_adopts_committed_server` comprueba que pide aprobación |

## Doubles and fixtures

El pack `reference` tiene un servidor stdio y otro HTTP.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Servidor activo | Tras `hydor sync`, `/mcp` en Claude Code muestra el servidor y pide su propia aprobación |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
