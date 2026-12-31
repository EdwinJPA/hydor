# Verification

Comprobado el 2026-12-31 en Windows 11 con Rust 1.100.1 y git 2.56.1. Las pruebas citadas se ejecutaron con `cargo test --workspace --all-features`, junto con las demás compuertas: `fmt`, `clippy`, `doc` y `deny`, todas con código 0.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| pack-format / Lectura de rules | `reads_rule_with_paths`, `reads_rule_without_frontmatter`, `rejects_invalid_globs` | Pasan las 3 |
| pack-format / Lectura de commands | `reads_command_with_argument_hint`, `rejects_files_that_cannot_be_a_resource` | Pasan las 2 |
| claude-output / Rule | `renders_rule_with_paths`, `renders_rule_without_frontmatter` | Pasan las 2 |
| claude-output / Command | `renders_command`, `rejects_paths_field`, `body_cannot_bring_its_own_frontmatter` | Pasan las 3 |
| claude-output / Nombre de invocación único | `rejects_skill_and_command_with_same_name` | Pasa |
| Recorrido completo | `text_resources_sync_and_clean` | Pasa |
| `docs/specs/pack.md`, ejemplos de rule y command | `documented_rule_parses`, `documented_command_parses` | Pasan las 2 |
| Command con un comando incrustado | `embedded_command_in_command_needs_trust` | Pasa |

## Review

- Agente `acceptance-evaluator`, con el binario: los 10 escenarios.
- Agente `revisor-arquitectura`, junto con `agents-and-references` y `execution-trust`: un crítico, un comando incrustado que ocultaba el siguiente en la aprobación, y tres importantes. Corregidos.
- Mutaciones: 32 en los tres cambios. Seis sobrevivieron; cinco tienen ya su prueba y de la otra se dice abajo.

## Pending

- La carga en Claude Code real: gasta uso de la cuenta del usuario.
- `check.yml` no se ha ejecutado, porque no hay repositorio en GitHub: Linux y macOS están sin probar. La tarea de las compuertas y la de esta verificación se marcan cuando termine en verde.
