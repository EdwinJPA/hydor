# Risks

## Register

| ID | Risk | Probability / impact | Mitigation | Responsible |
| --- | --- | --- | --- | --- |
| RSK-1 | Hydor borra o pisa trabajo del usuario | M / H | Tabla de reconciliación única, pruebas de propiedades, `--force` explícito | Edwin J. Páez |
| RSK-2 | Claude Code cambia un formato o añade un campo que ejecuta | H / H | Lista de campos en un solo módulo; lo desconocido avisa y pide permiso; prueba de aceptación por recurso | Edwin J. Páez |
| RSK-3 | `.worktreeinclude` no cuenta lo ignorado por `.git/info/exclude` | M / M | EXP-1 antes de `git-visibility` | Edwin J. Páez |
| RSK-4 | Diferencias de Windows: rutas, archivos abiertos por otro proceso, bit ejecutable | H / M | Los tres sistemas en cada cambio; reintento acotado al cambiar de nombre | Edwin J. Páez |
| RSK-5 | Las cuentas de firma o la licencia retrasan la publicación | H / M | Pedirlas al empezar M1, no al final; `release-binaries` no bloquea ningún otro cambio | Edwin J. Páez |
| RSK-6 | Competidores más conocidos cubren lo mismo | H / H | Entregar primero la propiedad estricta y la confianza ampliada; mostrar el MVP a usuarios antes de M2 | Edwin J. Páez |
| RSK-7 | Demasiadas confirmaciones, que se aceptan sin leer | M / H | Solo lectura exenta; agrupar por recurso y mostrar el comando exacto | Edwin J. Páez |
| RSK-8 | Un proveedor git no permite pedir un commit por SHA | L / L | Descargar la referencia completa y buscar el commit | Edwin J. Páez |
| RSK-9 | Una actualización de `jsonc-parser` cambia el formato que conserva | L / M | Versión fijada y pruebas de ida y vuelta | Edwin J. Páez |
| RSK-10 | Un script aprobado llama a otro fuera del recurso, que cambia sin volver a preguntar | L / H | Prohibir rutas directas a `.claude/` ajenas y documentar el límite | Edwin J. Páez |
| RSK-11 | `hydor.lock` y `.mcp.json` se commitean por separado y otros ven drift sin haber editado nada | M / M | Mensaje «cambió desde tu último sync», `--force=<destino>` y guía para equipos | Edwin J. Páez |
| RSK-12 | Sin repositorio en GitHub, el incremento 0 no puede comprobar los tres sistemas | M / M | Crearlo antes de cerrar `workspace-foundation` | Edwin J. Páez |

## Experiments

| ID | Question | Limit | Exit criterion |
| --- | --- | --- | --- |
| EXP-1 | ¿Claude Code copia a un worktree nuevo los archivos que coinciden con `.worktreeinclude` y que solo ignora `.git/info/exclude`? | Seis ejecuciones de `claude --worktree` | Sí: se mantiene el diseño. No: Hydor escribe su bloque en `.gitignore` de `.claude/` y se registra en un ADR |

## Accepted debt

| Debt | Reason | Pay when |
| --- | --- | --- |
| La caché no se limpia sola | Se puede borrar a mano sin perder nada | Alguien informe de más de 1 GB |
| `allowed-tools: Read` no pide aprobación y deja leer fuera del proyecto mientras corre la skill | Decisión del usuario (Q8): sin ella habría demasiadas confirmaciones | Se informe de un abuso |
| Entre la última comprobación de un destino y su escritura hay una ventana de milisegundos | Exige un atacante con acceso local al proyecto | Hydor escriba con privilegios o en carpetas compartidas |
| `plan_hash` cambia entre versiones de Hydor | Todavía no hay consumidores | Se publique la app gráfica |

## Fitness functions

| Check | Protects | Runs in | Created by |
| --- | --- | --- | --- |
| Prueba `architecture.rs`: dependencias entre crates y ausencia de I/O, reloj, azar y `HashMap` en los crates puros | NFR-1, NFR-11, ADR-0001 | `cargo test` | `workspace-foundation` |
| `cargo deny check` | NFR-13, CON-2, CON-7 | Integración continua | `workspace-foundation` |
| Suite completa en tres sistemas | NFR-10 | Integración continua | `workspace-foundation` |
| Target de prueba implementado fuera de `hydor-core` | NFR-11 | `cargo test` | `first-skill-plan` |
| Snapshot del catálogo de códigos | NFR-12, ADR-0008 | `cargo test` | `first-skill-plan` |
| Hash esperado del árbol generado, el mismo en los tres sistemas, con un pack en `CRLF` | NFR-1 | `cargo test` | `sync-and-state` |
| Ningún comando toca `CLAUDE.md`, `AGENTS.md` ni `~/.claude.json`, y los assets con esos nombres se rechazan | CON-3 | `cargo test` | `sync-and-state` |
| Edición de un destino entre el plan y la escritura | NFR-4 | `cargo test` | `sync-and-state` |
| State falsificado: aprobaciones, destinos, temporales y bloques ajenos | NFR-4, NFR-6 | `cargo test` | `sync-and-state`, `execution-trust` |
| Segundo `sync` sin operaciones ni fechas nuevas | NFR-2 | `cargo test` | `sync-and-state` |
| Corte en cada punto y recuperación, repetido sobre JSON | NFR-5 | `cargo test` | `sync-and-state`, `hooks-in-shared-json` |
| Destinos con symlink, `..` y nombres reservados | NFR-7 | `cargo test` | `sync-and-state` |
| Árbol idéntico tras `sync` y `clean`, repetido sobre JSON y bloques | NFR-3 | `cargo test` | `clean-and-drift`, `hooks-in-shared-json`, `git-visibility` |
| Propiedad: contenido ajeno intacto sin `--force`, repetido sobre JSON | NFR-4 | `cargo test` | `clean-and-drift`, `hooks-in-shared-json` |
| Toda concesión exige aprobación, y un byte la invalida | NFR-6 | `cargo test` | `execution-trust` |
| El valor de una variable centinela no aparece en ninguna salida ni archivo, y git solo recibe las URL del manifiesto | NFR-14 | `cargo test` | `mcp-servers`, `git-sources-and-lock` |
| Medición de `plan` | NFR-8 | Integración continua | `git-sources-and-lock` |
