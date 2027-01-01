# resource-validation Specification

## Purpose
Define cómo comprueba Hydor los recursos de todos los packs en conjunto: referencias entre ellos y nombres repetidos.

## Requirements

### Requirement: Referencias a skills

Hydor MUST resolver cada skill que nombra un agent, por nombre corto o por id completo.

#### Scenario: Mismo pack

- **GIVEN** un pack `harness` con una skill `review` y un agent con `skills: [review]`
- **WHEN** se planea
- **THEN** la referencia apunta a `harness:skill/review`

#### Scenario: Otro pack

- **GIVEN** una skill `review` solo en `context` y un agent de `harness` que la nombra
- **WHEN** se planea
- **THEN** la referencia apunta a `context:skill/review`

#### Scenario: Nombre ambiguo

- **GIVEN** una skill `review` en `context` y en `schemas`, y un agent de `harness` que la nombra
- **WHEN** se planea
- **THEN** el diagnóstico `validate.ambiguous_ref` señala la referencia y su ayuda muestra los dos ids completos

#### Scenario: Nombre que no existe

- **GIVEN** un agent con `skills: [revew]`
- **WHEN** se planea
- **THEN** el diagnóstico `validate.unresolved_ref` señala su línea y columna

#### Scenario: Id de otro tipo

- **GIVEN** un agent con `skills: ["harness:rule/estilo"]`
- **WHEN** se planea
- **THEN** el diagnóstico es `validate.wrong_ref_kind`

### Requirement: Nombres únicos

Hydor MUST rechazar dos recursos incluidos del mismo tipo con el mismo nombre, aunque vengan de packs distintos.

#### Scenario: Misma skill en dos packs

- **GIVEN** `harness:skill/review` y `context:skill/review`
- **WHEN** se planea
- **THEN** el diagnóstico `validate.duplicate_name` nombra los dos y sugiere excluir uno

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

### Requirement: Referencias a recursos excluidos

Hydor MUST rechazar un agent incluido que referencia un recurso que el perfil excluye.

#### Scenario: Skill excluida

- **GIVEN** un agent con `skills: [review]` y un perfil que excluye `harness:skill/review`
- **WHEN** se ejecuta `hydor plan`
- **THEN** el diagnóstico `validate.excluded_ref` señala la referencia y su ayuda propone incluir la skill o quitar la referencia

#### Scenario: Otra skill con el mismo nombre

- **GIVEN** el caso anterior y una skill `review` incluida en otro pack
- **WHEN** se ejecuta `hydor plan`
- **THEN** el error es el mismo: la referencia no cambia de destino
