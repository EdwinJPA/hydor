# Cross-cutting concerns

## Threats

| Trust boundary | Threat (STRIDE) | Mitigation | Requirement |
| --- | --- | --- | --- |
| Pack → proyecto | Manipulación: ruta con `..`, absoluta, con `:` o nombre reservado | `RelPath` no se puede construir con ellas | NFR-7 |
| Pack → proyecto | Manipulación: symlink o submódulo dentro del pack | Se rechazan al leer, por modo de git o por metadatos | NFR-7 |
| Pack → agente | Elevación: `hooks`, `permissionMode`, `allowed-tools` o comandos incrustados | Concesiones y aprobación (ADR-0012) | NFR-6 |
| Pack → agente | Elevación: cambiar un script ya aprobado | El hash de la aprobación cubre todos los artefactos del recurso, y no se puede ejecutar nada de otro | NFR-6 |
| Pack → proyecto | Manipulación: un asset `CLAUDE.md` o una carpeta `.claude` anidada | Nombres reservados | CON-3 |
| Repositorio → máquina | Elevación: state commiteado con aprobaciones o con archivos ajenos registrados | Las aprobaciones viven fuera del proyecto; el state, con su diario y sus bloques, solo admite destinos que Hydor podría generar | NFR-6, NFR-4 |
| Usuario o agente → proyecto | Manipulación: alguien edita un destino mientras `sync` pregunta | Cada operación comprueba lo observado justo antes de escribir | NFR-4 |
| Pack → terminal | Suplantación: secuencias de control que ocultan el comando por aprobar | Se escapan antes de imprimir | NFR-6 |
| Pack → proceso | Denegación: pack enorme o YAML con alias que se expanden | Límites de tamaño y presupuesto del lector de YAML | NFR-9 |
| Proyecto → disco | Manipulación: `.claude` es un symlink a otra carpeta | Ningún componente del destino puede ser un symlink; se comprueba al observar y justo antes de escribir | NFR-7 |
| Manifiesto → git | Elevación: URL que empieza por `-`, `ext::` u otro transporte | Lista de protocolos, `--` antes de la URL y sin shell | NFR-7 |
| Remoto git → máquina | Repudio: un tag cambia de commit | El lock fija commit y hash; una diferencia es un error | NFR-1 |
| Repositorio del equipo → máquina | Elevación: `.mcp.json` commiteado con un servidor nuevo | Adoptar no aprueba: la confianza se pide igual. Claude Code pide además la suya | NFR-6 |
| Usuario → registros | Divulgación: secretos en mensajes o en `--json` | Los valores del entorno nunca se leen; los literales sospechosos se nombran por su clave, sin su valor | NFR-14 |
| Release → usuario | Suplantación: binario alterado | Firma, checksum y script que lo comprueba | CON-6 |

## Identity and access

Sin usuarios ni sesiones. Las credenciales de git son las del sistema. La aprobación de concesiones es de cada persona y de cada copia del proyecto: vive en su carpeta de datos, no en el proyecto ni en el state.

## Privacy

Sin telemetría ni datos personales. NFR-14.

## Observability

- `tracing` hacia `stderr`, desactivado por defecto; `-v` muestra las etapas y sus tiempos, y `-vv`, cada operación y cada proceso de git, sin credenciales.
- `stdout` lleva solo el resultado.

## Resilience

- Escritura: archivo temporal en la misma carpeta y cambio de nombre. Un archivo existente conserva sus permisos.
- Recuperación: diario (ADR-0010).
- Concurrencia: un `sync`, `clean`, `update` o `add` a la vez por proyecto. `plan` y `status` no toman el bloqueo.

## Configuration and secrets

- Capas: `docs/specs/manifest.md`. Variables de entorno que lee Hydor: `NO_COLOR`, `HYDOR_CACHE_DIR`, `HYDOR_DATA_DIR` y las que usa el sistema para sus carpetas.
- Los secretos de firma viven en el entorno `release` de GitHub, con aprobación manual.

## Performance budgets

| Operation | Budget | NFR |
| --- | --- | --- |
| `plan`, 200 recursos, caché llena | Mediana < 500 ms | NFR-8 |

## Supply chain

- `Cargo.lock` versionado y dependencias declaradas en `[workspace.dependencies]`.
- `cargo deny check` con licencias permitidas (MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, Unlicense, CC0-1.0), avisos de seguridad y solo crates.io como origen.
- Dependencias nuevas fuera de CON-7, con permiso.

## Quality gates

| Area | Stages | Gates |
| --- | --- | --- |
| Todos los crates | Cada tarea | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, pruebas del crate |
| Todos los crates | Cada cambio, en los tres sistemas | Lo anterior, `cargo test --workspace --all-features` y `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"` |
| Dependencias | Cada cambio | `cargo deny check` |
| Rendimiento | Cada cambio, en Linux y Windows | Medición de NFR-8 en release |

## Testing

| Level | Covers | Areas |
| --- | --- | --- |
| Unidad | Lógica pura, junto al código | `hydor-core`, `hydor-target-claude` |
| Propiedades | Invariantes de `RelPath`, reconciliación, edición de JSON y recuperación | `hydor-core`, `hydor-fs` |
| Snapshot | Salida de Claude Code, texto, `--json` y catálogo de códigos | `hydor-target-claude`, `hydor-cli` |
| Integración | Disco en carpeta temporal; git con repositorios creados en la prueba, sin red | `hydor-source`, `hydor-fs` |
| Extremo a extremo | El binario, por su salida, su código y los archivos que deja | `hydor-cli` |
| Contrato | Los ejemplos de `docs/specs/` se leen de los documentos y se cargan | `hydor-core`, `hydor-cli` |
| Aceptación | Claude Code carga lo generado, a mano, en los cambios que añaden un tipo de recurso | Producto |

Ninguna prueba usa la red, el directorio personal ni la configuración de git del usuario: `HOME`, `HYDOR_CACHE_DIR`, `HYDOR_DATA_DIR`, `GIT_CONFIG_GLOBAL` y `GIT_CONFIG_NOSYSTEM` apuntan a una carpeta temporal.

## Documentation

- Formatos en `docs/specs/`, comportamiento en `openspec/specs/` (ADR-0015).
- Cada cambio actualiza en su grupo de tareas los documentos que toca.
- La API pública de cada crate, con documentación de Rust. Sin comentarios de código, según la rule `no-code-comments`.
