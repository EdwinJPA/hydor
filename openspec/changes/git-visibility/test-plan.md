# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| git-visibility / Ocultar lo generado | e2e | `hydor-cli/tests/git_visibility.rs`: `status_is_clean_after_sync`, `a_shared_list_is_not_hidden`, `subfolder_project_is_hidden`, `a_submodule_uses_its_own_repository` |
| git-visibility / Bloque propio | unit | `hydor-core/src/blocks.rs`: `row_b1_appends` … `row_b6_removes`, `removing_keeps_what_the_user_added` |
| git-visibility / Bloque propio | e2e | `hydor-cli/tests/git_visibility.rs`: `user_line_inside_block_survives`, `lines_of_hydor_never_pass_for_lines_of_the_user`, `a_block_without_state_is_still_of_hydor`, `a_moved_project_is_warned_about_its_old_block`, `broken_block_stops_sync`, `both_files_go_back_to_what_they_were` |
| git-visibility / Worktrees independientes | e2e | `hydor-cli/tests/git_visibility.rs`: `a_new_worktree_works_as_it_is`, `many_worktrees_share_the_file` |
| git-visibility / Llevar lo generado | integration | `hydor-cli/tests/git_visibility.rs`: `a_new_worktree_works_as_it_is`, que copia al worktree lo que git ignora y lista `.worktreeinclude`, y comprueba `plan` |
| git-visibility / Sin git | e2e | `hydor-cli/tests/git_visibility.rs`: `works_without_git` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-3 | `both_files_go_back_to_what_they_were`, existentes y creados | Idéntico |
| NFR-4 | `user_line_inside_block_survives` y las filas B4 y B6 | 0 líneas perdidas |
| NFR-5 | `recovers_from_every_checkpoint` y `recovers_from_two_deaths`, en un repositorio | 100 % |
| NFR-7 | `rejects_fake_git_dir`, `a_linked_folder_is_not_used` y `links_are_not_followed` | 0 escrituras fuera |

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

Repositorios reales en carpetas temporales, con worktrees y submódulos.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Worktree real | `claude --worktree` en un proyecto sincronizado: las skills están y `hydor plan` no muestra cambios |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
