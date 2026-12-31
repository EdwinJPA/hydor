# Domain

Línea base: `docs/glossary.md`. Aquí solo están los términos nuevos o cambiados.

## Language

**Estado deseado** [new]:
Conjunto de artefactos que deben existir según los packs y el perfil. Lo produce un target sin conocer el disco.
_Avoid_: salida, plan del target

**Artefacto** [new]:
Pieza del estado deseado: un archivo completo, una clave de objeto JSON o una entrada de arreglo JSON.
_Avoid_: archivo generado, output

**Observación** [new]:
Lo que hay en disco en los destinos que interesan: ausente, presente con su hash, bloqueado, o JSON no válido.
_Avoid_: snapshot

**Reconciliación** [new]:
Comparación de estado deseado, state y observación, que produce el plan.
_Avoid_: diff, merge

**Plan** [modified]:
Resultado de la reconciliación: cambios por recurso con sus operaciones, y los bloqueos que impiden aplicarlo. Ya no lo propone el target.
_Avoid_: diff

**FileOp** [modified]:
Operación del plan: `Write`, `Delete`, `MergeJson` o `RemoveJson`.
_Avoid_: acción

**Adopción** [new]:
Registrar como gestionado un artefacto que ya existía en disco con el contenido deseado.
_Avoid_: importar, `--adopt-existing`

**Conflicto** [new]:
Destino que existe, no está en el state y difiere de lo deseado.
_Avoid_: colisión

**Concesión** (`Grant`) [new]:
Algo de un recurso que ejecuta un comando o amplía los permisos del agente.
_Avoid_: permiso, riesgo

**Trust** [modified]:
Aprobación del usuario para un recurso con concesiones, ligada al hash de todo lo que ese recurso genera y guardada fuera del proyecto. Antes solo cubría hooks y MCP.
_Avoid_: permiso

**Diario** [new]:
Registro en el state de las operaciones que están a punto de aplicarse, para recuperarse si el proceso muere.
_Avoid_: log, transacción

**State** [modified]:
Guarda lo generado, el origen de cada artefacto, los contenedores que creó Hydor y el diario. Ya no guarda aprobaciones.
_Avoid_: caché

## Bounded contexts

| Context | Responsibility | Data it owns |
| --- | --- | --- |
| Catálogo | Leer el manifiesto y los packs, formar la IR, aplicar perfiles y validar | `Manifest`, `Ir`, diagnósticos |
| Suministro | Resolver fuentes, fijar versiones y guardar la caché | `Lock`, caché |
| Traducción | Convertir la IR en estado deseado y declarar concesiones | Ninguno |
| Propiedad | Reconciliar, aprobar, aplicar, registrar y limpiar | `State`, aprobaciones, artefactos en disco |
| Presentación | Mostrar resultados, preguntar y definir códigos de salida | Ninguno |

## Context map

```mermaid
flowchart LR
  Suministro -->|"proveedor: PackTree"| Catalogo["Catálogo"]
  Catalogo -->|"lenguaje publicado: IR"| Traduccion["Traducción"]
  Traduccion -->|"lenguaje publicado: DesiredState"| Propiedad
  Propiedad -->|"proveedor: Plan"| Presentacion["Presentación"]
  Catalogo -->|"proveedor: Diagnostic"| Presentacion
  Claude["Claude Code"] -.->|"anticorrupción en el target"| Traduccion
```

## Aggregates

| Aggregate | Context | Invariant |
| --- | --- | --- |
| `Ir` | Catálogo | Nombre único por tipo y todas las referencias resueltas a recursos incluidos |
| `Lock` | Suministro | Una entrada por fuente, ordenada por nombre, con el hash de su contenido |
| `DesiredState` | Traducción | Un destino pertenece a un solo recurso |
| `State` | Propiedad | Solo contiene artefactos que Hydor escribió o adoptó |
| `Plan` | Propiedad | Con bloqueos no se aplica ninguna operación |

## Domain events

Ninguno cruza contextos de forma asíncrona: todo ocurre en un proceso.
