## ADDED Requirements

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
