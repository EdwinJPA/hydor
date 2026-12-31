## ADDED Requirements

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
