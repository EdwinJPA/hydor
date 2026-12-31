## ADDED Requirements

### Requirement: Servidor MCP en Claude Code

Hydor MUST escribir cada servidor en `/mcpServers/<nombre>` de `.mcp.json`, con su `type` y las variables como `${VAR}`.

#### Scenario: Servidor HTTP

- **GIVEN** un servidor HTTP con una cabecera `Bearer ${env:EXAMPLE_TOKEN}`
- **WHEN** se planea
- **THEN** la clave contiene `"type": "http"`, la URL y la cabecera `Bearer ${EXAMPLE_TOKEN}`

#### Scenario: Ruta del proyecto

- **GIVEN** un servidor stdio con `args = ["${project_dir}/data"]`
- **WHEN** se planea
- **THEN** el argumento es `${CLAUDE_PROJECT_DIR:-.}/data`

#### Scenario: Literal que no se puede escribir

- **GIVEN** un argumento con `$${X}`
- **WHEN** se planea
- **THEN** el diagnóstico es `target.claude.literal_placeholder_in_mcp`

#### Scenario: Siempre es una concesión

- **GIVEN** un servidor HTTP y otro stdio
- **WHEN** se planea
- **THEN** las concesiones muestran la URL de uno y el comando con sus argumentos del otro
