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
