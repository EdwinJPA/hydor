# ADR-0011: Editar los JSON compartidos sobre su árbol concreto

- **Estado:** Aceptado
- **Fecha:** 2026-12-30

## Contexto

`settings.json`, `settings.local.json` y `.mcp.json` también los edita el usuario. ADR-0006 promete no reescribir el resto del archivo, pero la documentación del target pide volver a escribirlo con 2 espacios y `LF` (H4). Leer y volver a serializar cambia sangría, saltos de línea, números y comentarios de un archivo commiteado, y hace imposible NFR-3.

## Decisión

`hydor-fs` edita estos archivos sobre su árbol de sintaxis concreto con `jsonc-parser`: inserta, sustituye o quita solo los nodos de Hydor y conserva el resto del texto. Lo insertado sigue la sangría y los saltos de línea del archivo, sin coma final. Al quitar, se eliminan también los contenedores que creó Hydor si quedan vacíos.

El hash de una clave o entrada se calcula sobre su valor, con las claves ordenadas y sin espacios, no sobre su texto: que el usuario cambie el formato no es drift.

## Consecuencias

- El diff de un archivo commiteado muestra solo lo que cambió Hydor.
- Los comentarios del usuario sobreviven.
- Excepción medida: un objeto o arreglo no vacío escrito en una sola línea pasa a varias al insertar en él y no vuelve a su forma original, aunque los datos sean los mismos. El resto del archivo no cambia.
- La versión de `jsonc-parser` se fija y las pruebas de ida y vuelta cubren cada actualización.

## Alternativas consideradas

| Alternativa | Por qué no |
|---|---|
| Leer con `serde_json` y volver a escribir | Reformatea el archivo entero y pierde los comentarios. |
| Editar el texto con posiciones calculadas a mano | Repite lo que la biblioteca ya resuelve, con más riesgo. |
| Guardar una copia del original y restaurarla en `clean` | Pierde lo que el usuario cambió después. |
