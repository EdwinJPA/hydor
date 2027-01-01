# project-manifest Specification

## Purpose
Define cómo se carga `hydor.toml` y qué errores recibe el usuario cuando no es válido, según el formato de `docs/specs/manifest.md`.

## Requirements

### Requirement: Carga del manifiesto

Hydor MUST leer `hydor.toml` de la raíz del proyecto, que es el directorio actual o el de `--project`.

#### Scenario: Proyecto con manifiesto

- **GIVEN** una carpeta con un `hydor.toml` válido
- **WHEN** se ejecuta `hydor plan --project <carpeta>` desde otro sitio
- **THEN** se usa ese manifiesto y las fuentes `path` se resuelven desde su carpeta

#### Scenario: Sin manifiesto

- **WHEN** se ejecuta `hydor plan` en una carpeta sin `hydor.toml`
- **THEN** termina con código 1 y el diagnóstico `manifest.not_found`, que sugiere crearlo

### Requirement: Claves estrictas

Hydor MUST rechazar cualquier clave que el formato no define, con su posición.

#### Scenario: Clave mal escrita

- **GIVEN** un manifiesto con `[project]` y `target = ["claude"]`
- **WHEN** se carga
- **THEN** el diagnóstico `manifest.unknown_key` señala el archivo, la línea y la columna de `target`

#### Scenario: Opción de target desconocida

- **GIVEN** `[targets.claude]` con `modo = "loose"`
- **WHEN** se carga
- **THEN** el diagnóstico `target.claude.unknown_option` señala la posición de `modo`

### Requirement: Versión del formato

Hydor MUST exigir `schema_version` y rechazar una versión mayor que la que soporta.

#### Scenario: Versión futura

- **GIVEN** `schema_version = 2`
- **WHEN** se carga
- **THEN** el diagnóstico `manifest.unsupported_version` sugiere actualizar Hydor

### Requirement: Targets válidos

Hydor MUST exigir al menos un target, sin duplicados, y que todos estén incluidos en el binario.

#### Scenario: Target desconocido

- **GIVEN** `targets = ["codex"]`
- **WHEN** se carga
- **THEN** el diagnóstico `manifest.unknown_target` nombra los targets disponibles

#### Scenario: Lista vacía o repetida

- **GIVEN** `targets = []`, o `targets = ["claude", "claude"]`
- **WHEN** se carga
- **THEN** termina con código 1 y el diagnóstico `manifest.invalid_targets`

### Requirement: Fuentes git

Hydor MUST exigir en cada fuente exactamente una forma, `path` o `git`, y en una git exactamente uno de `tag`, `rev` o `branch`.

#### Scenario: Dos referencias

- **GIVEN** una fuente con `tag` y `branch`
- **WHEN** se carga el manifiesto
- **THEN** el diagnóstico `manifest.invalid_source` señala su posición

#### Scenario: Credenciales en la URL

- **GIVEN** `git = "https://ana:secreto@example.com/x.git"`
- **WHEN** se carga el manifiesto
- **THEN** el diagnóstico `manifest.url_with_credentials` no muestra `secreto`

#### Scenario: Usuario de ssh

- **GIVEN** `git = "git@github.com:tu-org/context.git"`
- **WHEN** se carga el manifiesto
- **THEN** se acepta

#### Scenario: Sin cifrar

- **GIVEN** una URL `http://`
- **WHEN** se carga el manifiesto
- **THEN** el diagnóstico es `manifest.invalid_url`

### Requirement: Capas personales

Hydor MUST combinar la configuración de usuario, la del proyecto y `hydor.local.toml`, con preferencia por la más específica.

#### Scenario: Perfil local

- **GIVEN** un manifiesto con `profile = "backend"` y un `hydor.local.toml` con `profile = "frontend"`
- **WHEN** se ejecuta `hydor plan`
- **THEN** se usa `frontend`

#### Scenario: Orden completo

- **GIVEN** `hooks_file` distinto en las tres capas
- **WHEN** se ejecuta `hydor plan`
- **THEN** gana el de `hydor.local.toml`; sin él, el del proyecto

#### Scenario: Perfil de usuario que el proyecto no tiene

- **GIVEN** una configuración de usuario con `profile = "mio"` y un proyecto sin ese perfil
- **WHEN** se ejecuta `hydor plan`
- **THEN** termina con código 0 y una nota, y no se usa ningún perfil

#### Scenario: Opción por ejecución

- **GIVEN** un perfil en cada capa
- **WHEN** se ejecuta `hydor plan --profile backend`
- **THEN** se usa `backend`

### Requirement: Límites de las capas

Hydor MUST rechazar en las capas de usuario y local cualquier clave distinta de `schema_version`, `project.profile` y `[targets.*]`.

#### Scenario: Fuente en la capa local

- **GIVEN** un `hydor.local.toml` con `[sources]`
- **WHEN** se carga
- **THEN** el diagnóstico `manifest.not_allowed_in_layer` señala ese archivo y su posición
