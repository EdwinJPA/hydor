## Purpose

Define cómo distingue Hydor lo que generó de lo que pertenece al usuario, y qué hace cuando coinciden en el mismo destino.

## ADDED Requirements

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
