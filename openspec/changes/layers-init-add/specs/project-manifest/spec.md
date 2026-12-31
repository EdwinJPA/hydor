## ADDED Requirements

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
