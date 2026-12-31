## ADDED Requirements

### Requirement: Limpiar lo generado

`hydor clean` MUST borrar todo lo que creó Hydor, sus carpetas vacías y `.hydor/`, y no tocar nada más.

#### Scenario: Proyecto con archivos del usuario

- **GIVEN** un proyecto con skills propias, sincronizado después
- **WHEN** se ejecuta `hydor clean`
- **THEN** el árbol es idéntico al de antes del primer `sync`, salvo `hydor.lock`

#### Scenario: Nada que limpiar

- **GIVEN** un proyecto sin `.hydor/`
- **WHEN** se ejecuta `hydor clean`
- **THEN** informa de que no hay nada gestionado y termina con código 0

### Requirement: Conservar al limpiar

`hydor clean` MUST conservar y nombrar lo adoptado y lo editado a mano, salvo con `--force`.

#### Scenario: Archivo editado

- **GIVEN** un archivo generado que el usuario editó
- **WHEN** se ejecuta `hydor clean`
- **THEN** se conservan ese archivo y los demás de su recurso, aparecen con el motivo `edited` y siguen registrados en el state

#### Scenario: Limpieza forzada posterior

- **GIVEN** el proyecto del escenario anterior
- **WHEN** se ejecuta `hydor clean --force`
- **THEN** todos se borran y `.hydor/` desaparece

### Requirement: Forzar lo gestionado

`sync --force` MUST sobrescribir los archivos registrados que se editaron a mano, y MUST NOT tocar los que no son de Hydor.

#### Scenario: Edición y conflicto a la vez

- **GIVEN** un archivo generado y editado, y otro destino con contenido ajeno
- **WHEN** se ejecuta `hydor sync --force`
- **THEN** termina con código 3 por el conflicto y no cambia ninguno de los dos

### Requirement: Forzar un destino

`sync --force=<destino>` MUST sobrescribir solo el destino que nombra, sea una edición o un conflicto.

#### Scenario: Resolver un conflicto

- **GIVEN** un destino con contenido ajeno
- **WHEN** se ejecuta `hydor sync --force=.claude/skills/review/SKILL.md`
- **THEN** se escribe la versión del pack con origen `created` y termina con código 0

#### Scenario: Destino que no está en el plan

- **WHEN** se ejecuta `hydor sync --force=.claude/nada.md`
- **THEN** termina con código 1 y `cli.unknown_destination`, sin escribir nada

#### Scenario: Destino bloqueado

- **GIVEN** un destino bajo un enlace simbólico
- **WHEN** se fuerza ese destino
- **THEN** sigue siendo `fs.blocked_path`
