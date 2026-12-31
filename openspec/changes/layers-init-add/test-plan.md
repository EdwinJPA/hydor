# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| project-setup / Crear el manifiesto | e2e | `hydor-cli/tests/init.rs`: `init_creates_valid_manifest`, `init_never_overwrites` |
| project-setup / Añadir una fuente | unit | `hydor-fs/src/manifest_edit.rs`: `adds_source_keeping_comments`, `creates_sources_table`, `appends_to_inline_table` |
| project-setup / Añadir una fuente | e2e | `hydor-cli/tests/add.rs`: `adds_local_pack`, `adds_git_pack`, `requires_git_reference`, `invalid_pack_changes_nothing`, `rejects_duplicate_name` |
| project-manifest / Capas personales | unit | `hydor-core/src/manifest/layers.rs`: `local_wins_over_project_and_user`, `keeps_location_of_each_layer` |
| project-manifest / Capas personales | e2e | `hydor-cli/tests/layers.rs`: `profile_option_wins_over_layers` |
| project-manifest / Límites de las capas | unit | `hydor-core/src/manifest/layers.rs`: `rejects_sources_in_local_layer`, `rejects_profiles_in_user_layer` |
| Recorrido completo | e2e | `hydor-cli/tests/first_use.rs`: `init_add_sync_in_empty_folder` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-1 | `same_layers_same_output` | Mismo árbol |
| NFR-12 | `every_error_has_help` incluye los códigos nuevos | 100 % |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| Manifiesto que crea `init` | provider | `init_creates_valid_manifest` lo carga con `load_manifest` |
| `--json` de `init` y `add` | provider | `hydor-cli/tests/json.rs`: `init_and_add_match_documented_shape` |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Argumento → manifiesto | URL con credenciales | `add_rejects_credentials_without_showing_them` |

## Doubles and fixtures

`TestRepo`, y manifiestos con comentarios, tablas en línea y sin `[sources]`.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Primer uso | Alguien que no conoce Hydor sigue «Empezar» de `README.md` en una carpeta vacía y termina con una skill en Claude Code |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
