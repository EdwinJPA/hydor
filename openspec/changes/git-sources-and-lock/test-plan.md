# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| source-resolution / Fijar la versión | integration | `hydor-source/tests/resolve.rs`: `moved_tag_keeps_locked_commit`, `branch_stays_locked`; `hydor-cli/tests/git_sources.rs`: `sync_fixes_the_version`, `changed_tag_resolves_only_that_source` |
| source-resolution / Actualizar a propósito | e2e | `hydor-cli/tests/git_sources.rs`: `update_changes_only_named_entry`, `update_forgets_sources_that_are_gone`, `a_commit_has_no_updates`, `rejects_unknown_pack` |
| source-resolution / Contenido verificado | integration | `hydor-source/tests/resolve.rs`: `rebuilds_altered_tree`, `rejects_altered_lock_hash` |
| source-resolution / Mismos bytes | integration | `hydor-source/tests/git.rs`: `attributes_and_autocrlf_do_not_change_hash` |
| source-resolution / Fuentes no confiables | integration | `hydor-source/tests/git.rs`: `rejects_symlink_entry`, `rejects_submodule_entry`, `rejects_lfs_pointer`; `hydor-core/src/git.rs`: `rejects_dangerous_urls` |
| source-resolution / Fuentes no confiables | e2e | `hydor-cli/tests/git_sources.rs`: `the_folder_of_the_user_configures_nothing`; `hydor-source/tests/git.rs`: `stops_reading_a_tree_that_never_ends`, `a_git_that_does_not_finish_is_stopped`, `the_configuration_cannot_choose_an_unencrypted_transport` |
| source-resolution / Contenido verificado | integration | `hydor-source/tests/resolve.rs`: `a_lock_cannot_mix_two_versions`, `a_damaged_repository_is_downloaded_again` |
| source-resolution / Fallos comprensibles | integration | `hydor-source/tests/resolve.rs`: `reports_missing_commit`, `reports_what_fails` |
| source-resolution / Sin conexión | e2e | `hydor-cli/tests/git_sources.rs`: `cached_plan_runs_no_git`, con un `PATH` sin `git` |
| project-manifest / Fuentes git | unit | `hydor-core/src/manifest.rs`: `rejects_two_references`, `hides_credentials_in_error`; `src/git.rs`: `accepts_encrypted_and_local_addresses`, `rejects_secrets_in_the_address` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-1 | `attributes_and_autocrlf_do_not_change_hash`, y `reads_the_same_bytes_as_a_folder` | Mismo hash |
| NFR-8 | `perf_plan` en `check.yml`, Linux y Windows | Mediana < 500 ms |
| NFR-14 | `git_only_receives_manifest_urls`, sobre las órdenes que muestra `-vv` | 0 URL ajenas |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| Ejemplo completo de `docs/specs/manifest.md` | consumer | `hydor-core/tests/docs.rs`: `documented_manifest_parses` |
| Ejemplo de `hydor.lock` | provider | `hydor-core/tests/docs.rs`: `documented_lock_round_trips`, ya con fuentes git |
| `--json` de `update` | provider | `hydor-cli/tests/git_sources.rs`: `update_changes_only_named_entry` |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Manifiesto → git | `ext::`, `-u`, `--upload-pack=`, `http://`, salto de línea en la URL | `rejects_dangerous_urls` |
| git → pantalla | Error de autenticación con credenciales en la salida | `redacts_credentials_from_git_output` |

## Doubles and fixtures

- `TestRepo`: crea repositorios en una carpeta temporal con `GIT_CONFIG_GLOBAL` vacío; las URL son `file://`.
- Sin dobles: donde no debe ejecutarse git, no hay `git` en `PATH`.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Pack publicado | Con un repositorio privado real por ssh y por https: `hydor sync` usa las credenciales del sistema sin pedir nada |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
