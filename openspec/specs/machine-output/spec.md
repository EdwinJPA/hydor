# machine-output Specification

## Purpose
Define el contrato de Hydor con otras herramientas: salida JSON, diagnósticos con código estable y códigos de salida, según `docs/specs/cli.md`.

## Requirements

### Requirement: Un solo documento

Con `--json`, Hydor MUST escribir en `stdout` un único documento JSON con el sobre común, también si el comando falla.

#### Scenario: Plan correcto

- **WHEN** se ejecuta `hydor plan --json`
- **THEN** `stdout` contiene un objeto con `schema_version`, `hydor_version`, `command`, `ok`, `data` y `diagnostics`

#### Scenario: Error antes de planear

- **GIVEN** un `hydor.toml` que no es TOML válido
- **WHEN** se ejecuta `hydor plan --json`
- **THEN** `ok` es `false`, `data` es `null`, hay un diagnóstico con posición y termina con código 1

#### Scenario: Argumentos incorrectos

- **WHEN** se ejecuta `hydor plan --json --nope`
- **THEN** `stdout` contiene el sobre con el diagnóstico `cli.usage` y termina con código 1

### Requirement: Diagnósticos estables

Cada diagnóstico MUST llevar severidad, código y mensaje, y ayuda si es un error; si nace de un archivo, también su posición.

#### Scenario: Catálogo de códigos

- **WHEN** se compara el catálogo de códigos con el registrado
- **THEN** cualquier código añadido, quitado o cambiado es visible

### Requirement: Texto sin color

Hydor MUST expresar cada acción con un signo además del color y omitir el color con `NO_COLOR`, `--no-color` o una salida que no es terminal.

#### Scenario: Salida redirigida

- **WHEN** se ejecuta `hydor plan` con la salida en un archivo
- **THEN** no contiene secuencias de escape

### Requirement: Texto de terceros

Hydor MUST escapar los caracteres de control que procedan de un pack antes de mostrarlos.

#### Scenario: Descripción con secuencias de terminal

- **GIVEN** una descripción con `ESC[2J`
- **WHEN** se muestra en texto
- **THEN** aparece como `\u{1b}[2J`
