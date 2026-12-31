# Verification

Comprobado el 2026-12-30 en Windows 11 con Rust 1.100.1.

| Scenario or NFR | Command or action | Result |
| --- | --- | --- |
| El binario responde | `cargo run -p hydor-cli -- --version` | `hydor 0.1.0`, código 0 |
| Argumento desconocido | `unknown_argument_exits_with_one` | `stdout` vacío, código 1 |
| Reglas entre crates (NFR-11) | `architecture.rs`, 11 pruebas | En verde. Detecta dependencias por plataforma, de compilación y renombradas |
| Pureza | `use std::fs;` añadido a mano en `hydor-core` | La prueba falla con `hydor-core/src/lib.rs:2: std::fs` |
| Licencias y avisos (NFR-13) | `cargo deny check` 0.22.3 | `advisories ok, bans ok, licenses ok, sources ok` |
| Licencia no permitida | `cargo deny` con MIT y Apache-2.0 fuera de la lista | Rechaza también `proptest`, que es solo de desarrollo. Sustituye a añadir una dependencia GPL |
| Compuertas | `cargo fmt`, `clippy`, `test`, `doc` | Código 0 |

## Review

Agente `code-reviewer`, una vuelta: ningún hallazgo crítico, cuatro importantes y tres menores. Los siete están corregidos:

- `cargo deny` no miraba licencias de dependencias de desarrollo ni avisos de las transitivas.
- La prueba de arquitectura no detectaba dependencias renombradas ni disco a través de `Path`, `std::io` o `std::os`.
- Los comandos documentados no eran las compuertas reales; una carpeta sin `Cargo.toml` en `crates/` rompía la prueba; se cancelaban ejecuciones de `main`.

## Pending

- NFR-10 y tarea 4.3: `check.yml` no se ha ejecutado, porque no hay repositorio en GitHub. Linux y macOS están sin probar.
- Tarea 5.5: se marca cuando 4.3 termine.
