# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| project-setup / Crear el manifiesto | e2e | `hydor-cli/tests/setup.rs`: `init_creates_valid_manifest`, `init_never_overwrites` |
| project-setup / Añadir una fuente | unit | `hydor-fs/src/manifest_edit.rs`: `adds_source_keeping_comments`, `creates_sources_table`, `appends_to_every_form_of_table` |
| project-setup / Añadir una fuente | e2e | `hydor-cli/tests/setup.rs`: `adds_local_pack`, `adds_git_pack`, `requires_git_reference`, `invalid_pack_changes_nothing`, `rejects_duplicate_name` |
| project-manifest / Capas personales | unit | `hydor-core/src/manifest/layers.rs`: `local_wins_over_project_and_user`, `keeps_location_of_each_layer` |
| project-manifest / Capas personales | e2e | `hydor-cli/tests/setup.rs`: `profile_option_wins_over_layers`, `personal_options_change_the_output` |
| project-manifest / Límites de las capas | unit | `hydor-core/src/manifest/layers.rs`: `rejects_what_belongs_to_the_team`; `hydor-cli/tests/setup.rs`: `personal_files_are_explained_with_their_own_text` |
| Recorrido completo | e2e | `hydor-cli/tests/setup.rs`: `init_add_sync_in_empty_folder` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-1 | `personal_options_change_the_output`: la capa solo cambia lo suyo | Mismo árbol con las mismas capas |
| NFR-12 | `Diagnostic::error` no compila sin ayuda; `code_catalog` incluye los códigos nuevos | 100 % |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| Manifiesto que crea `init` | provider | `init_creates_valid_manifest` lo carga con `load_manifest` |
| `--json` de `init` y `add` | provider | `hydor-cli/tests/setup.rs`: `adds_local_pack`, `adds_git_pack` |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Argumento → manifiesto | URL con credenciales | `add_rejects_credentials_without_showing_them` |

## Doubles and fixtures

Repositorios reales en carpetas temporales, y manifiestos con comentarios, tablas en línea y sin `[sources]`.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Primer uso | Alguien que no conoce Hydor sigue «Empezar» de `README.md` en una carpeta vacía y termina con una skill en Claude Code |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
