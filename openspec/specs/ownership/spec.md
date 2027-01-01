# ownership Specification

## Purpose
Define cómo distingue Hydor lo que generó de lo que pertenece al usuario, y qué hace cuando coinciden en el mismo destino.

## Requirements

### Requirement: Conflicto con contenido ajeno

Hydor MUST detenerse sin escribir nada si un destino existe, no está registrado y difiere de lo que generaría.

#### Scenario: Skill propia del usuario

- **GIVEN** un `.claude/skills/review/SKILL.md` del usuario y un pack con la skill `review`
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 3 y `fs.conflict`, y no cambia ningún archivo, tampoco los que no tenían conflicto

### Requirement: Adopción

Hydor MUST registrar como adoptado, sin escribirlo, un destino que ya tiene el contenido deseado.

#### Scenario: State perdido

- **GIVEN** un proyecto sincronizado al que se le borra `.hydor/`
- **WHEN** se ejecuta `hydor sync` con los mismos packs
- **THEN** termina con código 0, ningún archivo cambia y el state los registra con origen `adopted`

#### Scenario: Lo adoptado deja de desearse

- **GIVEN** un archivo adoptado cuya skill desaparece del pack
- **WHEN** se ejecuta `hydor sync`
- **THEN** el archivo se conserva, deja de estar registrado y se avisa con `fs.kept_adopted`

### Requirement: Ediciones manuales

Hydor MUST detenerse sin escribir nada si un archivo registrado difiere de lo registrado y de lo deseado.

#### Scenario: Edición y pack nuevo

- **GIVEN** un archivo generado que el usuario editó y un pack con una versión nueva
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 3 y `fs.drift`, cuya ayuda explica cómo quedarse con cada versión

#### Scenario: Edición que ya no se desea

- **GIVEN** un archivo generado que el usuario editó y una skill que desaparece del pack
- **WHEN** se ejecuta `hydor sync`
- **THEN** se conservan ese archivo y los demás de la skill, dejan de estar registrados y se avisa una vez con `fs.kept_edited`

#### Scenario: Archivo borrado a mano

- **GIVEN** un archivo generado que el usuario borró
- **WHEN** se ejecuta `hydor sync`
- **THEN** se vuelve a crear

### Requirement: Cambios durante la ejecución

Hydor MUST comprobar cada destino justo antes de tocarlo y detenerse si ya no es lo que observó al planear.

#### Scenario: Edición tras el plan

- **GIVEN** un `sync` que ya calculó el plan
- **WHEN** alguien modifica un destino antes de que se escriba
- **THEN** ese contenido se conserva y termina con código 3 y `plan.changed`

### Requirement: Dentro del proyecto

Hydor MUST NOT escribir ni borrar a través de un enlace simbólico, ni en `CLAUDE.md`, `AGENTS.md`, la memoria de Claude o `~/.claude.json`.

#### Scenario: Carpeta enlazada

- **GIVEN** un proyecto en el que `.claude` es un enlace a otra carpeta
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 3 y `fs.blocked_path`, y la otra carpeta no cambia

### Requirement: State no fiable

Hydor MUST rechazar un state que no entiende o que registra destinos que ningún target generaría.

#### Scenario: State falsificado

- **GIVEN** un `.hydor/state.json` que registra `CLAUDE.md` con su hash real
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 1 y `state.foreign_destination`, y `CLAUDE.md` no cambia

#### Scenario: Diario falsificado

- **GIVEN** un state cuyo diario nombra `src/main.rs` como archivo temporal
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 1 y `state.foreign_destination`, y `src/main.rs` sigue ahí

#### Scenario: State ilegible

- **GIVEN** un `.hydor/state.json` que no es JSON
- **WHEN** se ejecuta cualquier comando que lo lee
- **THEN** termina con código 1 y `state.invalid`, y el archivo no se sobrescribe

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
