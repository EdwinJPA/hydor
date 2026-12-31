# ADR-0010: Propiedad por reconciliación de tres estados, con diario

- **Estado:** Aceptado
- **Fecha:** 2026-12-30
- **Reemplaza:** ADR-0006

## Contexto

ADR-0006 registra en el state lo que genera Hydor y trata como conflicto todo destino que no esté registrado. Tiene tres huecos:

- `.mcp.json` y, según la configuración, `settings.json` se commitean, pero el state no. Cada compañero que recibe esos cambios vería un conflicto con contenido idéntico al deseado (H2).
- El state se escribe al final. Si el proceso muere a mitad, lo ya escrito queda sin dueño (H3).
- El state no guarda qué contenedores creó Hydor, así que `clean` no puede dejar el proyecto como estaba (H5).

## Decisión

Hydor registra en `.hydor/state.json` cada artefacto que genera, con su hash y su **origen** (`created` o `adopted`), y solo modifica o borra lo registrado. Decide cada acción comparando lo deseado, lo registrado y lo que hay en disco:

1. Si el disco ya contiene lo deseado, nunca hay conflicto ni drift: Hydor lo registra y, si no era suyo, lo marca como adoptado.
2. Si el disco difiere de lo deseado y no está registrado, es un **conflicto**.
3. Si el disco difiere de lo deseado y de lo registrado, es **drift**.
4. Un artefacto registrado que falta en disco se vuelve a crear. Una entrada de hook que falta donde hay otras del usuario es drift, porque pudo editarse.
5. Lo adoptado o editado a mano que deja de desearse se conserva, con el resto de su recurso: Hydor lo olvida y avisa.

`--force` sobrescribe el drift. `--force=<destino>` sobrescribe solo lo que nombra, también si es un conflicto. No hay `forget`: para conservar una versión propia se excluye el recurso del perfil.

Antes de aplicar, guarda en el state un **diario** con el estado anterior y posterior de cada archivo. El siguiente comando lo usa para saber qué se llegó a escribir. Cada operación comprueba además que el destino sigue como se observó al planear. El state registra también las carpetas, archivos y objetos JSON que creó Hydor.

`clean` borra lo creado por Hydor y conserva lo adoptado y lo editado a mano; `clean --force` lo borra todo. En los archivos de texto compartidos se mantiene un bloque delimitado por proyecto.

Las tablas completas están en la spec de lock y state.

## Consecuencias

- Un equipo puede commitear `.mcp.json` sin conflictos en cada máquina, si commitea a la vez `hydor.lock`.
- Un corte de luz no deja el proyecto a medias, y editar un archivo mientras Hydor pregunta no lo pierde.
- Perder el state se arregla con un `sync` si los packs no han cambiado. Si cambiaron, cada archivo es un conflicto que se resuelve con `--force=<destino>`, y los hooks antiguos quedan como entradas del usuario.
- Cada `sync` con cambios escribe el state dos veces.
- Puede quedar alguna clave adoptada antigua que el usuario tenga que quitar a mano.

## Alternativas consideradas

| Alternativa | Por qué no |
|---|---|
| Commitear el state | Provocaría conflictos de git en cada `sync` y dejaría que un repositorio decidiera qué borrar. |
| Adoptar solo con una opción explícita | Todos los miembros del equipo tendrían que pasarla en cada actualización. |
| Una lista de destinos liberados con `hydor forget` | Añade un concepto y un comando para algo que resuelve el perfil. |
| Preparar todo en una carpeta temporal y cambiarla de golpe | `.claude/` contiene archivos del usuario; no se puede sustituir entera. |
