## ADDED Requirements

### Requirement: Fuentes git

Hydor MUST exigir en cada fuente exactamente una forma, `path` o `git`, y en una git exactamente uno de `tag`, `rev` o `branch`.

#### Scenario: Dos referencias

- **GIVEN** una fuente con `tag` y `branch`
- **WHEN** se carga el manifiesto
- **THEN** el diagnóstico `manifest.invalid_source` señala su posición

#### Scenario: Credenciales en la URL

- **GIVEN** `git = "https://ana:secreto@example.com/x.git"`
- **WHEN** se carga el manifiesto
- **THEN** el diagnóstico `manifest.url_with_credentials` no muestra `secreto`

#### Scenario: Usuario de ssh

- **GIVEN** `git = "git@github.com:tu-org/context.git"`
- **WHEN** se carga el manifiesto
- **THEN** se acepta

#### Scenario: Sin cifrar

- **GIVEN** una URL `http://`
- **WHEN** se carga el manifiesto
- **THEN** el diagnóstico es `manifest.invalid_url`
