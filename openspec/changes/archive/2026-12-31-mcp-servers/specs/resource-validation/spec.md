## ADDED Requirements

### Requirement: Sin secretos literales

Hydor MUST rechazar un valor escrito tal cual en `env` o `headers` si su nombre es sensible, sin mostrar el valor.

#### Scenario: Token escrito en el pack

- **GIVEN** `env = { API_TOKEN = "abc123" }`
- **WHEN** se planea
- **THEN** el diagnóstico `validate.literal_secret` nombra `API_TOKEN`, no contiene `abc123` y sugiere `${env:API_TOKEN}`

#### Scenario: Nombre sensible con variable

- **GIVEN** `headers = { authorization = "token ${env:GH}" }`
- **WHEN** se planea
- **THEN** se acepta

#### Scenario: Nombre corriente

- **GIVEN** `env = { LOG_LEVEL = "debug" }`
- **WHEN** se planea
- **THEN** se acepta

### Requirement: Referencias a servidores

Hydor MUST resolver cada servidor que nombra un agent con las mismas reglas que las skills.

#### Scenario: Servidor de otro pack

- **GIVEN** un agent con `mcp_servers: [db]` y un único servidor `db`, en otro pack
- **WHEN** se planea
- **THEN** el agent generado contiene `mcpServers: ["db"]`

#### Scenario: Servidor que no existe

- **GIVEN** un agent con `mcp_servers: [bd]`
- **WHEN** se planea
- **THEN** el diagnóstico `validate.unresolved_ref` señala su posición
