## ADDED Requirements

### Requirement: Lectura de agents

Hydor MUST leer cada archivo `agents/<nombre>.md` como un agent, con `description` obligatoria y un cuerpo que no puede estar vacío.

#### Scenario: Agent completo

- **GIVEN** `agents/reviewer.md` con `model: sonnet` y `skills: [review]`
- **WHEN** se lee el pack
- **THEN** existe el agent `reviewer` con ese modelo, esa referencia y su prompt

#### Scenario: Sin prompt

- **GIVEN** un agent con frontmatter y sin cuerpo
- **WHEN** se lee el pack
- **THEN** el diagnóstico `pack.empty_body` nombra el archivo

#### Scenario: Nombre distinto del archivo

- **GIVEN** `agents/reviewer.md` con `name: revisor`
- **WHEN** se lee el pack
- **THEN** el diagnóstico es `pack.name_mismatch`
