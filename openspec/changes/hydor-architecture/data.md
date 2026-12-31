# Data

## Model

```mermaid
erDiagram
  MANIFEST ||--o{ SOURCE : declara
  MANIFEST ||--o{ PROFILE : declara
  LOCK ||--o{ LOCKED_PACK : fija
  SOURCE ||--|| LOCKED_PACK : "se resuelve en"
  PACK ||--o{ RESOURCE : aporta
  RESOURCE ||--o{ ARTIFACT : genera
  RESOURCE ||--o{ GRANT : declara
  STATE ||--o{ OWNED_ARTIFACT : registra
  STATE ||--o{ CONTAINER : "creó"
  STATE ||--o{ BLOCK : mantiene
  STATE ||--o| JOURNAL : "tiene pendiente"
  APPROVALS ||--o{ APPROVAL : contiene
  APPROVAL }o--|| RESOURCE : aprueba
  OWNED_ARTIFACT }o--|| RESOURCE : "procede de"
```

## Ownership and storage

| Entity | Owner container | Readers by contract | Storage | Reason |
| --- | --- | --- | --- | --- |
| Manifiesto | El usuario; `hydor-fs` lo escribe en `init` y `add` | `hydor-core` | `hydor.toml`, `hydor.local.toml`, configuración de usuario | Declarativo y editable a mano |
| Lock [modified] | `hydor-fs` | `hydor-source`, `hydor-core` | `hydor.lock` | Regla 4 de `overview.md`; antes lo escribía `hydor-source` |
| State [modified] | `hydor-fs` | `hydor-core` | `.hydor/state.json` | Local a cada copia del proyecto |
| Aprobaciones [new] | `hydor-fs` | `hydor-core` | `<datos del usuario>/hydor/approvals/<sha256(ruta canónica del proyecto)>.json` | Un repositorio no puede traerlas puestas (Q12) |
| Caché [new] | `hydor-source` | Ninguno | `<caché>/hydor/git/<sha256(url)>.git` y `<caché>/hydor/trees/<hash>/` | Se puede borrar siempre |
| Artefactos | `hydor-fs` | Claude Code | `.claude/`, `.mcp.json` | Rutas fijas de la herramienta |

El formato exacto está en `contracts.md`.

## Consistency

- La unidad de trabajo es un `sync`. No es atómica en conjunto: lo es cada archivo, y el diario hace que se pueda repetir.
- Cada archivo se escribe una sola vez por `sync`: los cambios de un mismo JSON van juntos.
- Orden: state con diario; borrar archivos; quitar las carpetas creadas que queden vacías; escribir archivos; editar JSON; bloques; state final; aprobaciones; lock.
- Justo antes de cada escritura o borrado se relee el destino. Si ya no es lo que se observó al planear, `sync` se detiene con `plan.changed` y código 3, y el state guarda lo completado.
- Si algo falla antes del lock, el siguiente `sync` parte del lock anterior.
- Un solo escritor por proyecto: bloqueo exclusivo sobre `.hydor/sync.lock`, que se libera al morir el proceso.
- La caché admite varios procesos: cada árbol se escribe en una carpeta temporal y se cambia de nombre; si ya existe, se usa el que hay. Cada repositorio bare tiene su propio bloqueo mientras se descarga, y si está dañado se borra y se descarga otra vez.

### Reconciliación de archivos y claves

D es lo deseado, S lo registrado y O lo observado; se comparan por hash. «Forzado» es `--force=<destino>`, que nombra ese destino.

| # | D | S | O | Resultado |
| --- | --- | --- | --- | --- |
| 1 | sí | no | ausente | Crear, origen `created` |
| 2 | sí | no | igual a D | Adoptar, origen `adopted` |
| 3 | sí | no | distinto de D | Conflicto `fs.conflict`; solo forzado se sobrescribe, con origen `created` |
| 4 | sí | sí | ausente | Crear, origen `created` |
| 5 | sí | sí | igual a D | Nada; el registro toma el hash y el recurso de D |
| 6 | sí | sí | igual a S y distinto de D | Actualizar; conserva el origen |
| 7 | sí | sí | distinto de S y de D | Drift `fs.drift`; con `--force` o forzado, actualizar |
| 8 | no | sí | ausente | Olvidar |
| 9 | no | sí, `created` | igual a S | Borrar |
| 10 | no | sí, `created` | distinto de S | Olvidar, conservar y avisar con `fs.kept_edited`; con `--force` o forzado, borrar |
| 11 | no | sí, `adopted` | presente | Olvidar, conservar y avisar con `fs.kept_adopted` |
| 12 | sí | cualquiera | bloqueado | Conflicto `fs.blocked_path`; no se puede forzar |
| 13 | cualquiera | cualquiera | JSON que no se entiende, o con otro tipo donde se espera un objeto o un arreglo | Conflicto `fs.invalid_json`, con posición; no se puede forzar |
| 14 | no | sí | bloqueado | Olvidar, conservar y avisar con `fs.kept_blocked`; no se puede forzar |

