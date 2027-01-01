# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| execution-trust / Aprobación previa | e2e | `hydor-cli/tests/trust.rs`: `missing_approval_writes_nothing`, `json_never_prompts`; `hydor-cli/src/ui/trust.rs`: `empty_answer_means_no`, con entrada simulada; `hydor-cli/src/app/sync.rs`: `one_no_stops_everything`, `every_yes_applies`, `a_change_while_asking_is_respected` |
| execution-trust / Responder por adelantado | e2e | `hydor-cli/tests/trust.rs`: `approve_covers_only_named_resource`, `rejects_unknown_resource_id`, `yes_approves_all` |
| execution-trust / Ligada al contenido | e2e | `hydor-cli/tests/trust.rs`: `asset_change_asks_again`, `approved_resource_does_not_ask_twice`, `unrelated_change_does_not_ask` |
| execution-trust / Fuera del proyecto | e2e | `hydor-cli/tests/trust.rs`: `approvals_inside_project_are_ignored`, `failed_sync_stores_no_approval`, `unwanted_approvals_are_forgotten`, `clean_forgets_approvals_unless_it_keeps_something`, `invalid_approvals_are_not_overwritten`, `a_relative_data_folder_is_rejected` |
| execution-trust / Ya presente en disco | e2e | `hydor-cli/tests/trust.rs`: `present_but_unapproved_is_reported` |
| execution-trust / Lo desconocido pregunta | unit | `hydor-target-claude/src/extensions.rs`: `unknown_field_needs_trust`, `other_tools_need_trust` |
| execution-trust / Nada de otro recurso | unit | `hydor-target-claude/src/foreign.rs`: `rejects_script_of_other_skill`, `rejects_parent_components`, `accepts_own_files`; `src/lib.rs`: `rejects_commands_of_other_resources` |
| claude-output / Recursos que piden permisos | unit | `hydor-target-claude/src/extensions.rs`: `hooks_grant_one_entry_per_command`, `every_sensitive_field_grants`, `read_only_tools_are_harmless`; `src/skill.rs`: `embedded_command_needs_trust`; `src/agent.rs`: `other_modes_need_trust` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-6 | `every_grant_kind_requires_approval`, tabla con todos los campos conocidos de skills, commands y agents | 100 % de los no exentos |
| NFR-6 | `any_byte_invalidates_approval`, propiedad sobre contenido, ruta y bit ejecutable | 100 % en 1.000 casos |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| Archivo de aprobaciones | provider | `hydor-core/tests/docs.rs`: `documented_approvals_round_trip` |
| `trust` en `--json` | provider | `hydor-cli/tests/json.rs`: `trust_matches_documented_shape` |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Proyecto → aprobaciones | State y archivo falsificados | `approvals_inside_project_are_ignored` |
| Pack → terminal | Comando con retroceso y `ESC` | `prompt_shows_control_characters` |

## Doubles and fixtures

- Una función en lugar de la pregunta, para `app::sync`.
- `every_grant_kind_requires_approval` crea en una carpeta temporal una skill, un command y un agent por cada tipo de concesión.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Pregunta legible | `hydor sync` con el pack `grants` en una terminal real: se entiende qué ejecutaría cada recurso |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
