# claude-output Specification

## Purpose
Define los archivos que Hydor genera para Claude Code en modo `loose`, según `docs/architecture/target-claude.md`.

## Requirements

### Requirement: Skill en Claude Code

Hydor MUST generar cada skill en `.claude/skills/<nombre>/`, con `SKILL.md` y sus assets en las mismas rutas relativas.

#### Scenario: Skill con asset

- **GIVEN** la skill `review` con el asset `docs/checklist.md`
- **WHEN** se planea
- **THEN** el plan contiene `.claude/skills/review/SKILL.md` y `.claude/skills/review/docs/checklist.md`

#### Scenario: Invocación restringida

- **GIVEN** una skill con `invocation.model: false`
- **WHEN** se planea
- **THEN** su frontmatter contiene `disable-model-invocation: true` y no contiene `user-invocable`

### Requirement: Frontmatter determinista

Hydor MUST escribir el mismo frontmatter, byte a byte, para la misma skill, con cualquier texto en sus campos.

#### Scenario: Descripción con caracteres especiales

- **GIVEN** una descripción con dos puntos, comillas, `#`, saltos de línea y emoji
- **WHEN** se genera y se vuelve a leer como YAML
- **THEN** se obtiene exactamente la misma descripción

#### Scenario: Extensiones

- **GIVEN** `extensions.claude` con `model` y `effort`
- **WHEN** se genera
- **THEN** van después de los campos tipados, por orden alfabético

#### Scenario: Extensión que repite un campo tipado

- **GIVEN** `extensions.claude` con `name`
- **WHEN** se planea
- **THEN** el diagnóstico es `target.claude.typed_field_in_extensions`

### Requirement: Recursos que piden permisos

Hydor MUST generar una skill, un command o un agent que ejecuta comandos o amplía permisos, y declarar cada concesión con su texto exacto.

#### Scenario: Skill con hooks

- **GIVEN** una skill con `extensions.claude.hooks`
- **WHEN** se planea
- **THEN** el plan contiene la skill con una concesión `runs_command` por comando

#### Scenario: Comando incrustado

- **GIVEN** una skill cuyo cuerpo tiene una línea que empieza por un comando incrustado de Claude Code
- **WHEN** se planea
- **THEN** la concesión `runs_command` muestra ese comando

#### Scenario: Herramientas de solo lectura

- **GIVEN** una skill con `allowed-tools: Read, Grep`
- **WHEN** se planea
- **THEN** no tiene concesiones

### Requirement: Destinos sin colisión

Hydor MUST rechazar dos destinos generados que sean iguales o solo difieran en mayúsculas.

#### Scenario: Assets que chocan en Windows

- **GIVEN** una skill con `Guide.md` y `guide.md`
- **WHEN** se planea en cualquier sistema
- **THEN** el diagnóstico `target.destination_collision` nombra los dos

### Requirement: Rule en Claude Code

Hydor MUST generar cada rule en `.claude/rules/<nombre>.md`, con `paths` en el frontmatter solo si tiene rutas.

#### Scenario: Con rutas

- **GIVEN** una rule con dos rutas y una descripción
- **WHEN** se planea
- **THEN** el frontmatter contiene `paths` con las dos, en su orden, y no contiene `description`

#### Scenario: Sin rutas

- **GIVEN** una rule sin rutas
- **WHEN** se planea
- **THEN** el archivo es solo el cuerpo, sin frontmatter

### Requirement: Command en Claude Code

Hydor MUST generar cada command en `.claude/commands/<nombre>.md`, con `description` y `argument-hint` si los tiene.

#### Scenario: Command completo

- **GIVEN** un command con descripción y pista de argumentos
- **WHEN** se planea
- **THEN** su frontmatter contiene `description` y `argument-hint`, en ese orden

#### Scenario: Campo que no admite

- **GIVEN** un command con `extensions.claude.paths`
- **WHEN** se planea
- **THEN** el diagnóstico es `target.claude.unsupported_field`

### Requirement: Nombre de invocación único

Hydor MUST rechazar una skill y un command con el mismo nombre, aunque vengan de packs distintos.

#### Scenario: Mismo nombre

- **GIVEN** `harness:skill/review` y `context:command/review`
- **WHEN** se planea
- **THEN** el diagnóstico `target.claude.name_collision` nombra los dos

### Requirement: Agent en Claude Code

Hydor MUST generar cada agent en `.claude/agents/<nombre>.md`, con las skills como lista de nombres cortos.

