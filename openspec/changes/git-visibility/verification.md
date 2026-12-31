# Verification

Comprobado el 2026-12-31 en Windows 11 con Rust 1.100.1 y git 2.56.1. Las pruebas citadas se ejecutaron con `cargo test --workspace --all-features`, junto con las demás compuertas: `fmt`, `clippy`, `doc` y `deny`, todas con código 0.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| git-visibility / Ocultar lo generado | `status_is_clean_after_sync`, `a_shared_list_is_not_hidden`, `subfolder_project_is_hidden`, `a_submodule_uses_its_own_repository` | Pasan las 4 |
| git-visibility / Bloque propio | `row_b1_appends`, `row_b6_removes`, `removing_keeps_what_the_user_added` | Pasan las 3 |
| git-visibility / Bloque propio | `user_line_inside_block_survives`, `lines_of_hydor_never_pass_for_lines_of_the_user`, `a_block_without_state_is_still_of_hydor`, `a_moved_project_is_warned_about_its_old_block`, `broken_block_stops_sync`, `both_files_go_back_to_what_they_were` | Pasan las 6 |
| git-visibility / Worktrees independientes | `a_new_worktree_works_as_it_is`, `many_worktrees_share_the_file` | Pasan las 2 |
| git-visibility / Llevar lo generado | `a_new_worktree_works_as_it_is` | Pasa |
| git-visibility / Sin git | `works_without_git` | Pasa |
| NFR-3 | `both_files_go_back_to_what_they_were` | Pasa |
| NFR-4 | `user_line_inside_block_survives` | Pasa |
| NFR-5 | `recovers_from_every_checkpoint`, `recovers_from_two_deaths` | Pasan las 2 |
| NFR-7 | `rejects_fake_git_dir`, `a_linked_folder_is_not_used`, `links_are_not_followed` | Pasan las 3 |
| Reglas de ignorado de git | `patterns_match_git` | Pasa |
| `.git` que apunta a una carpeta cualquiera | `rejects_fake_git_dir` | Pasa |

## Review

- Agente `revisor-arquitectura`: 3.000 ejecuciones al azar en tres worktrees, 784 con el proceso matado, sin perder ni una línea del usuario. Dos importantes, sobre líneas de Hydor que quedaban sin dueño, y cinco menores. Corregidos.
- Agente `security-auditor`: sin hallazgos nuevos en las escrituras fuera del proyecto.
- Mutaciones: 26. Sobrevivieron doce, y las doce tienen ya su prueba.

## Pending

- Tarea 1.1 y escenario «Worktree nuevo» con Claude Code: EXP-1 necesita el permiso del usuario. La prueba copia lo que, según su documentación, copiaría Claude Code.
- `check.yml` no se ha ejecutado, porque no hay repositorio en GitHub: Linux y macOS están sin probar. La tarea de las compuertas y la de esta verificación se marcan cuando termine en verde.
