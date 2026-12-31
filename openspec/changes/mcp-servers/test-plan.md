# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| pack-format / Lectura de servidores | unit | `hydor-core/src/pack/mcp.rs`: `reads_http_server_with_header`, `rejects_two_transports`, `rejects_pack_root`, `rejects_url_without_http_scheme`, `warns_about_plain_http_to_other_host` |
| resource-validation / Sin secretos | unit | `hydor-core/src/select/validate.rs`: `rejects_literal_secret_without_showing_it`, `accepts_sensitive_name_with_variable`, `accepts_ordinary_literal` |
| resource-validation / Referencias a servidores | unit | `hydor-core/src/select/link.rs`: `resolves_server_in_other_pack`, `locates_unresolved_server` |
| shared-json / Claves de objeto | unit | `hydor-core/src/reconcile.rs`: filas 1 a 14 con claves, como tabla `json_key_rows`; `hydor-fs/src/json_edit.rs`: `round_trip_preserves_bytes` con claves |
| shared-json / Claves de objeto | e2e | `hydor-cli/tests/mcp.rs`: `team_server_is_untouched`, `reports_key_conflict`, `teammate_clone_adopts_committed_server` |
| claude-output / Servidor MCP | unit | `hydor-target-claude/src/mcp.rs`: `renders_http_server`, `renders_project_dir`, `rejects_literal_placeholder`, `grants_show_url_and_command` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-3, NFR-4 | `foreign_content_survives` y `clean_restores_original_tree` con `.mcp.json` | 0 diferencias |
| NFR-6 | `every_grant_kind_requires_approval` gana los servidores | 100 % |
| NFR-14 | `sentinel_value_never_appears`: una variable con un valor único, y se busca en `stdout`, `stderr`, `-vv` y todos los archivos | 0 apariciones |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| `docs/specs/pack.md`, ejemplos de MCP y de agent completo | consumer | `hydor-core/tests/docs.rs`: `documented_servers_parse`, `documented_agent_parses` |
| `docs/architecture/target-claude.md`, `.mcp.json` | provider | `hydor-target-claude/tests/docs.rs`: `documented_server_matches` |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Error → pantalla | Secreto literal con `--json`, texto y `-vv` | `rejects_literal_secret_without_showing_it` |
| Repositorio → máquina | `.mcp.json` commiteado con un servidor nuevo | `teammate_clone_adopts_committed_server` comprueba que pide aprobación |

## Doubles and fixtures

`tests/fixtures/packs/mcp/`, con un servidor stdio y otro HTTP.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Servidor activo | Tras `hydor sync`, `/mcp` en Claude Code muestra el servidor y pide su propia aprobación |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
