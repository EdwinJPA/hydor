# plan-preview Specification

## Purpose
Permite ver qué cambiaría Hydor en un proyecto antes de aplicarlo, sin escribir nada en él.

## Requirements

### Requirement: Vista previa

Hydor MUST mostrar cada recurso y cada destino que cambiaría, con su acción.

#### Scenario: Proyecto sin nada generado

- **GIVEN** un manifiesto con un pack local que tiene la skill `review`
- **WHEN** se ejecuta `hydor plan`
- **THEN** muestra `+ .claude/skills/review/SKILL.md` con `harness:skill/review` y un resumen con el número de cambios
- **AND** termina con código 0

#### Scenario: Ya existe algo distinto

- **GIVEN** un `.claude/skills/review/SKILL.md` escrito por el usuario
- **WHEN** se ejecuta `hydor plan`
- **THEN** la línea lleva `!`, el diagnóstico es `fs.conflict` y termina con código 3

### Requirement: Sin escrituras

Hydor MUST NOT crear, modificar ni borrar nada en el proyecto al ejecutar `plan`.

#### Scenario: Árbol intacto

- **GIVEN** un proyecto cualquiera
- **WHEN** se ejecuta `hydor plan`, con éxito o con error
- **THEN** los archivos, su contenido y sus fechas son los mismos

### Requirement: Comprobación en integración continua

Con `--check`, Hydor MUST terminar con código 2 si hay cambios y con 3 si hay bloqueos.

#### Scenario: Con cambios

- **GIVEN** un proyecto con cambios que se commitean o con state
- **WHEN** se ejecuta `hydor plan --check`
- **THEN** termina con código 2

#### Scenario: Clon sin state

- **GIVEN** un clon sin `.hydor/` en el que solo faltan artefactos que git ignora
- **WHEN** se ejecuta `hydor plan --check`
- **THEN** termina con código 0

### Requirement: Diferencias de contenido

Con `--diff`, Hydor MUST mostrar las líneas que cambiarían en cada archivo de texto.

#### Scenario: Skill actualizada

- **GIVEN** un proyecto sincronizado y un pack con una línea distinta
- **WHEN** se ejecuta `hydor plan --diff`
- **THEN** muestra la línea anterior con `-` y la nueva con `+`

#### Scenario: Archivo binario

- **GIVEN** un asset binario que cambia
- **WHEN** se ejecuta `hydor plan --diff`
- **THEN** indica que es binario, con su tamaño antes y después

#### Scenario: Salida JSON

- **WHEN** se ejecuta `hydor plan --diff --json`
- **THEN** cada operación lleva `before` y `after`, con `null` si el archivo no existe o es binario
