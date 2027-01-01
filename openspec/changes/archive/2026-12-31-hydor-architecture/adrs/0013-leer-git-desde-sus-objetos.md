# ADR-0013: Leer los packs git desde sus objetos, sin checkout

- **Estado:** Aceptado
- **Fecha:** 2026-12-30

## Contexto

El lock fija el hash del contenido de cada pack y ese hash debe ser igual en todas las máquinas (NFR-1). Un checkout pasa por `core.autocrlf`, `.gitattributes`, filtros y soporte de symlinks, que dependen de la máquina. Comprobado con git 2.56 en Windows (H7): un archivo con `LF` en el repositorio sale con `CRLF` del checkout y también de `git archive`; `git cat-file` devuelve los bytes originales.

## Decisión

`hydor-source` mantiene en la caché un repositorio bare por URL y lee cada pack con `git ls-tree` y `git cat-file --batch`. Nunca hace checkout. El contenido leído se guarda en una carpeta con el nombre de su hash, que es la que usan las ejecuciones siguientes, tras comprobar el hash.

- El modo de cada entrada de `ls-tree` permite rechazar symlinks (`120000`) y submódulos (`160000`) sin crearlos en disco.
- Git se ejecuta sin shell, sin plantillas, sin preguntar credenciales y solo con los protocolos `https`, `ssh` y `file`.

## Consecuencias

- Mismos bytes y mismo hash en Windows, macOS y Linux.
- Los filtros del repositorio, como Git LFS, no se aplican: un puntero de LFS se detecta y es un error.
- Con la caché llena, `plan` no lanza ningún proceso de git, lo que ayuda a NFR-8.
- Cambiar esta forma de leer cambiaría los hashes de todos los `hydor.lock`.

## Alternativas consideradas

| Alternativa | Por qué no |
|---|---|
| Clonar y hacer checkout con `autocrlf` desactivado | `.gitattributes` y los filtros se siguen aplicando. |
| `git archive` | Aplica conversiones de fin de línea y `export-ignore`. |
| Descargar el archivo comprimido del proveedor | Depende de cada proveedor y no usa las credenciales de git. |
