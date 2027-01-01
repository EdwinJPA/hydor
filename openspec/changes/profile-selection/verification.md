# Verification

Comprobado el 2026-12-31 en Windows 11 con Rust 1.100.1 y git 2.56.1. Las pruebas citadas se ejecutaron con `cargo test --workspace --all-features`, junto con las demás compuertas: `fmt`, `clippy`, `doc` y `deny`, todas con código 0.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| Incluir y excluir; varios packs; lista vacía | `includes_then_excludes`, `matches_kind_across_packs`, `empty_include_means_all` | Pasan las 3 |
| Patrones mal escritos o sin coincidencias | `rejects_partial_wildcard`, `reports_unmatched_pattern` | Pasan las 2 |
| Referencia a algo excluido | `excluded_reference_does_not_move` | Pasa |
| `--profile`, cambio de perfil y `status` | `profile_option_overrides_manifest`, `leaving_profile_removes_skill`, `status_lists_not_included` | Pasan las 3 |

## Review

- Agente `security-auditor`: no encontró forma de saltarse la aprobación ni de cambiar una referencia de destino.
- Agente `revisor-arquitectura`: todos los escenarios cumplen.

## Continuous integration

`check.yml` termina en verde en Ubuntu 24.04, Windows Server 2025 y macOS 26 con el commit `b13d49b` (ejecución 53057819898).
