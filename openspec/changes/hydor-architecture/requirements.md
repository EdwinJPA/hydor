# Requirements

## Functional

### FR-1: Declarar la configuración del proyecto [new]

El equipo declara fuentes, perfiles y targets en `hydor.toml`; cada persona ajusta el perfil y las opciones de target en su capa.

- **Capability:** `project-manifest`
- **Acceptance:** el ejemplo completo de `docs/specs/manifest.md` se carga, y cada regla de validación de esa spec tiene un caso que falla con código, archivo, línea y columna.

### FR-2: Leer packs [new]

Hydor lee los seis recursos de una carpeta de pack y los convierte a la IR.

- **Capability:** `pack-format`
- **Acceptance:** cada ejemplo de `docs/specs/pack.md` se lee, y cada error de su lista final se reporta con posición.

### FR-3: Validar recursos y referencias [new]

- **Capability:** `resource-validation`
- **Acceptance:** cada regla de «Validación» de `docs/architecture/ir.md` tiene un caso que la incumple y se reportan todos los errores de una vez, no solo el primero.

### FR-4: Previsualizar los cambios [new]

`hydor plan` muestra qué cambiaría sin escribir en el proyecto.

- **Capability:** `plan-preview`
- **Acceptance:** tras `plan`, el árbol del proyecto no cambia ni un byte; la salida nombra cada recurso, archivo y clave.

### FR-5: Aplicar los cambios [new]

`hydor sync` aplica el plan, actualiza el lock y registra lo que generó. `hydor status` lo muestra y `--expect-plan` impide aplicar otro plan.

- **Capability:** `apply-changes`
- **Acceptance:** el segundo `sync` seguido no propone cambios ni toca ningún archivo.

### FR-6: Respetar lo que no es de Hydor [new]

Hydor detecta conflictos y ediciones manuales, adopta lo que ya es igual y limpia solo lo suyo.

- **Capability:** `ownership`
- **Acceptance:** cada fila de la tabla de reconciliación de `data.md` tiene una prueba; `sync` seguido de `clean` deja el proyecto como estaba, salvo `hydor.lock`.

### FR-7: Pedir permiso para lo que ejecuta [new]

- **Capability:** `execution-trust`
- **Acceptance:** ningún recurso con concesiones se escribe sin aprobación vigente para su contenido exacto.

### FR-8: Generar la configuración de Claude Code [new]

- **Capability:** `claude-output`
- **Acceptance:** cada recurso produce el destino y el formato de `docs/architecture/target-claude.md`, comprobado con snapshots.

### FR-9: Compartir archivos JSON con el usuario [new]

- **Capability:** `shared-json`
- **Acceptance:** añadir y quitar entradas de Hydor conserva claves, comentarios, sangría y saltos de línea del usuario.

### FR-10: Elegir recursos con perfiles [new]

- **Capability:** `profile-selection`
- **Acceptance:** cada patrón de `docs/specs/manifest.md` selecciona lo que dice su tabla.

### FR-11: Resolver fuentes y fijar versiones [new]

- **Capability:** `source-resolution`
- **Acceptance:** `hydor update` cambia solo el lock. Con el mismo `hydor.lock`, dos máquinas obtienen el mismo contenido aunque el tag haya cambiado en el remoto.

### FR-12: Ocultar lo generado y llevarlo a los worktrees [new]

- **Capability:** `git-visibility`
- **Acceptance:** tras `sync`, `git status` no muestra los artefactos privados de Hydor, y un worktree nuevo los recibe. Sin git, `sync` funciona igual.

### FR-13: Empezar y ampliar un proyecto [new]

- **Capability:** `project-setup`
- **Acceptance:** `init` seguido de `add` y `sync` funciona en una carpeta vacía, y `add` conserva los comentarios de `hydor.toml`.

### FR-14: Integrarse con otras herramientas [new]

- **Capability:** `machine-output`
- **Acceptance:** con `--json`, cada comando escribe un solo documento válido en `stdout`, también si falla.

### FR-15: Instalar Hydor sin Rust [new]

- **Capability:** `distribution`
- **Acceptance:** el script de instalación deja un `hydor` ejecutable en cada plataforma de CON-4, con el checksum comprobado y firmado en Windows y macOS.

## Quality attributes

