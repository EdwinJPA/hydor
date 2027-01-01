# source-resolution Specification

## Purpose
Define de dónde salen los packs, cómo se fija su versión para todo el equipo y cuándo se actualiza.

## Requirements

### Requirement: Fijar la versión

El primer `sync` MUST guardar en `hydor.lock` el commit completo y el hash del contenido de cada fuente git, y los siguientes MUST usar ese commit.

#### Scenario: Tag movido

- **GIVEN** un `hydor.lock` y un tag que después apunta a otro commit
- **WHEN** otra persona ejecuta `hydor sync` con la caché vacía
- **THEN** obtiene el contenido del commit del lock

#### Scenario: Manifiesto que cambia de tag

- **GIVEN** un proyecto sincronizado en `v1`
- **WHEN** el manifiesto pasa a `v2` y se ejecuta `hydor sync`
- **THEN** se resuelve solo esa fuente y el lock guarda el commit nuevo

#### Scenario: Rama

- **GIVEN** una fuente con `branch = "main"` y commits nuevos en el remoto
- **WHEN** se ejecuta `hydor sync` con un lock existente
- **THEN** se usa el commit del lock

### Requirement: Actualizar a propósito

`hydor update [pack]` MUST volver a resolver tags y ramas y cambiar solo `hydor.lock`.

#### Scenario: Un solo pack

- **GIVEN** dos fuentes con versiones nuevas
- **WHEN** se ejecuta `hydor update harness`
- **THEN** cambia solo la entrada de `harness` y ningún otro archivo

#### Scenario: Pack desconocido

- **WHEN** se ejecuta `hydor update nada`
- **THEN** termina con código 1 y `source.unknown_pack`

### Requirement: Contenido verificado

Hydor MUST rechazar el contenido de un commit cuyo hash no coincide con el del lock.

#### Scenario: Caché alterada

- **GIVEN** un archivo modificado dentro de la caché
- **WHEN** se ejecuta `hydor sync`
- **THEN** se vuelve a leer del repositorio y el resultado es el correcto

#### Scenario: Lock que contradice al manifiesto

- **GIVEN** un manifiesto con un `rev` y un lock con otro commit
- **WHEN** se ejecuta `hydor sync`
- **THEN** se usa el `rev` del manifiesto y el lock se actualiza

#### Scenario: Lock alterado

- **GIVEN** un `hydor.lock` con otro hash para el mismo commit
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 1 y `source.hash_mismatch`

### Requirement: Mismos bytes en cualquier sistema

Hydor MUST leer el contenido guardado en git sin aplicar conversiones de fin de línea, atributos ni filtros.

#### Scenario: Conversión activada

- **GIVEN** un repositorio con `*.md text eol=crlf` y una máquina con `core.autocrlf = true`
- **WHEN** se resuelve la fuente
- **THEN** el hash es el mismo que en una máquina sin esa configuración

### Requirement: Fuentes no confiables

Hydor MUST NOT ejecutar nada del repositorio ni aceptar un transporte fuera de `https`, `ssh` y `file`.

#### Scenario: Transporte que ejecuta comandos

- **GIVEN** `git = "ext::sh -c id"`, o una URL que empieza por `-`
- **WHEN** se carga el manifiesto
- **THEN** termina con código 1 y `manifest.invalid_url`, sin ejecutar git

#### Scenario: Proyecto que parece un repositorio

- **GIVEN** un proyecto clonado con `HEAD`, `config`, `objects/` y `refs/`, cuya configuración ejecuta un comando
- **WHEN** se ejecuta `hydor plan` dentro de él
- **THEN** el comando no se ejecuta

#### Scenario: Árbol sin fin

- **GIVEN** un repositorio de pocos bytes con un billón de rutas
- **WHEN** se resuelve
- **THEN** el diagnóstico es `pack.limit_exceeded`, sin leerlas todas

#### Scenario: Enlace simbólico en el repositorio

- **GIVEN** un pack con un symlink o un submódulo en `skills/`
- **WHEN** se resuelve
- **THEN** el diagnóstico es `pack.symlink` o `pack.submodule`

#### Scenario: Puntero de LFS

- **GIVEN** un asset guardado con Git LFS
- **WHEN** se resuelve
- **THEN** el diagnóstico es `pack.lfs_pointer`

### Requirement: Fallos comprensibles

Hydor MUST distinguir los motivos por los que una fuente no se puede resolver.

#### Scenario: Commit que ya no existe

- **GIVEN** un lock cuyo commit desapareció del remoto y una caché vacía
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 1 y `source.commit_missing`, que propone `hydor update <pack>`, y no usa otro commit

#### Scenario: Sin git

- **GIVEN** un sistema sin `git` y una fuente que no está en la caché
- **WHEN** se ejecuta `hydor plan`
- **THEN** el diagnóstico es `source.git_not_found`

### Requirement: Sin conexión

Con las fuentes en la caché y en el lock, `plan`, `sync`, `status` y `clean` MUST funcionar sin ejecutar git.

#### Scenario: Segundo uso sin red

- **GIVEN** un proyecto sincronizado y un remoto que ya no existe
- **WHEN** se ejecuta `hydor plan`
- **THEN** termina con código 0
