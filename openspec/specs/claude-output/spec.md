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

Hydor MUST rechazar una skill que ejecute comandos o amplíe permisos, y cualquier campo de `extensions.claude` fuera de la lista de inofensivos.

#### Scenario: Skill con hooks

- **GIVEN** una skill con `extensions.claude.hooks`
- **WHEN** se planea
- **THEN** termina con código 1 y el diagnóstico `target.claude.needs_trust`

#### Scenario: Comando incrustado

- **GIVEN** una skill cuyo cuerpo tiene una línea que empieza por un comando incrustado de Claude Code
- **WHEN** se planea
- **THEN** el diagnóstico `target.claude.needs_trust` muestra ese comando

#### Scenario: Herramientas de solo lectura

- **GIVEN** una skill con `allowed-tools: Read, Grep`
- **WHEN** se planea
- **THEN** se acepta sin diagnósticos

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
- **THEN** el primero se acepta y el segundo es `target.claude.needs_trust`

#### Scenario: Servidores en línea

- **GIVEN** un agent con `extensions.claude.mcpServers`
- **WHEN** se planea
- **THEN** el diagnóstico es `target.claude.typed_field_in_extensions`