| ID | Attribute | Scenario: source, stimulus, environment | Response and measure | Importance / difficulty |
| --- | --- | --- | --- | --- |
| NFR-1 [new] | Determinismo | Dos personas ejecutan `sync` con los mismos `hydor.toml`, `hydor.lock` y capas en sistemas distintos | Archivos propios y entradas JSON idénticos byte a byte en Windows, macOS y Linux: 0 diferencias | H/M |
| NFR-2 [new] | Idempotencia | Se repite `sync` sin cambios | 0 operaciones y 0 archivos con fecha de modificación nueva | H/L |
| NFR-3 [new] | Reversibilidad | `clean` tras `sync` en un proyecto con archivos del usuario | Árbol idéntico byte a byte, salvo `hydor.lock`. Excepción medida: un objeto o arreglo JSON no vacío, escrito en una sola línea, en el que Hydor insertó vuelve con los mismos datos y otro formato | H/M |
| NFR-4 [new] | Integridad de lo ajeno | Existe contenido del usuario en un destino de Hydor, o editó algo generado, también mientras `sync` espera la confirmación | 0 bytes del usuario perdidos sin `--force`, con 1.000 casos generados. Lo adoptado se puede actualizar a la versión nueva del pack, pero no borrar | H/H |
| NFR-5 [new] | Recuperación | El proceso muere en cualquier punto de `sync`, también entre escribir un temporal y cambiarle el nombre | El siguiente `sync` termina sin conflictos ni restos, en el 100 % de los puntos de corte | H/H |
| NFR-6 [new] | Confianza | Un pack trae o cambia algo que ejecuta o amplía permisos | El 100 % pide aprobación antes de escribirse; cambiar un byte o el destino la invalida; un proyecto no puede traerla puesta | H/M |
| NFR-7 [new] | Contención | Un pack malicioso o un symlink del proyecto apuntan fuera | 0 escrituras fuera de la raíz del proyecto, salvo la caché, las aprobaciones y el archivo de exclusión de su repositorio git | H/M |
| NFR-8 [new] | Rendimiento | `plan` con 200 recursos y los packs en caché, binario release, en los runners de Linux y Windows | Mediana menor de 500 ms en 10 ejecuciones | M/M |
| NFR-9 [new] | Límites | Un pack supera 5.000 archivos, 10 MiB por archivo o 50 MiB en total | Error con código `pack.limit_exceeded` antes de leer el resto | M/L |
| NFR-10 [new] | Portabilidad | La suite completa se ejecuta en cada cambio | En verde en Windows, macOS y Linux | H/M |
| NFR-11 [new] | Extensibilidad | Se añade un segundo target | 0 líneas cambiadas en `hydor-core`, demostrado con un target de prueba | H/M |
| NFR-12 [new] | Diagnósticos | Un error de usuario cualquiera | El 100 % lleva código estable, mensaje y ayuda; con posición si nace de un archivo | M/L |
| NFR-13 [new] | Licencias | Se añade o actualiza una dependencia | 0 licencias fuera de la lista permitida y 0 avisos de seguridad abiertos | M/L |
| NFR-14 [new] | Privacidad | Cualquier comando | 0 conexiones salvo las de git a las fuentes; nunca se lee ni se muestra el valor de una variable de `${env:VAR}` | M/L |

## Constraints

| ID | Constraint | Source |
| --- | --- | --- |
| CON-1 [new] | Rust, edición 2024, toolchain estable fijada | ADR-0001 |
| CON-2 [new] | Sin dependencias copyleft | `README.md`, «Licencia» |
| CON-3 [new] | Nunca tocar `CLAUDE.md`, `AGENTS.md`, la memoria ni `~/.claude.json` | ADR-0005 |
| CON-4 [new] | Windows x64, macOS arm64 y x64, Linux x64 y arm64 | Q5 |
| CON-5 [new] | GitHub Actions y GitHub Releases | Q5, Q6 |
| CON-6 [new] | Binarios firmados en Windows y macOS desde la primera versión | Q11 |
| CON-7 [new] | Solo las dependencias de Q7 sin preguntar | Q7 |

## Assumptions

| ID | Assumption | Validated | If false |
| --- | --- | --- | --- |
| ASM-1 [new] | El usuario tiene `git` 2.31 o posterior si usa fuentes git | No | Error `source.git_not_found` o `source.git_too_old` con la versión mínima |
| ASM-2 [new] | Claude Code cuenta como ignorado lo que está en `.git/info/exclude` al copiar `.worktreeinclude` | No: EXP-1 | `git-visibility` usa otro archivo de exclusión |
| ASM-3 [new] | Los servidores git de los packs permiten pedir un commit por su SHA | No | Se descarga la referencia completa y se busca el commit |
| ASM-4 [new] | El repositorio de código será privado | No | Los binarios se publican en el mismo repositorio |