- **Bloqueado:** el destino o una carpeta superior es un symlink, el destino es una carpeta o un padre es un archivo. No hay bloqueo si todo lo que estorba está registrado y se borra en el mismo plan.
- **Contenedor ausente:** si el JSON se entiende pero le falta el objeto o el arreglo, el destino está ausente y el contenedor se crea.
- **Recurso completo:** si un recurso deja de desearse entero y alguno de sus artefactos se conserva por las filas 10, 11, 14, A10 o A11, se conservan y se olvidan todos los que ningún otro recurso desea, con un solo aviso. Así una skill editada no pierde su `SKILL.md`, ni un hook adoptado su script. `sync --force` solo levanta la fila 10. `clean --force` levanta también la 11, la A10 y la A11; la entrada editada se muestra y se olvida. La 14 no se levanta nunca. Si después queda algo conservado, el recurso se conserva entero. Si lo conservado es un hook o un servidor MCP, el aviso dice que sigue activo.
- **Mayúsculas:** si el destino solo existe con otras mayúsculas y ese otro nombre se borra en el mismo plan, cuenta como ausente. Si no se borra, es la fila 3.
- **Cambio de dueño:** si el mismo destino pasa a otro recurso, la fila 5 o la 6 actualizan el dueño y el recurso nuevo pide su propia aprobación.
- **Dos recursos, un destino:** es un error de traducción, no de reconciliación. La comparación entre destinos no distingue mayúsculas.

### Reconciliación de entradas de arreglo

Una entrada no tiene clave. Se busca por hash y cada registro consume una sola ocurrencia. S y D se emparejan por recurso, archivo y arreglo; si el arreglo cambia, por ejemplo por otro evento, es A9 o A10 en el anterior y A2 en el nuevo. «Sin dueño» es una entrada que no está en el state.

| # | D | S | En el arreglo | Resultado |
| --- | --- | --- | --- | --- |
| A1 | sí | no | D sin dueño | Adoptar |
| A2 | sí | no | D ausente | Crear, al final |
| A3 | sí | igual a D | D presente | Nada; el registro toma el recurso de D |
| A4 | sí | cualquiera | S y D ausentes, y no hay entradas sin dueño | Crear, al final |
| A5 | sí | distinto de D | S presente y D ausente | Actualizar en la misma posición |
| A6 | sí | distinto de D | S ausente y D presente | Nada; el registro toma D |
| A7 | sí | distinto de D | S y D presentes | Quitar S y registrar D, origen `adopted` |
| A8 | sí | cualquiera | S y D ausentes, y hay entradas sin dueño | Drift `fs.entry_missing`, que las muestra; con `--force` o forzado, crear |
| A9 | no | sí, `created` | S presente | Borrar esa ocurrencia |
| A10 | no | sí, `adopted` | S presente | Olvidar, conservar y avisar con `fs.kept_adopted` |
| A11 | no | sí | S ausente | Olvidar; si hay entradas sin dueño, avisar con `fs.entry_missing` |

A8 existe porque una entrada editada y una borrada no se distinguen: volver a añadirla dejaría dos hooks en marcha sin avisar. Por lo mismo, `clean --force` no puede quitar una entrada editada: la muestra para que la quite el usuario.

### Bloques gestionados

Un bloque es el texto entre `# >>> hydor <id>` y `# <<< hydor <id>` en un archivo de texto compartido.

- En `.worktreeinclude`, `<id>` es siempre `.`: igual para todo el equipo, porque el archivo se puede commitear.
- En el archivo de exclusión de git, que comparten todos los worktrees, es la ruta del proyecto dentro del repositorio, o `.` si es la raíz, seguida de `@` y el nombre del worktree cuando no es el principal.
- `.worktreeinclude` se oculta a git solo si lo creó Hydor.

