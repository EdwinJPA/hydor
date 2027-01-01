## ADDED Requirements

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
