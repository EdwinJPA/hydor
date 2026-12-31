# ADR-0012: Pedir confianza para todo lo que ejecuta o amplía permisos

- **Estado:** Aceptado
- **Fecha:** 2026-12-30

## Contexto

Hydor pide aprobación solo para hooks y servidores MCP. Claude Code permite ejecutar o ampliar permisos también desde otros recursos (H6): `hooks` en el frontmatter de skills, commands y agents; `permissionMode` y servidores en línea en agents; `allowed-tools`, que evita la confirmación de las herramientas que lista, y `` !`comando` `` o un bloque ```` ```! ````, que se ejecutan al invocar la skill o el command. Como `extensions.claude` pasa intacto, un pack puede instalar un hook dentro de una skill sin que nadie lo apruebe. Además, la aprobación se guarda dentro del proyecto: un repositorio podría traerla puesta.

## Decisión

Todo recurso que ejecuta un comando o amplía los permisos del agente necesita aprobación, sea del tipo que sea. El target, que conoce la herramienta, declara las **concesiones** de cada recurso; el núcleo exige que tengan una aprobación vigente.

- Los hooks y los servidores MCP son siempre concesiones, y también los comandos incrustados en skills y commands.
- En `extensions.claude`, la regla es la contraria a una lista de peligros: solo están exentos los campos y valores de una **lista cerrada de inofensivos**. Todo lo demás es una concesión; si además Hydor no conoce el campo, avisa.
- `allowed-tools` está exento si solo contiene `Read`, `Grep` y `Glob`.
- Una clave de `extensions.claude` que ya tiene campo tipado es un error, aunque el recurso no use ese campo. Así `mcpServers` en línea no puede entrar en un agent.
- Ningún comando que genera una concesión puede usar una ruta de `.claude/` fuera de la carpeta de su propio recurso: el script de otro podría cambiar sin volver a preguntar.
- La aprobación guarda el hash de todos los artefactos del recurso, con su destino. Cualquier cambio la invalida.
- Las aprobaciones se guardan en la carpeta de datos del usuario, por ruta del proyecto, nunca dentro de él.

La lista de inofensivos está en `docs/architecture/target-claude.md`.

## Consecuencias

- No queda una vía conocida para instalar algo ejecutable sin permiso, y las desconocidas también preguntan.
- La lista de campos de Claude Code hay que mantenerla. Si se queda atrás, Hydor pregunta de más, nunca de menos.
- Cambiar una coma en una skill con `allowed-tools: Bash(...)` vuelve a pedir permiso. También mover el proyecto o abrir un worktree.
- Un script aprobado que llama a otro fuera del recurso no se detecta (RSK-10).
- La salida `--json` describe concesiones en lugar de un solo comando.

## Alternativas consideradas

| Alternativa | Por qué no |
|---|---|
| Lista de campos peligrosos | Un campo o valor nuevo entraría sin preguntar. |
| Prohibir esos campos en los packs | Son habituales y útiles; los equipos no podrían migrar sus skills. |
| Mostrar un aviso sin detener | Se ignora, y en integración continua nadie lo lee. |
| Guardar las aprobaciones firmadas dentro del proyecto | Hay que crear, guardar y rotar una clave por máquina para el mismo resultado. |
