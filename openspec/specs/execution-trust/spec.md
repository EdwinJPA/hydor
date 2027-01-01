# execution-trust Specification

## Purpose
Garantiza que nada de un pack que ejecute comandos o amplíe los permisos del agente se instale sin la aprobación del usuario para ese contenido exacto.

## Requirements

### Requirement: Aprobación previa

Hydor MUST NOT escribir un recurso con concesiones sin una aprobación vigente.

#### Scenario: Skill con hooks

- **GIVEN** un pack con una skill cuyo frontmatter lleva `hooks`
- **WHEN** se ejecuta `hydor sync` en una terminal
- **THEN** muestra el recurso, el comando exacto y pregunta antes de escribir nada

#### Scenario: El usuario dice que no

- **GIVEN** la pregunta del escenario anterior
- **WHEN** el usuario responde que no
- **THEN** termina con código 3 y `trust.required`, sin escribir ningún recurso

#### Scenario: Sin terminal

- **GIVEN** la entrada redirigida, o `--json`
- **WHEN** falta una aprobación
- **THEN** termina con código 3, sin preguntar, con un `trust.required` por recurso

### Requirement: Responder por adelantado

`--approve <id>` MUST aprobar solo ese recurso, y `--yes`, todos los del plan.

#### Scenario: Una de dos

- **GIVEN** dos recursos pendientes
- **WHEN** se ejecuta `hydor sync --approve harness:skill/review`
- **THEN** termina con código 3 y `trust.required` para el otro, sin escribir nada

#### Scenario: Id desconocido

- **WHEN** se ejecuta `hydor sync --approve harness:skill/nada`
- **THEN** termina con código 1 y `cli.unknown_resource`

### Requirement: Ligada al contenido

Una aprobación MUST dejar de valer si cambia cualquier byte o destino de los artefactos del recurso.

#### Scenario: Cambia un asset

- **GIVEN** una skill aprobada con `allowed-tools: Bash(./run.sh)` y el asset `run.sh`
- **WHEN** el pack cambia solo `run.sh` y se ejecuta `hydor sync`
- **THEN** vuelve a preguntar, con el motivo `changed`

#### Scenario: Sin cambios

- **GIVEN** una skill aprobada
- **WHEN** se ejecuta `hydor sync` otra vez
- **THEN** no pregunta

#### Scenario: Cambia un recurso sin concesiones

- **GIVEN** una skill aprobada y una rule que cambia
- **WHEN** se ejecuta `hydor sync`
- **THEN** no pregunta

### Requirement: Fuera del proyecto

Hydor MUST guardar las aprobaciones en la carpeta de datos del usuario y MUST NOT aceptar ninguna que venga en el proyecto.

#### Scenario: Repositorio con aprobaciones

- **GIVEN** un proyecto recién clonado cuyo `.hydor/` contiene aprobaciones para sus recursos
- **WHEN** se ejecuta `hydor sync`
- **THEN** pregunta como si no existieran

#### Scenario: Sync que falla

- **GIVEN** un `sync` aprobado que falla al aplicar los cambios
- **WHEN** se repite
- **THEN** vuelve a preguntar

### Requirement: Ya presente en disco

Si un recurso con concesiones ya está en disco con el contenido deseado y no está aprobado, Hydor MUST pedir la aprobación antes de registrarlo.

#### Scenario: Plan sin cambios de archivos

- **GIVEN** ese recurso y ningún otro cambio
- **WHEN** se ejecuta `hydor plan --json`
- **THEN** aparece con `action` `adopt` o `approve` y sus concesiones, y `plan --check` termina con código 0

### Requirement: Lo desconocido pregunta

Hydor MUST tratar como concesión cualquier campo o valor de `extensions.claude` fuera de la lista de inofensivos, y avisar si no conoce el campo.

#### Scenario: Campo nuevo de Claude Code

- **GIVEN** una skill con `extensions.claude.futureField: true`
- **WHEN** se ejecuta `hydor plan`
- **THEN** aparece el aviso `target.claude.unknown_extension_field` y una concesión de tipo `unknown_field`

#### Scenario: Herramientas de escritura

- **GIVEN** una skill con `allowed-tools: Read, Bash(git push *)`
- **WHEN** se ejecuta `hydor plan`
- **THEN** la concesión `widens_permissions` muestra `Bash(git push *)`

### Requirement: Nada de otro recurso

Hydor MUST rechazar un comando que use una ruta de `.claude/` fuera de la carpeta de su propio recurso.

#### Scenario: Script de otra skill

- **GIVEN** una skill `a` con un comando incrustado que ejecuta `.claude/skills/b/run.sh`
- **WHEN** se ejecuta `hydor plan`
- **THEN** termina con código 1 y `target.claude.foreign_executable_path`

#### Scenario: Salir con puntos

- **GIVEN** una ruta `.claude/skills/a/../b/run.sh`
- **WHEN** se ejecuta `hydor plan`
- **THEN** el diagnóstico es el mismo
