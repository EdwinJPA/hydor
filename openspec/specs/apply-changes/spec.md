# apply-changes Specification

## Purpose
Define cómo aplica Hydor un plan al proyecto: qué escribe, en qué orden, cómo se repite y cómo se recupera de una interrupción.

## Requirements

### Requirement: Aplicar el plan

`hydor sync` MUST dejar en disco lo que muestra `hydor plan` y registrar cada artefacto en `.hydor/state.json`.

#### Scenario: Primer sync

- **GIVEN** un proyecto con un pack local que tiene la skill `review`
- **WHEN** se ejecuta `hydor sync`
- **THEN** existen los archivos de la skill, `.hydor/state.json` los registra con origen `created` y `hydor.lock` contiene el pack con su hash
- **AND** termina con código 0

#### Scenario: El pack cambia

- **GIVEN** un proyecto sincronizado y un pack al que se le cambia la skill y se le quita un asset
- **WHEN** se ejecuta `hydor sync`
- **THEN** la skill se actualiza, el asset se borra y su carpeta desaparece si la creó Hydor y quedó vacía

### Requirement: Repetición sin efecto

Un `sync` sin cambios en la entrada MUST NOT escribir ningún archivo.

#### Scenario: Segundo sync

- **GIVEN** un proyecto recién sincronizado
- **WHEN** se ejecuta `hydor sync` otra vez
- **THEN** informa de que no hay cambios y ninguna fecha de modificación varía, tampoco la del state ni la del lock

### Requirement: Recuperación

Si un `sync` se interrumpe en cualquier punto, el siguiente MUST terminar sin conflictos y sin dejar archivos temporales.

#### Scenario: Corte entre dos archivos

- **GIVEN** un `sync` que murió después de escribir el primer archivo de tres
- **WHEN** se ejecuta `hydor sync`
- **THEN** los tres archivos quedan escritos con origen `created`

#### Scenario: Corte y cambio de pack

- **GIVEN** un `sync` interrumpido y un pack que cambió antes de repetirlo
- **WHEN** se ejecuta `hydor sync`
- **THEN** lo escrito a medias se reconoce como propio y se actualiza

### Requirement: Fallo de una operación

Si una operación falla, `sync` MUST detenerse, registrar las completadas y dejar `hydor.lock` sin cambios.

#### Scenario: Carpeta sin permiso de escritura

- **GIVEN** un plan de dos archivos cuyo segundo destino no se puede escribir
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 1 y `fs.io` nombra la ruta, el state registra el primero y el lock no cambia

### Requirement: Un solo escritor

Hydor MUST impedir que dos comandos que escriben actúen a la vez sobre el mismo proyecto.

#### Scenario: Sync en marcha

- **GIVEN** un `sync` en curso
- **WHEN** se ejecuta otro
- **THEN** el segundo termina con código 1 y `fs.locked`, sin escribir nada

### Requirement: Plan esperado

Con `--expect-plan`, `sync` MUST aplicar solo si el plan actual tiene ese hash.

#### Scenario: El plan cambió

- **GIVEN** un `plan_hash` obtenido antes de cambiar el pack
- **WHEN** se ejecuta `hydor sync --expect-plan <hash>`
- **THEN** termina con código 3 y `plan.changed`, sin escribir nada

### Requirement: Mismo resultado en cualquier sistema

Con el mismo manifiesto y el mismo contenido de los packs, Hydor MUST generar los mismos bytes en Windows, macOS y Linux.

#### Scenario: Árbol de referencia

- **GIVEN** un pack de prueba con textos en `CRLF` y un binario
- **WHEN** se sincroniza en cada sistema
- **THEN** el hash del árbol generado es el valor registrado en la prueba

### Requirement: Estado visible

`hydor status` MUST mostrar los packs y, por recurso, si está aplicado, pendiente, editado a mano o en conflicto, sin escribir nada.

#### Scenario: Archivo editado

- **GIVEN** un proyecto sincronizado con un archivo generado que se editó a mano
- **WHEN** se ejecuta `hydor status`
- **THEN** su recurso aparece como editado a mano y los demás como aplicados
