# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| project-manifest / Proyecto con manifiesto, Sin manifiesto | e2e | `hydor-cli/tests/plan.rs`: `uses_manifest_from_project_option`, `reports_missing_manifest` |
| project-manifest / Clave mal escrita, Versión futura, Target desconocido, Lista vacía o repetida | unit | `hydor-core/src/manifest.rs`: `rejects_unknown_key_with_location`, `rejects_future_version`, `rejects_unknown_target`, `rejects_empty_and_duplicate_targets` |
| project-manifest / Opción de target desconocida | unit | `hydor-target-claude/src/lib.rs`: `rejects_unknown_option_with_location` |
| pack-format / Lectura de skills | unit | `hydor-core/src/pack.rs`: `reads_skill_with_assets`, `rejects_folder_without_skill_file`, `rejects_name_mismatch` |
| pack-format / Campos obligatorios y estrictos | unit | `hydor-core/src/pack.rs`: `rejects_missing_description`, `locates_yaml_error_in_file`, `collects_errors_from_every_skill`, `collects_every_error_of_a_skill` |
| pack-format / Normalización | unit | `hydor-core/src/pack.rs`: `crlf_and_lf_packs_have_same_hash`, `keeps_binary_assets` |
| pack-format / Rutas seguras | integration | `hydor-source/tests/path.rs`: `rejects_symlink`; `hydor-core/src/pack.rs`: `rejects_reserved_names` |
| pack-format / Límites de tamaño | integration | `hydor-source/tests/path.rs`: `rejects_file_over_limit`, `accepts_file_at_limit`, `ignores_foreign_folders` |
| claude-output / Skill en Claude Code, Frontmatter determinista | unit | `hydor-target-claude/src/skill.rs`: `renders_skill`, `renders_invocation_flags_and_extensions_in_order`; `src/extensions.rs`: `rejects_typed_field_in_extensions`, `rejects_keys_that_could_inject_fields` |
| claude-output / Descripción con caracteres especiales | property | `hydor-target-claude/src/frontmatter.rs`: `frontmatter_round_trips_any_text`, `a_value_never_closes_the_frontmatter` |
| claude-output / Recursos que piden permisos | unit | `hydor-target-claude/src/extensions.rs`: `hooks_need_trust`, `read_only_tools_are_harmless`, `other_tools_need_trust`, `unknown_field_needs_trust`; `src/embedded.rs`: `finds_inline_commands`, `finds_command_blocks`, `ignores_plain_text`; `src/skill.rs`: `embedded_command_needs_trust` |
| claude-output / Destinos sin colisión | unit | `hydor-core/src/target.rs`: `rejects_destinations_that_differ_in_case`, `rejects_folders_that_differ_in_case`, `rejects_file_that_is_also_a_folder` |
| plan-preview / Vista previa | e2e | `hydor-cli/tests/plan.rs`: `plans_first_skill` (snapshot en texto y JSON), `reports_conflict_with_exit_code_three` |
| plan-preview / Sin escrituras | e2e | `hydor-cli/tests/plan.rs`: `plan_leaves_project_untouched` |
| plan-preview / Comprobación | e2e | `hydor-cli/tests/plan.rs`: `has_changes` en `reconcile.rs`; el recorrido completo necesita `hydor.lock` y está en `sync-and-state` |
| machine-output / Un solo documento | e2e | `hydor-cli/tests/json.rs`: `wraps_plan_in_envelope`, `wraps_manifest_error`, `wraps_usage_error` |
| machine-output / Diagnósticos estables | contract | `hydor-cli/tests/codes.rs`: `code_catalog` (snapshot) |
| machine-output / Texto sin color, Texto de terceros | e2e | `hydor-cli/tests/plan.rs`: `redirected_output_has_no_escapes`, `escapes_control_characters_from_packs` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-1 | Mismo snapshot en los tres sistemas | 0 diferencias |
| NFR-7 | `hydor-core/tests/rel_path.rs`: `rel_path_never_escapes`, propiedad con rutas arbitrarias | 0 rutas fuera de la raíz en 1.000 casos |
| NFR-9 | Pruebas de límites | Error antes de cargar |
| NFR-11 | `hydor-cli/tests/fake_target.rs`: `second_target_needs_no_core_change` | Compila y planea con opciones y códigos propios |
| NFR-12 | `Diagnostic::error` exige la ayuda al construirlo; `explains_errors_in_spanish` | 100 % |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| `docs/specs/pack.md`, ejemplo de skill | consumer | `hydor-core/tests/docs.rs`: `documented_skill_parses` |
| `docs/specs/schemas/plan.example.json` | provider | `hydor-cli/tests/json.rs`: `plan_matches_documented_shape`, que compara claves y tipos |

El ejemplo completo del manifiesto se comprueba en `git-sources-and-lock`, cuando existan todos sus campos.

## Migration tests

N/A: sin datos guardados.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Pack → lector | Symlink, `..`, `C:\x`, `a:b`, `NUL`, punto final | `rejects_symlink`, `rejects_unsafe_paths` |
| Pack → memoria | Alias de YAML expansivos, anidamiento, TOML enorme o con muchas claves | `rejects_alias_bomb`, `explains_errors_in_spanish`, `large_documents_are_rejected_before_reading_them`, `positions_of_many_keys_are_found_quickly` |
| Pack → terminal | `ESC` en nombre de asset y descripción | `escapes_control_characters_from_packs` |

## Doubles and fixtures

- `tests/fixtures/packs/first-skill/`: pack con la skill `review` y un asset.
- `tests/fixtures/projects/first-skill/`: su `hydor.toml`.
- Los casos con symlinks, `CRLF` y tamaños se crean en una carpeta temporal.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Vista previa | `hydor plan --project tests/fixtures/projects/first-skill` muestra la skill y no escribe nada |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
