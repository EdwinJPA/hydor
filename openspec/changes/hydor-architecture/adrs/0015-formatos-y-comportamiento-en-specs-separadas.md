# ADR-0015: Formatos en `docs/specs/` y comportamiento en `openspec/specs/`

- **Estado:** Aceptado
- **Fecha:** 2026-12-30

## Contexto

`docs/specs/` es la fuente de verdad del comportamiento, según `CLAUDE.md`. El desarrollo pasa a organizarse con OpenSpec, que guarda requisitos con escenarios en `openspec/specs/`. Dos sitios que describen lo mismo se contradicen con el tiempo.

## Decisión

Cada sitio responde a una pregunta distinta:

- `docs/specs/` define **formatos y contratos**: `hydor.toml`, `hydor-pack.toml`, `hydor.lock`, `state.json`, comandos, opciones, códigos y JSON de salida. Ocupa el lugar de `docs/contracts/` en los schemas.
- `openspec/specs/` define **comportamiento**: requisitos con escenarios comprobables, que nacen de los cambios y se actualizan al archivarlos.

Un escenario cita el formato por su ruta y no lo copia. Si se contradicen, manda el formato y se corrige el escenario en el mismo cambio.

## Consecuencias

- Cada escenario tiene su prueba y cada formato, un solo documento.
- Un cambio de formato sigue exigiendo un ADR y el schema `architect`.
- Quien lee la documentación necesita saber que existen los dos sitios; lo explica `docs/README.md`.

## Alternativas consideradas

| Alternativa | Por qué no |
|---|---|
| Mover `docs/specs/` a `docs/contracts/` | Obliga a cambiar enlaces, skills y agente revisor sin ganar nada. |
| Solo `docs/specs/` | Se pierden los escenarios de los que salen las pruebas. |
| Solo `openspec/specs/` | Su formato de requisitos no sirve para describir archivos con ejemplos y tablas. |
