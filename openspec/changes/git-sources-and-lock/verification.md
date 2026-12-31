# Verification

Comprobado el 2026-12-31 en Windows 11 con Rust 1.100.1 y git 2.56.1. Las pruebas citadas se ejecutaron con `cargo test --workspace --all-features`, junto con las demás compuertas: `fmt`, `clippy`, `doc` y `deny`, todas con código 0.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| source-resolution / Fijar la versión | `moved_tag_keeps_locked_commit`, `branch_stays_locked`, `sync_fixes_the_version`, `changed_tag_resolves_only_that_source` | Pasan las 4 |
| source-resolution / Actualizar a propósito | `update_changes_only_named_entry`, `update_forgets_sources_that_are_gone`, `a_commit_has_no_updates`, `rejects_unknown_pack` | Pasan las 4 |
| source-resolution / Contenido verificado | `rebuilds_altered_tree`, `rejects_altered_lock_hash` | Pasan las 2 |
| source-resolution / Mismos bytes | `attributes_and_autocrlf_do_not_change_hash` | Pasa |
| source-resolution / Fuentes no confiables | `rejects_symlink_entry`, `rejects_submodule_entry`, `rejects_lfs_pointer`, `rejects_dangerous_urls` | Pasan las 4 |
| source-resolution / Fuentes no confiables | `the_folder_of_the_user_configures_nothing`, `stops_reading_a_tree_that_never_ends`, `a_git_that_does_not_finish_is_stopped`, `the_configuration_cannot_choose_an_unencrypted_transport` | Pasan las 4 |
| source-resolution / Contenido verificado | `a_lock_cannot_mix_two_versions`, `a_damaged_repository_is_downloaded_again` | Pasan las 2 |
| source-resolution / Fallos comprensibles | `reports_missing_commit`, `reports_what_fails` | Pasan las 2 |
| source-resolution / Sin conexión | `cached_plan_runs_no_git` | Pasa |
| project-manifest / Fuentes git | `rejects_two_references`, `hides_credentials_in_error`, `accepts_encrypted_and_local_addresses`, `rejects_secrets_in_the_address` | Pasan las 4 |
| NFR-1 | `attributes_and_autocrlf_do_not_change_hash`, `reads_the_same_bytes_as_a_folder` | Pasan las 2 |
| NFR-14 | `git_only_receives_manifest_urls` | Pasa |
| Ejemplo completo de `docs/specs/manifest.md` | `documented_manifest_parses` | Pasa |
| Ejemplo de `hydor.lock` | `documented_lock_round_trips` | Pasa |
| `--json` de `update` | `update_changes_only_named_entry` | Pasa |
| `ext::`, `-u`, `--upload-pack=`, `http://`, salto de línea en la URL | `rejects_dangerous_urls` | Pasa |
| Error de autenticación con credenciales en la salida | `redacts_credentials_from_git_output` | Pasa |
| NFR-8 | `perf_plan`, en release: 200 recursos desde git, dentro de un repositorio | Mediana entre 110 y 195 ms; el límite es 500 |

## Review

- Agente `security-auditor`: un crítico, dos altas, cinco medias y dos bajas. El crítico: `plan`, dentro de un proyecto clonado con forma de repositorio, ejecutaba comandos de su configuración. Los diez, corregidos con su prueba.
- Segunda auditoría, sobre las correcciones: no pudo repetir ninguno.
- Agente `revisor-arquitectura`: dos importantes, un repositorio dañado en la caché que no se recuperaba y `status --check-updates` con un `rev` abreviado, y dos menores. Corregidos.
- Mutaciones: 31 y 25, compartidas con `profile-selection` y con las correcciones de los cambios anteriores. Sobrevivieron nueve: ocho tienen ya su prueba y la otra es una defensa repetida, porque git recibe a la vez la carpeta de trabajo y `--git-dir`.

## Pending

- Servidores `https` y `ssh` reales: las pruebas no usan red.
- `check.yml` no se ha ejecutado, porque no hay repositorio en GitHub: Linux y macOS están sin probar. La tarea de las compuertas y la de esta verificación se marcan cuando termine en verde.
