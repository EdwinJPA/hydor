## ADDED Requirements

### Requirement: Lectura de servidores MCP

Hydor MUST leer cada archivo `mcp/<nombre>.toml` como un servidor, con exactamente un transporte, `[stdio]` o `[http]`.

#### Scenario: Servidor HTTP con cabecera

- **GIVEN** `headers = { Authorization = "Bearer ${env:EXAMPLE_TOKEN}" }`
- **WHEN** se lee el pack
- **THEN** la cabecera tiene un literal `Bearer ` y la variable `EXAMPLE_TOKEN`

#### Scenario: Dos transportes

- **GIVEN** un archivo con `[stdio]` y `[http]`
- **WHEN** se lee el pack
- **THEN** el diagnóstico es `pack.invalid_transport`

#### Scenario: Asset propio

- **GIVEN** un servidor con `${pack_root}` en `args`
- **WHEN** se lee el pack
- **THEN** el diagnóstico `pack.unsupported_placeholder` explica que los servidores con assets aún no se admiten
