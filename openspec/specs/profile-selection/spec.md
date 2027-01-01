# profile-selection Specification

## Purpose
Permite que un proyecto instale solo una parte de los recursos de sus packs, elegida por patrones sobre sus identificadores.

## Requirements

### Requirement: Selección por patrones

Hydor MUST incluir los recursos que coinciden con `include`, o todos si está vacío, y quitar después los que coinciden con `exclude`.

#### Scenario: Incluir y excluir

- **GIVEN** un perfil con `include = ["harness:*", "schemas:rule/arquitectura"]` y `exclude = ["harness:hook/format-js"]`
- **WHEN** se ejecuta `hydor plan`
- **THEN** el plan contiene esa rule y todo `harness` menos ese hook

#### Scenario: Sin perfil

- **GIVEN** un manifiesto sin `project.profile`
- **WHEN** se ejecuta `hydor plan`
- **THEN** el plan contiene todos los recursos

#### Scenario: Un tipo en todos los packs

- **GIVEN** `exclude = ["*:hook/*"]`
- **WHEN** se ejecuta `hydor plan`
- **THEN** el plan no contiene ningún hook

### Requirement: Patrones comprobados

Hydor MUST rechazar un patrón mal formado, que nombra un pack desconocido o que no coincide con ningún recurso.

#### Scenario: Comodín parcial

- **GIVEN** `include = ["harness:skill/rev*"]`
- **WHEN** se carga el manifiesto
- **THEN** el diagnóstico `manifest.invalid_pattern` señala su posición

#### Scenario: Sin coincidencias

- **GIVEN** `exclude = ["harness:skill/revew"]`
- **WHEN** se ejecuta `hydor plan`
- **THEN** el diagnóstico es `validate.unmatched_pattern`

### Requirement: Perfil por ejecución

`--profile` MUST sustituir al perfil del manifiesto solo en esa ejecución.

#### Scenario: Perfil que no existe

- **WHEN** se ejecuta `hydor plan --profile nada`
- **THEN** termina con código 1 y `manifest.unknown_profile`, que nombra los que hay

### Requirement: Cambio de perfil

Al dejar de incluir un recurso, `sync` MUST aplicar las reglas de propiedad de siempre.

#### Scenario: Skill que sale del perfil

- **GIVEN** una skill instalada por Hydor y sin editar
- **WHEN** el perfil deja de incluirla y se ejecuta `hydor sync`
- **THEN** se borra
