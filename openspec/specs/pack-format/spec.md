# pack-format Specification

## Purpose
Define cómo lee Hydor una carpeta de pack y sus recursos, según el formato de `docs/specs/pack.md`, y qué contenido rechaza por seguridad.

## Requirements

### Requirement: Lectura de skills

Hydor MUST leer cada carpeta de `skills/` como una skill, con `SKILL.md` como contenido y los demás archivos como assets.

#### Scenario: Skill con un asset

- **GIVEN** `skills/review/SKILL.md` y `skills/review/checklist.md`
- **WHEN** se lee el pack `harness`
- **THEN** existe el recurso `harness:skill/review` con un asset `checklist.md`

#### Scenario: Carpeta sin `SKILL.md`

- **GIVEN** `skills/review/checklist.md` y ningún `SKILL.md`
- **WHEN** se lee el pack
- **THEN** el diagnóstico `pack.missing_skill_file` nombra la carpeta

#### Scenario: Nombre distinto de la carpeta

- **GIVEN** `skills/review/SKILL.md` con `name: revisar`
- **WHEN** se lee el pack
- **THEN** el diagnóstico `pack.name_mismatch` señala la posición de `name`

### Requirement: Campos obligatorios y estrictos

Hydor MUST exigir `description` en una skill y rechazar los campos desconocidos fuera de `extensions`.

#### Scenario: Falta la descripción

- **GIVEN** un `SKILL.md` sin `description`
- **WHEN** se lee el pack
- **THEN** el diagnóstico `pack.missing_field` nombra `description` y el recurso

#### Scenario: Frontmatter que no es YAML

- **GIVEN** un `SKILL.md` con `name: [a`
- **WHEN** se lee el pack
- **THEN** el diagnóstico `pack.invalid_frontmatter` lleva la línea y la columna dentro del archivo, contando las del delimitador

#### Scenario: Varios errores

- **GIVEN** dos skills, cada una con un error distinto
- **WHEN** se lee el pack
- **THEN** se reportan los dos en una sola ejecución, ordenados por archivo

### Requirement: Normalización

Hydor MUST tratar igual un pack con saltos `CRLF` y el mismo pack con `LF`, y copiar los binarios sin cambios.

#### Scenario: Pack editado en Windows

- **GIVEN** dos copias de un pack que solo difieren en los saltos de línea
- **WHEN** se planea con cada una
- **THEN** `plan_hash` es el mismo

#### Scenario: Asset binario

- **GIVEN** un asset con bytes `NUL` y secuencias `CRLF`
- **WHEN** se lee el pack
- **THEN** su contenido no cambia

### Requirement: Rutas seguras

Hydor MUST rechazar un pack con enlaces simbólicos, rutas que no cumplen `RelPath` o nombres reservados.

#### Scenario: Enlace simbólico

- **GIVEN** un asset que es un enlace a un archivo de fuera del pack
- **WHEN** se lee el pack
- **THEN** el diagnóstico es `pack.symlink` y no se lee el destino

#### Scenario: Nombre reservado

- **GIVEN** un asset `CLAUDE.md`, `claude.md`, `NUL.txt` o `.claude/settings.json`
- **WHEN** se lee el pack
- **THEN** el diagnóstico es `pack.reserved_name`

### Requirement: Límites de tamaño

Hydor MUST detenerse antes de leer más de 5.000 archivos, 10 MiB en un archivo o 50 MiB en un pack.

#### Scenario: Archivo demasiado grande

- **GIVEN** un asset de 10 MiB y un byte
- **WHEN** se lee el pack
- **THEN** el diagnóstico `pack.limit_exceeded` nombra el archivo y el límite, y su contenido no se carga

#### Scenario: En el límite

- **GIVEN** un asset de exactamente 10 MiB
- **WHEN** se lee el pack
- **THEN** se acepta

#### Scenario: Carpetas ajenas

- **GIVEN** un pack con `.git/` y `node_modules/` de cualquier tamaño
- **WHEN** se lee el pack
- **THEN** no se recorren ni cuentan para los límites ni para el hash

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
