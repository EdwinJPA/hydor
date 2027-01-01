# Verification

Comprobado el 2026-12-31 en Windows 11 con Rust 1.100.1 y git 2.56.1. Las pruebas citadas se ejecutaron con `cargo test --workspace --all-features`, junto con las demás compuertas: `fmt`, `clippy`, `doc` y `deny`, todas con código 0.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| project-setup / Crear el manifiesto | `init_creates_valid_manifest`, `init_never_overwrites` | Pasan las 2 |
| project-setup / Añadir una fuente | `adds_source_keeping_comments`, `creates_sources_table`, `appends_to_every_form_of_table` | Pasan las 3 |
| project-setup / Añadir una fuente | `adds_local_pack`, `adds_git_pack`, `requires_git_reference`, `invalid_pack_changes_nothing`, `rejects_duplicate_name` | Pasan las 5 |
| project-manifest / Capas personales | `local_wins_over_project_and_user`, `keeps_location_of_each_layer` | Pasan las 2 |
| project-manifest / Capas personales | `profile_option_wins_over_layers`, `personal_options_change_the_output` | Pasan las 2 |
| project-manifest / Límites de las capas | `rejects_what_belongs_to_the_team`, `personal_files_are_explained_with_their_own_text` | Pasan las 2 |
| Recorrido completo | `init_add_sync_in_empty_folder` | Pasa |
| NFR-1 | `personal_options_change_the_output` | Pasa |
| NFR-12 | `code_catalog` | Pasa |
| Manifiesto que crea `init` | `init_creates_valid_manifest` | Pasa |
| `--json` de `init` y `add` | `adds_local_pack`, `adds_git_pack` | Pasan las 2 |
| URL con credenciales | `add_rejects_credentials_without_showing_them` | Pasa |
| Primer uso | Los pasos de «Empezar» de `README.md`, a mano, en una carpeta vacía | Todos con código 0; tras `clean` solo quedan `hydor.toml` y `hydor.lock` |
| Proyecto detrás de un enlace, como `/var` en macOS | `a_folder_is_found_when_the_project_is_behind_a_link` | Falla sin la corrección y pasa con ella |

## Review

- Agente `acceptance-evaluator`, con el binario: los 13 escenarios. De sus mejoras de uso se aplicaron todas: guía de `README.md`, ayuda de conflictos, de rutas y de JSON vacío, y qué se muestra al responder que no.
- Agente `security-auditor`: uno leve, un `hydor.local.toml` commiteado que se aplica sin avisar. Aceptado en `docs/architecture/risks.md`: quien puede commitearlo también puede cambiar `hydor.toml`.
- Las pruebas detectaron, antes de la revisión, que el error de `--name` mostraba un token de la URL. Corregido.
- Mutaciones: 10. Sobrevivieron tres: dos tienen ya su prueba y la otra es equivalente.

## Continuous integration

`check.yml` termina en verde en Ubuntu 24.04, Windows Server 2025 y macOS 26 con el commit `b13d49b` (ejecución 53057819898). En macOS falló `a_folder_is_relative_to_the_manifest`, con el proyecto detrás de un enlace. Corregido en `b13d49b`.
