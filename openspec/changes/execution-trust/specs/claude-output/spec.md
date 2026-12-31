## MODIFIED Requirements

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
