# project-setup Specification

## Purpose
Permite crear un proyecto de Hydor y añadirle packs sin escribir el manifiesto a mano.

## Requirements

### Requirement: Crear el manifiesto

`hydor init` MUST crear un `hydor.toml` válido y mínimo, y MUST NOT sobrescribir uno existente.

#### Scenario: Carpeta vacía

- **WHEN** se ejecuta `hydor init` en una carpeta vacía
- **THEN** existe un `hydor.toml` con el target `claude`, `hydor plan` lo acepta y la salida propone `hydor add`

#### Scenario: Ya existe

- **GIVEN** un `hydor.toml`
- **WHEN** se ejecuta `hydor init`
- **THEN** termina con código 1 y `manifest.already_exists`, y el archivo no cambia

### Requirement: Añadir una fuente

`hydor add <fuente>` MUST resolver la fuente y, solo si es un pack válido, añadirla a `[sources]` conservando el resto del archivo.

#### Scenario: Carpeta local

- **GIVEN** un `hydor.toml` con comentarios
- **WHEN** se ejecuta `hydor add ../schemas`
- **THEN** contiene `schemas = { path = "../schemas" }` y los comentarios siguen ahí

#### Scenario: Repositorio git

- **WHEN** se ejecuta `hydor add https://example.com/hydor-harness.git --tag v1.4.0 --name harness`
- **THEN** contiene la fuente `harness` con esa URL y ese tag

#### Scenario: Git sin referencia

- **WHEN** se ejecuta `hydor add https://example.com/x.git`
- **THEN** termina con código 1 y `cli.missing_reference`, cuya ayuda muestra los últimos tags si los hay

#### Scenario: No es un pack

- **WHEN** se ejecuta `hydor add ../otra-cosa` y no contiene `hydor-pack.toml`
- **THEN** termina con código 1 y `pack.missing_manifest`, y `hydor.toml` no cambia

#### Scenario: Credenciales

- **WHEN** se ejecuta `hydor add https://ana:secreto@example.com/x.git --tag v1`
- **THEN** termina con código 1 y `manifest.url_with_credentials`, sin mostrar `secreto`

#### Scenario: Nombre repetido

- **GIVEN** una fuente `schemas`
- **WHEN** se ejecuta `hydor add ../otro/schemas`
- **THEN** termina con código 1 y `manifest.duplicate_source`, que propone `--name`
