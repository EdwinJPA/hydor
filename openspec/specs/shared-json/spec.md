# shared-json Specification

## Purpose
Define cómo añade, actualiza y quita Hydor sus entradas en archivos JSON que también editan el usuario y Claude Code.

## Requirements

### Requirement: Conservar lo ajeno

Hydor MUST cambiar solo sus entradas y conservar claves, orden, comentarios, sangría y saltos de línea del resto.

#### Scenario: Archivo con hooks del usuario

- **GIVEN** un `settings.local.json` con cuatro espacios de sangría, permisos, comentarios y un hook propio en `PostToolUse`
- **WHEN** se sincroniza un pack con otro hook en `PostToolUse`
- **THEN** la única diferencia es la entrada nueva, detrás de la del usuario y con cuatro espacios

#### Scenario: Comentario dentro de lo gestionado

- **GIVEN** un hook de Hydor en el que el usuario escribió un comentario
- **WHEN** el pack cambia ese hook, o se ejecuta `hydor clean`
- **THEN** no se cambia ni se quita, y se avisa como de cualquier edición a mano

#### Scenario: Limpiar

- **GIVEN** el proyecto del escenario anterior
- **WHEN** se ejecuta `hydor clean`
- **THEN** el archivo es idéntico al original

#### Scenario: Archivo creado por Hydor

- **GIVEN** un proyecto sin `settings.local.json`
- **WHEN** se ejecuta `hydor sync` y después `hydor clean`
- **THEN** el archivo no existe

### Requirement: Entradas sin identificador

Hydor MUST reconocer sus entradas por su contenido, sin distinguir formato, y quitar como máximo una por registro.

#### Scenario: Entrada idéntica del usuario

- **GIVEN** un hook de Hydor y otro igual que añadió el usuario después
- **WHEN** se ejecuta `hydor clean`
- **THEN** queda exactamente uno

#### Scenario: El usuario cambia el formato

- **GIVEN** un archivo que el usuario vuelve a formatear
- **WHEN** se ejecuta `hydor sync`
- **THEN** no hay cambios

#### Scenario: Entrada editada

- **GIVEN** un hook de Hydor al que el usuario cambió el comando
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 3 y `fs.entry_missing`, que muestra las entradas sin dueño, y no añade un segundo hook

### Requirement: Archivo no válido

Hydor MUST detenerse, sin escribir nada, si un archivo compartido no se entiende o tiene otro tipo donde espera un objeto o un arreglo.

#### Scenario: Marcas de conflicto de git

- **GIVEN** un `settings.json` con `<<<<<<<`
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 3 y `fs.invalid_json`, con línea y columna

#### Scenario: Falta el contenedor

- **GIVEN** un archivo que solo tiene `permissions`
- **WHEN** se sincroniza un hook
- **THEN** se crean `hooks` y su evento

### Requirement: Claves de objeto

Hydor MUST ser dueño solo de las claves que registró dentro de un objeto compartido, y detenerse si una clave ajena tiene el mismo nombre y otro contenido.

#### Scenario: Servidor del equipo con otro nombre

- **GIVEN** un `.mcp.json` con el servidor `github`
- **WHEN** se sincroniza el servidor `db`
- **THEN** `github` no cambia ni un byte y `db` va detrás

#### Scenario: Mismo nombre y otro contenido

- **GIVEN** un `.mcp.json` con un `db` distinto que escribió el equipo
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 3 y `fs.conflict`, que nombra `.mcp.json#/mcpServers/db`

#### Scenario: Compañero que ya lo commiteó

- **GIVEN** un clon cuyo `.mcp.json` ya contiene el `db` que generaría Hydor
- **WHEN** se ejecuta `hydor sync` y se aprueba
- **THEN** termina con código 0, el archivo no cambia y `db` queda adoptado