| # | En el archivo | Resultado |
| --- | --- | --- |
| B1 | Sin bloque | Añadirlo al final; se registra si hubo que crear el archivo o añadir un salto de línea final |
| B2 | Bloque igual al deseado | Nada |
| B3 | Bloque igual al registrado | Sustituirlo |
| B4 | Bloque distinto del registrado y del deseado | Sustituirlo; las líneas que Hydor no escribió pasan justo después del cierre, y se avisa con `fs.block_restored` |
| B5 | Falta un marcador o está repetido | Conflicto `fs.broken_block`; no se puede forzar |
| B6 | No se desea ningún patrón | Quitar el bloque y el salto de línea añadido. Las líneas que Hydor no escribió se conservan y se avisa, como en B4. Un archivo que creó Hydor se borra solo si queda vacío |

### `clean`

- Aplica las mismas tablas con D vacío: borra lo creado, y conserva y nombra lo adoptado y lo editado a mano. `clean --force` lo borra todo.
- Si algo se conserva, el state se queda solo con esos registros, para que un `clean --force` posterior sepa qué quitar. Si no queda ninguno, borra `.hydor/` entera y las aprobaciones del proyecto.
- `hydor.toml` y `hydor.lock` no se tocan: son la declaración del proyecto.

### Recuperación

El diario guarda, por cada archivo que se va a tocar, su hash completo antes y después, los registros que resultarían, el temporal que usa, y las carpetas y contenedores por crear. Antes de reconciliar, si hay diario:

1. Se borran los temporales que nombra.
2. Por cada archivo: si su hash es el posterior, la operación se hizo y se aplican sus registros; si es el anterior, no se hizo y se conservan los que había.
3. Si no es ninguno de los dos, alguien lo cambió después y se decide por registro. Si el valor nuevo está presente, se registra. Si no está y el anterior sí, la operación no se hizo y se conserva el registro anterior. Si no está ninguno, se olvida. En un arreglo, el diario guarda cuántas ocurrencias había de cada valor: si hay menos que antes, la baja se hizo y se olvida.
4. Se registran las carpetas y contenedores previstos que existan.

El state entero se valida antes de usarlo, también el diario y los bloques: rutas `RelPath`, destinos que un target podría generar, temporales con la forma `.hydor-<n>.tmp` en la misma carpeta que su archivo, y bloques solo en los dos archivos previstos. Si algo no cumple, es `state.foreign_destination` y no se toca nada.

El temporal de `hydor.lock` se llama siempre `.hydor/lock.tmp`; si queda uno, el siguiente `sync` lo sustituye.

Las aprobaciones se guardan al final: si el proceso muere, se vuelven a pedir.

## Access

| Operation | Volume and growth | Index or partition |
| --- | --- | --- |
| Leer packs | Hasta 5.000 archivos y 50 MiB por pack; lo normal, menos de 200 | Carpeta por hash |
| Observar | Un archivo por artefacto | Ninguno |
| Leer state | Unos 200 bytes por artefacto | Ninguno |

## Tenancy

N/A: herramienta local de una persona.

## Analytics

N/A: sin telemetría (NFR-14).

## Lifecycle

| Entity | Retention and deletion | Backup | RPO / RTO |
| --- | --- | --- | --- |
| Lock | Con el proyecto | git | N/A |
| State | Hasta que `clean` no deja nada registrado | Ninguno; se reconstruye por adopción si los packs no han cambiado | N/A |
| Aprobaciones | Las de recursos que ya no se desean se borran en el siguiente `sync` | Ninguno; se vuelven a pedir | N/A |
| Caché | Sin límite en el MVP; se puede borrar a mano | Ninguno; se vuelve a descargar | N/A |

## Sensitive data

| Field | Classification | Protection |
| --- | --- | --- |
| Valor de `${env:VAR}` | Secreto | Nunca se lee; solo se escribe el nombre |
| `env` y `headers` de MCP | Puede contener un secreto por error | Validación de secretos literales |
| URL de fuentes | Puede contener credenciales por error | Se rechaza si las lleva |

## Migrations

Todos los formatos llevan `schema_version`. Versión 1 hasta la primera publicación; después, cada cambio incompatible sube la versión y trae su migración, con prueba desde la anterior. Una versión mayor que la soportada es un error.
