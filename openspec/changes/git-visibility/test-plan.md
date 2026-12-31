# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| git-visibility / Ocultar lo generado | e2e | `hydor-cli/tests/git_visibility.rs`: `status_is_clean_after_sync`, `shared_file_stays_visible`, `subfolder_project_is_hidden` |
| git-visibility / Bloque propio | unit | `hydor-fs/src/managed_block.rs`: `row_b1_appends` … `row_b6_removes`, `round_trip_preserves_file` |
| git-visibility / Bloque propio | e2e | `hydor-cli/tests/git_visibility.rs`: `user_line_inside_block_survives`, `broken_block_stops_sync` |
| git-visibility / Worktrees independientes | e2e | `hydor-cli/tests/git_visibility.rs`: `worktrees_keep_their_own_block` |
| git-visibility / Llevar lo generado | integration | `hydor-cli/tests/git_visibility.rs`: `listed_files_make_a_working_copy`, que copia al worktree lo que lista `.worktreeinclude` y comprueba `plan` |
| git-visibility / Sin git | e2e | `hydor-cli/tests/git_visibility.rs`: `works_without_git` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-3 | `clean_restores_original_tree` con los dos archivos, existentes y creados | Idéntico |
| NFR-4 | `foreign_content_survives` gana líneas ajenas dentro y fuera del bloque | 0 líneas perdidas |
| NFR-5 | `recovers_from_every_checkpoint` con bloques | 100 % |
| NFR-7 | `rejects_fake_git_dir` | 0 escrituras fuera |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| Reglas de ignorado de git | consumer | `patterns_match_git`: compara con `git check-ignore`, con nombres con `#`, `!`, espacios y corchetes |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Repositorio → máquina | `.git` que apunta a una carpeta cualquiera | `rejects_fake_git_dir` |

## Doubles and fixtures

`TestRepo`, de `git-sources-and-lock`, con worktrees y submódulos.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Worktree real | `claude --worktree` en un proyecto sincronizado: las skills están y `hydor plan` no muestra cambios |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