#### Scenario: Agent con skills

- **GIVEN** un agent que referencia `context:skill/review`
- **WHEN** se planea
- **THEN** su frontmatter contiene `skills: ["review"]`

#### Scenario: Skill que no se puede precargar

- **GIVEN** un agent que referencia una skill con `invocation.model: false`
- **WHEN** se planea
- **THEN** el aviso `target.claude.skill_not_preloadable` nombra los dos y el plan sigue

#### Scenario: Modo de permisos

- **GIVEN** un agent con `extensions.claude.permissionMode: plan`, y otro con `bypassPermissions`
- **WHEN** se planea
- **THEN** el primero no tiene concesiones y el segundo tiene una `widens_permissions` con `permissionMode: bypassPermissions`

#### Scenario: Servidores en línea

- **GIVEN** un agent con `extensions.claude.mcpServers`
- **WHEN** se planea
- **THEN** el diagnóstico es `target.claude.typed_field_in_extensions`

### Requirement: Hook en Claude Code

Hydor MUST añadir cada hook al arreglo de su evento, en el archivo que indica `hooks_file`, y sus assets en `.claude/hydor/<pack>/<hook>/`.

#### Scenario: Forma exec con asset

- **GIVEN** un hook `check-secrets` del pack `harness`, con `program = "bash"` y `args = ["${pack_root}/check.sh"]`
- **WHEN** se planea
- **THEN** la entrada tiene `command: "bash"` y `args` con `${CLAUDE_PROJECT_DIR}/.claude/hydor/harness/check-secrets/check.sh`

#### Scenario: Forma shell con ruta

- **GIVEN** un hook shell que usa `${project_dir}`
- **WHEN** se planea
- **THEN** la ruta va entre comillas dobles, para que funcione con espacios

#### Scenario: Evento propio de Claude Code

- **GIVEN** un hook con `event = "stop"` y `extensions.claude.event = "SubagentStop"`
- **WHEN** se planea
- **THEN** la entrada va en `/hooks/SubagentStop`

#### Scenario: Siempre es una concesión

- **GIVEN** cualquier hook
- **WHEN** se planea
- **THEN** su concesión `runs_command` muestra el comando completo, tal como se ejecutará

### Requirement: Hooks portables

Hydor MUST rechazar lo que no puede funcionar y avisar de lo que falla en algún sistema.

#### Scenario: Variable sin shell

- **GIVEN** un hook shell con `${env:TOKEN}` y sin `shell`
- **WHEN** se planea
- **THEN** el diagnóstico es `validate.shell_required_for_env`

#### Scenario: Variable en forma exec

- **GIVEN** un hook exec con `${env:TOKEN}` en `args`
- **WHEN** se planea
- **THEN** el diagnóstico es `validate.env_in_exec`

#### Scenario: Script como programa

- **GIVEN** un hook exec con `program = "${pack_root}/check.sh"`
- **WHEN** se planea
- **THEN** el aviso `validate.exec_script_not_portable` propone usar el intérprete

#### Scenario: Matcher que se ignora

- **GIVEN** un hook de `stop` con `matcher`
- **WHEN** se planea
- **THEN** aparece el aviso `target.claude.matcher_ignored`

### Requirement: Servidor MCP en Claude Code

Hydor MUST escribir cada servidor en `/mcpServers/<nombre>` de `.mcp.json`, con su `type` y las variables como `${VAR}`.

#### Scenario: Servidor HTTP

- **GIVEN** un servidor HTTP con una cabecera `Bearer ${env:EXAMPLE_TOKEN}`
- **WHEN** se planea
- **THEN** la clave contiene `"type": "http"`, la URL y la cabecera `Bearer ${EXAMPLE_TOKEN}`

#### Scenario: Ruta del proyecto

- **GIVEN** un servidor stdio con `args = ["${project_dir}/data"]`
- **WHEN** se planea
- **THEN** el argumento es `${CLAUDE_PROJECT_DIR:-.}/data`

#### Scenario: Literal que no se puede escribir

- **GIVEN** un argumento con `$${X}`
- **WHEN** se planea
- **THEN** el diagnóstico es `target.claude.literal_placeholder_in_mcp`

#### Scenario: Siempre es una concesión

- **GIVEN** un servidor HTTP y otro stdio
- **WHEN** se planea
- **THEN** las concesiones muestran la URL de uno y el comando con sus argumentos del otro
