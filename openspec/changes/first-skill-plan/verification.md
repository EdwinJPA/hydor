# Verification

Comprobado el 2026-12-31 en Windows 11 con Rust 1.100.1 y git 2.56.1. Las pruebas citadas se ejecutaron con `cargo test --workspace --all-features`, junto con las demás compuertas: `fmt`, `clippy`, `doc` y `deny`, todas con código 0.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| project-manifest / Proyecto con manifiesto, Sin manifiesto | `uses_manifest_from_project_option`, `reports_missing_manifest` | Pasan las 2 |
| project-manifest / Clave mal escrita, Versión futura, Target desconocido, Lista vacía o repetida | `rejects_unknown_key_with_location`, `rejects_future_version`, `rejects_unknown_target`, `rejects_empty_and_duplicate_targets` | Pasan las 4 |
| project-manifest / Opción de target desconocida | `rejects_unknown_option_with_location` | Pasa |
| pack-format / Lectura de skills | `reads_skill_with_assets`, `rejects_folder_without_skill_file`, `rejects_name_mismatch` | Pasan las 3 |
| pack-format / Campos obligatorios y estrictos | `rejects_missing_description`, `locates_yaml_error_in_file`, `collects_errors_from_every_skill`, `collects_every_error_of_a_skill` | Pasan las 4 |
| pack-format / Normalización | `crlf_and_lf_packs_have_same_hash`, `keeps_binary_assets` | Pasan las 2 |
| pack-format / Rutas seguras | `rejects_symlink`, `rejects_reserved_names` | Pasan las 2 |
| pack-format / Límites de tamaño | `rejects_file_over_limit`, `accepts_file_at_limit`, `ignores_foreign_folders` | Pasan las 3 |
| claude-output / Skill en Claude Code, Frontmatter determinista | `renders_skill`, `renders_invocation_flags_and_extensions_in_order`, `rejects_typed_field_in_extensions`, `rejects_keys_that_could_inject_fields` | Pasan las 4 |
| claude-output / Descripción con caracteres especiales | `frontmatter_round_trips_any_text`, `a_value_never_closes_the_frontmatter` | Pasan las 2 |
| claude-output / Recursos que piden permisos | `hooks_need_trust`, `read_only_tools_are_harmless`, `other_tools_need_trust`, `unknown_field_needs_trust`, `finds_inline_commands`, `finds_command_blocks`, `ignores_plain_text`, `embedded_command_needs_trust` | Pasan las 8 |
| claude-output / Destinos sin colisión | `rejects_destinations_that_differ_in_case`, `rejects_folders_that_differ_in_case`, `rejects_file_that_is_also_a_folder` | Pasan las 3 |
| plan-preview / Vista previa | `plans_first_skill`, `reports_conflict_with_exit_code_three` | Pasan las 2 |
| plan-preview / Sin escrituras | `plan_leaves_project_untouched` | Pasa |
| machine-output / Un solo documento | `wraps_plan_in_envelope`, `wraps_manifest_error`, `wraps_usage_error` | Pasan las 3 |
| machine-output / Diagnósticos estables | `code_catalog` | Pasa |
| machine-output / Texto sin color, Texto de terceros | `redirected_output_has_no_escapes`, `escapes_control_characters_from_packs` | Pasan las 2 |
| NFR-7 | `rel_path_never_escapes` | Pasa |
| NFR-11 | `second_target_needs_no_core_change` | Pasa |
| NFR-12 | `explains_errors_in_spanish` | Pasa |
| `docs/specs/pack.md`, ejemplo de skill | `documented_skill_parses` | Pasa |
| `docs/specs/schemas/plan.example.json` | `plan_matches_documented_shape` | Pasa |
| Symlink, `..`, `C:\x`, `a:b`, `NUL`, punto final | `rejects_symlink`, `rejects_unsafe_paths` | Pasan las 2 |
| Alias de YAML expansivos, anidamiento, TOML enorme o con muchas claves | `rejects_alias_bomb`, `explains_errors_in_spanish`, `large_documents_are_rejected_before_reading_them`, `positions_of_many_keys_are_found_quickly` | Pasan las 4 |
| `ESC` en nombre de asset y descripción | `escapes_control_characters_from_packs` | Pasa |

## Review

- Agente `acceptance-evaluator`, con el binario: 39 de 40 escenarios. El otro, «Catálogo de códigos», describe una prueba interna, `code_catalog`, que pasa.
- Agente `revisor-arquitectura`: 39 de 40 escenarios; el que falta, aplazado por el plan de pruebas a `sync-and-state`. Dos hallazgos críticos, sobre permisos y comandos incrustados que no se detectaban. Corregidos.
- Agente `security-auditor`: comparó la salida con el Claude Code instalado, aislado y sin red real. Encontró, entre otros, una skill que traía un plugin con hooks. Los 15 ataques se repitieron tras corregirlos, y ninguno pasa.

## Pending

- `check.yml` no se ha ejecutado, porque no hay repositorio en GitHub: Linux y macOS están sin probar. La tarea de las compuertas y la de esta verificación se marcan cuando termine en verde.
