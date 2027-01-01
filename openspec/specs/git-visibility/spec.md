# git-visibility Specification

## Purpose
Mantiene limpio el repositorio del equipo ocultando lo que genera Hydor, y hace que los worktrees nuevos lo reciban.

## Requirements

### Requirement: Ocultar lo generado

Tras `sync`, los artefactos privados y `.hydor/` MUST quedar ignorados por git sin modificar ningún `.gitignore`.

#### Scenario: Repositorio normal

- **GIVEN** un repositorio sin cambios pendientes
- **WHEN** se ejecuta `hydor sync` con skills, rules y un hook
- **THEN** `git status` solo muestra `hydor.toml` y `hydor.lock` si son nuevos

#### Scenario: Archivos compartidos

- **GIVEN** un pack con un servidor MCP
- **WHEN** se ejecuta `hydor sync`
- **THEN** `.mcp.json` no se oculta

#### Scenario: Proyecto en una subcarpeta

- **GIVEN** un `hydor.toml` en `apps/web/` de un repositorio
- **WHEN** se ejecuta `hydor sync`
- **THEN** los artefactos de `apps/web/.claude/` quedan ignorados y no se escribe `.worktreeinclude`, lo que se informa con `fs.worktree_unsupported`

#### Scenario: `.git` falso

- **GIVEN** un `.git` que señala a una carpeta que no es un repositorio, o a otra máquina
- **WHEN** se ejecuta `hydor sync`
- **THEN** no se escribe nada fuera del proyecto

### Requirement: Bloque propio

Hydor MUST escribir solo dentro de su bloque y conservar todo lo demás del archivo.

#### Scenario: Archivo con reglas del usuario

- **GIVEN** un archivo de exclusión con reglas propias y sin salto de línea final
- **WHEN** se ejecuta `hydor sync` y después `hydor clean`
- **THEN** el archivo es idéntico al original

#### Scenario: Línea añadida dentro del bloque

- **GIVEN** un bloque en el que el usuario añadió una línea
- **WHEN** se ejecuta `hydor sync` o `hydor clean`
- **THEN** la línea se conserva fuera del bloque y se avisa con `fs.block_restored`

#### Scenario: State perdido

- **GIVEN** un proyecto sincronizado al que se le borró `.hydor/` y cuyo pack ya no trae una skill
- **WHEN** se ejecuta `hydor sync` y después `hydor clean --force`
- **THEN** no queda ninguna línea de Hydor en el archivo de exclusión

#### Scenario: Marcador roto

- **GIVEN** un bloque sin su línea de cierre
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 3 y `fs.broken_block`, sin escribir nada

### Requirement: Worktrees independientes

Cada worktree MUST tener su propio bloque en el archivo de exclusión compartido.

#### Scenario: Dos worktrees con perfiles distintos

- **GIVEN** dos worktrees del mismo repositorio, sincronizados con perfiles distintos
- **WHEN** se ejecuta `hydor clean` en uno
- **THEN** lo generado en el otro sigue ignorado

#### Scenario: Varios a la vez

- **GIVEN** cuatro worktrees del mismo repositorio
- **WHEN** se ejecuta `hydor sync` en todos a la vez
- **THEN** los cuatro bloques quedan escritos

### Requirement: Llevar lo generado a los worktrees

Hydor MUST listar en `.worktreeinclude` los artefactos privados y el state.

#### Scenario: Worktree nuevo

- **GIVEN** un proyecto sincronizado cuyas fuentes son git o están dentro del repositorio
- **WHEN** Claude Code crea un worktree
- **THEN** contiene los artefactos, git no los muestra y `hydor plan` en él no tiene cambios en ningún recurso ni conflictos

### Requirement: Sin git

En una carpeta sin repositorio, `sync` MUST funcionar igual, sin escribir ninguno de los dos archivos.

#### Scenario: Carpeta suelta

- **GIVEN** una carpeta sin `.git` en ella ni en las superiores
- **WHEN** se ejecuta `hydor sync`
- **THEN** termina con código 0 y no escribe ninguno de los dos archivos
