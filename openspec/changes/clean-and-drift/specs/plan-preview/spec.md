## ADDED Requirements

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
