# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| ownership / Limpiar lo generado | e2e | `hydor-cli/tests/clean.rs`: `clean_restores_original_tree`, `clean_without_state_is_a_no_op` |
| ownership / Conservar al limpiar | e2e | `hydor-cli/tests/clean.rs`: `clean_keeps_edited_file_and_record`, `clean_keeps_adopted_file`, `clean_needs_neither_manifest_nor_packs` |
| ownership / Forzar | unit | `hydor-core/src/reconcile.rs`: `forced_row_03`, `forced_row_07`, `forced_row_10`, `sync_force_keeps_adopted`, `force_never_lifts_blocked_paths_or_other_case`, `clean_keeps_the_record_of_what_it_keeps`, `clean_force_deletes_everything_it_can` |
| ownership / Forzar un destino | e2e | `hydor-cli/tests/force.rs`: `forces_named_conflict`, `force_only_replaces_what_hydor_manages`, `rejects_unknown_destination` |
| plan-preview / Diferencias | e2e | `hydor-cli/tests/diff.rs`: `shows_changed_lines` (snapshot, con un binario), `json_diff_has_before_and_after`, `without_diff_there_is_no_content` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-3 | `clean_restores_original_tree`, con archivos, carpetas vacías y permisos | Árbol idéntico |
| NFR-4 | `hydor-core/tests/ownership.rs`: `foreign_content_survives`, propiedad con secuencias al azar de ediciones, borrados, `sync`, `clean` y pérdida del state sobre un disco simulado | 0 cambios ajenos en 1.000 casos |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| `--json` de `clean` | provider | `hydor-cli/tests/clean.rs`: `clean_reports_operations`, `clean_keeps_edited_file_and_record` |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Usuario → proyecto | `--force=../x` y `--force=CLAUDE.md` | `rejects_unknown_destination` |

## Doubles and fixtures

Generador de `proptest`: seis rutas que chocan entre sí, dos recursos y secuencias de hasta 13 pasos. El disco simulado permite 1.000 casos en menos de un segundo; con disco real, las pruebas de `hydor-fs` y `hydor-cli`.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Deshacer | En una copia de un proyecto real con git: `hydor sync`, `hydor clean`, y `git status` solo muestra `hydor.toml` y `hydor.lock` |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
