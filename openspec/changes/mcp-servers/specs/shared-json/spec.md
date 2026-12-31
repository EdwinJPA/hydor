## ADDED Requirements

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
