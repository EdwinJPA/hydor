# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| ownership / todas las filas | unit | `hydor-core/src/reconcile.rs`: `row_01_creates` … `row_12_blocks` y `row_14_forgets_blocked`, una prueba por fila; `kept_artifact_keeps_whole_resource` |
| ownership / mayúsculas, archivo que pasa a carpeta y al revés, cambio de dueño | unit | `hydor-core/src/reconcile.rs`: `renames_when_only_case_changes`, `file_becomes_folder`, `folder_becomes_file`, `owner_moves_to_other_pack` |
| apply-changes / Primer sync, El pack cambia | e2e | `hydor-cli/tests/sync.rs`: `first_sync_writes_and_records`, `pack_change_updates_and_removes` |
| apply-changes / Segundo sync | e2e | `hydor-cli/tests/sync.rs`: `second_sync_touches_nothing` |
| apply-changes / Recuperación | integration | `hydor-fs/tests/recovery.rs`: `recovers_from_every_checkpoint`, `recovers_after_pack_change`, `recovers_when_the_pack_goes_back`, `edit_after_death_is_not_lost` |
| apply-changes / Fallo de una operación | integration | `hydor-fs/tests/apply.rs`: `failed_write_keeps_completed_records`, `unwritable_folder_is_an_io_error` |
| apply-changes / Un solo escritor | integration | `hydor-fs/tests/lock.rs`: `second_writer_is_rejected` |
| apply-changes / Plan esperado | e2e | `hydor-cli/tests/sync.rs`: `expect_plan_rejects_other_plan` |
| apply-changes / Árbol de referencia | e2e | `hydor-cli/tests/determinism.rs`: `generated_tree_has_expected_hash` |
| apply-changes / Estado visible | e2e | `hydor-cli/tests/status.rs`: `status_reports_every_situation` (snapshot en texto y JSON) |
| ownership / Conflicto, Adopción, Ediciones | e2e | `hydor-cli/tests/ownership.rs`: `conflict_changes_nothing`, `lost_state_is_adopted`, `undesired_adopted_file_is_kept`, `edited_file_blocks_update`, `undesired_edited_file_is_kept`, `deleted_file_is_restored` |
| ownership / Cambios durante la ejecución | integration | `hydor-fs/tests/apply.rs`: `edit_after_plan_is_preserved` |
| ownership / Dentro del proyecto | integration | `hydor-fs/tests/apply.rs`: `never_writes_through_symlink`; `hydor-cli/tests/ownership.rs`: `forbidden_files_are_untouched` |
| ownership / State no fiable | e2e | `hydor-cli/tests/ownership.rs`: `forged_state_is_rejected`, `forged_journal_is_rejected`, `invalid_state_is_not_overwritten` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-1 | `generated_tree_has_expected_hash` | El mismo valor en los tres sistemas |
| NFR-2 | `second_sync_touches_nothing` | 0 operaciones y 0 fechas nuevas |
| NFR-4 | `edit_after_plan_is_preserved`, filas 3 y 7 | 0 bytes perdidos |
| NFR-5 | `recovers_from_every_checkpoint`, que recorre todos los puntos hasta terminar | 100 % |
| NFR-7 | `never_writes_through_symlink` | 0 escrituras fuera |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| State | provider | `hydor-core/src/state.rs`: `state_round_trips`; el ejemplo completo de la spec, en `git-visibility`, cuando existan todas sus secciones |
| Lock | provider | `hydor-core/src/lock.rs`: `reads_what_it_writes`; el ejemplo de la spec, en `git-sources-and-lock` |
| `--json` de `sync` y `status` | provider | `hydor-cli/tests/json.rs`: `pack_change_updates_and_removes` y los snapshots de `status` |

## Migration tests

N/A: primera versión. `rejects_text_that_is_not_a_state` comprueba el rechazo de una posterior.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Repositorio → Hydor | State con `CLAUDE.md`, `../x` y `src/main.rs`, en registros, temporales y bloques | `forged_state_is_rejected`, `forged_journal_is_rejected` |
| Proyecto → disco | `.claude` y `.claude/skills` enlazados, también creados tras el plan | `never_writes_through_symlink` |

## Doubles and fixtures

- `dead_after(n)`: proyecto cuyo `sync` murió tras n pasos.
- `tests/fixtures/packs/reference/`: pack con `CRLF`, binario, Unicode y carpetas anidadas.
- Los symlinks en Windows necesitan modo desarrollador: esas pruebas fallan con un mensaje claro si no se pueden crear, y los runners de GitHub lo permiten.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Primer sync | `hydor sync`, abrir Claude Code en el proyecto y ver la skill en `/` |
| Recuperación | Matar `hydor sync` a mitad con un pack grande y repetirlo |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
