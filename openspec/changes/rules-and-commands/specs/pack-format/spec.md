## ADDED Requirements

### Requirement: Lectura de rules

Hydor MUST leer cada archivo `rules/<nombre>.md` como una rule, con frontmatter opcional.

#### Scenario: Rule limitada por rutas

- **GIVEN** `rules/arquitectura.md` con `paths: ["src/domain/**"]`
- **WHEN** se lee el pack `schemas`
- **THEN** existe `schemas:rule/arquitectura` con esa ruta

#### Scenario: Rule sin frontmatter

- **GIVEN** un `.md` que empieza directamente por el texto
- **WHEN** se lee el pack
- **THEN** es una rule sin rutas y con ese cuerpo

#### Scenario: Patrón de ruta no válido

- **GIVEN** `paths` con una cadena vacía, `/etc/**` o `../x`
- **WHEN** se lee el pack
- **THEN** el diagnóstico `pack.invalid_glob` señala su posición

### Requirement: Lectura de commands

Hydor MUST leer cada archivo `commands/<nombre>.md` como un command.

#### Scenario: Command con pista de argumentos

- **GIVEN** `commands/release-notes.md` con `argument_hint: "[tag]"`
- **WHEN** se lee el pack
- **THEN** existe el command con esa pista y su cuerpo conserva `$ARGUMENTS`

#### Scenario: Archivo en una subcarpeta

- **GIVEN** `commands/git/commit.md`
- **WHEN** se lee el pack
- **THEN** el diagnóstico `pack.unexpected_file` nombra la ruta
