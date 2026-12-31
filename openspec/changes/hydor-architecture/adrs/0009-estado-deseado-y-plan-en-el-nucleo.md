# ADR-0009: El target describe el estado deseado y el núcleo calcula el plan

- **Estado:** Aceptado
- **Fecha:** 2026-12-30
- **Reemplaza:** ADR-0002

## Contexto

ADR-0002 define que cada target traduce la IR a un `Plan` de operaciones de archivo. Un plan incluye borrados, y saber qué borrar exige conocer el state y el disco, que un target puro no ve (H1). Cada target nuevo tendría además que repetir la lógica de propiedad, la parte más peligrosa del producto (NFR-4). El criterio de éxito 4 de la visión pide añadir un target sin tocar `hydor-core` (NFR-11), y hoy lo impiden las opciones de target tipadas en el núcleo y los códigos de diagnóstico propios de Claude dentro de su catálogo (H13).

## Decisión

Los packs se siguen traduciendo a una IR neutral en `hydor-core`, y cada herramienta sigue siendo un adapter que implementa el trait `Target`. El target devuelve un **estado deseado** (`DesiredState`): artefactos y concesiones, sin operaciones. Una función pura de `hydor-core`, `reconcile`, compara estado deseado, state y observación del disco y produce el `Plan`.

- Los campos que solo entiende una herramienta viajan en `extensions.<target>` sin interpretarse en el núcleo.
- El target dice también qué destinos podría generar y cuáles se commitean.
- Las opciones de `[targets.<id>]` llegan al target sin tipar, con su posición; él las valida.
- Los códigos de diagnóstico son un tipo abierto, no un `enum`. Cada crate declara los suyos, y los de un target empiezan por `target.<id>.`.

## Consecuencias

- La lógica de propiedad existe una sola vez y se prueba completa sin disco.
- Un target solo traduce, y sus pruebas son snapshots de su salida.
- Alguien tiene que leer el disco antes de planear: `hydor-fs` produce la observación de los destinos que piden el estado deseado y el state.
- La IR sigue siendo la pieza más difícil de cambiar: todo cambio neutral requiere un ADR.

## Alternativas consideradas

| Alternativa | Por qué no |
|---|---|
| Pasar el state al target | Repite la lógica de propiedad en cada herramienta y rompe su aislamiento. |
| Que `hydor-fs` calcule los borrados al aplicar | El plan que ve el usuario no los mostraría. |
| Mantener ADR-0002 y tratar `Delete` como caso especial | Un tipo que a veces es deseo y a veces operación admite estados inválidos. |
