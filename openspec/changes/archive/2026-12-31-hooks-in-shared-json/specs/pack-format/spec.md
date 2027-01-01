## ADDED Requirements

### Requirement: Lectura de hooks

Hydor MUST leer `hooks/<nombre>.toml`, o `hooks/<nombre>/hook.toml` con sus assets, y exigir `event` y una sola forma de `run`.

#### Scenario: Forma shell

- **GIVEN** el primer ejemplo de hook de `docs/specs/pack.md`
- **WHEN** se lee el pack
- **THEN** existe el hook con su evento, su comando, su shell y su tiempo límite

#### Scenario: Dos formas a la vez

- **GIVEN** un `[run]` con `command` y `program`
- **WHEN** se lee el pack
- **THEN** el diagnóstico `pack.invalid_run` señala la posición

#### Scenario: Mismo nombre en archivo y carpeta

- **GIVEN** `hooks/check.toml` y `hooks/check/hook.toml`
- **WHEN** se lee el pack
- **THEN** el diagnóstico es `pack.duplicate_resource`

#### Scenario: Tiempo límite cero

- **GIVEN** un hook con `timeout = 0`
- **WHEN** se lee el pack
- **THEN** el diagnóstico es `pack.invalid_timeout`

### Requirement: Placeholders

En los campos que se ejecutan, Hydor MUST aceptar solo `${pack_root}`, `${project_dir}` y `${env:VAR}`, y tratar `$${` como un `${` literal.

#### Scenario: Placeholder desconocido

- **GIVEN** `command = "echo ${home}"`
- **WHEN** se lee el pack
- **THEN** el diagnóstico `pack.unknown_placeholder` lo señala y su ayuda explica `$${`

#### Scenario: Asset que no existe

- **GIVEN** `args = ["${pack_root}/check.sh"]` y ningún `check.sh`
- **WHEN** se lee el pack
- **THEN** el diagnóstico es `pack.missing_asset`

#### Scenario: Cuerpo de Markdown

- **GIVEN** una skill cuyo cuerpo contiene `${HOME}`
- **WHEN** se lee el pack
- **THEN** es texto normal
