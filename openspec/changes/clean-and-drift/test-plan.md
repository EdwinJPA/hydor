# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| ownership / Limpiar lo generado | e2e | `hydor-cli/tests/clean.rs`: `clean_restores_original_tree`, `clean_without_state_is_a_no_op` |
| ownership / Conservar al limpiar | e2e | `hydor-cli/tests/clean.rs`: `clean_keeps_edited_file_and_record`, `clean_keeps_adopted_file`, `forced_clean_after_keep_removes_everything` |
| ownership / Forzar | unit | `hydor-core/src/reconcile.rs`: `forced_row_03`, `forced_row_07`, `forced_row_10`, `clean_force_lifts_row_11`, `sync_force_keeps_adopted`, `row_12_ignores_force`, `row_14_ignores_force`, `force_managed_keeps_conflict` |
| ownership / Forzar un destino | e2e | `hydor-cli/tests/force.rs`: `forces_named_conflict`, `rejects_unknown_destination` |
| plan-preview / Diferencias | e2e | `hydor-cli/tests/diff.rs`: `shows_changed_lines` (snapshot), `describes_binary_change`, `json_diff_has_before_and_after` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-3 | `clean_restores_original_tree`, con archivos, carpetas vacías y permisos | Árbol idéntico |
| NFR-4 | `foreign_content_survives`, propiedad con proyectos, states y secuencias de comandos al azar | 0 cambios ajenos en 1.000 casos |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| `--json` de `clean` | provider | `hydor-cli/tests/json.rs`: `clean_matches_documented_shape` |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Usuario → proyecto | `--force=../x` y `--force=CLAUDE.md` | `rejects_unknown_destination` |

## Doubles and fixtures

Generador de `proptest`: hasta 8 archivos del usuario, un pack de hasta 4 skills y secuencias de `sync`, `clean`, edición y borrado.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Deshacer | En una copia de un proyecto real con git: `hydor sync`, `hydor clean`, y `git status` solo muestra `hydor.toml` y `hydor.lock` |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
