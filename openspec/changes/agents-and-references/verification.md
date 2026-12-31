# Verification

Comprobado el 2026-12-31 en Windows 11 con Rust 1.100.1 y git 2.56.1. Las pruebas citadas se ejecutaron con `cargo test --workspace --all-features`, junto con las demás compuertas: `fmt`, `clippy`, `doc` y `deny`, todas con código 0.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| resource-validation / Referencias a skills | `prefers_same_pack`, `finds_unique_match_in_other_pack`, `rejects_ambiguous_name`, `locates_unresolved_reference`, `suggests_similar_name`, `rejects_reference_to_other_kind` | Pasan las 6 |
| resource-validation / Nombres únicos | `rejects_duplicate_name_across_packs` | Pasa |
| pack-format / Lectura de agents | `reads_agent`, `rejects_incomplete_agents`, `rejects_files_that_cannot_be_a_resource` | Pasan las 3 |
| claude-output / Agent | `renders_agent_with_skills`, `accepts_modes_that_do_not_widen`, `other_modes_need_trust`, `rejects_inline_servers`, `warns_about_skill_that_cannot_be_preloaded` | Pasan las 5 |
| Mensaje completo | `explains_unresolved_reference` | Pasa |
| NFR-12 | `explains_unresolved_reference` | Pasa |
| `docs/specs/pack.md`, ejemplo de agent | `documented_servers_and_agent_parse` | Pasa |
| `bypassPermissions` y servidores en línea | `other_modes_need_trust`, `rejects_inline_servers` | Pasan las 2 |

## Review

- Agente `acceptance-evaluator`, con el binario: 12 de 13 escenarios. En «Misma skill en dos packs», la ayuda no proponía excluir uno; corregido y repetido con el binario.
- Revisado con `rules-and-commands`: mismos hallazgos y correcciones.
- El escenario «Modo de permisos» de este cambio lo sustituye `execution-trust`: ahora pide aprobación en vez de ser un error.

## Pending

- La carga en Claude Code real: gasta uso de la cuenta del usuario.
- `check.yml` no se ha ejecutado, porque no hay repositorio en GitHub: Linux y macOS están sin probar. La tarea de las compuertas y la de esta verificación se marcan cuando termine en verde.
