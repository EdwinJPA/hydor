# Spike

## Why

`git-visibility` quiere ocultar lo generado con `.git/info/exclude` y llevarlo a los worktrees con `.worktreeinclude`. La documentación de Claude Code dice que solo copia archivos ignorados por git, pero no si cuenta los que ignora ese archivo. Nace de EXP-1, en `docs/architecture/risks.md`. Decide Edwin J. Páez.

## What Changes

- Se sabrá si el diseño de `git-visibility` funciona o necesita otro archivo de exclusión.

## Question

¿Claude Code copia a un worktree nuevo los archivos que coinciden con `.worktreeinclude` y que solo ignora `.git/info/exclude`?

## Hypotheses

- **Expected:** sí. Git trata igual `.gitignore` y `.git/info/exclude`: `git ls-files --others --ignored --exclude-standard` los lista a los dos, comprobado con git 2.56.
- **Would be wrong if:** el worktree nuevo recibe el archivo que ignora `.gitignore` y no el que ignora `.git/info/exclude`.

## Options

| Option | Why it is a candidate |
| --- | --- |
| A. `.git/info/exclude` | No toca ningún archivo del equipo; es el diseño publicado |
| B. `.claude/.gitignore` con un bloque de Hydor | Lo lee cualquier herramienta y es propio de cada worktree, pero puede ser un archivo commiteado |

## Experiment

Un repositorio desechable con cuatro archivos sin commitear, cada uno en `.worktreeinclude`:

| Archivo | Lo ignora |
| --- | --- |
| `.claude/rules/a.md` | `.git/info/exclude`, como archivo |
| `.claude/skills/b/SKILL.md` | `.git/info/exclude`, como carpeta `/.claude/skills/b/` |
| `.claude/rules/c.md` | `.claude/.gitignore` |
| `.claude/rules/d.md` | Nadie: control que no debe copiarse |

Se crea un worktree con `claude --worktree` y se listan los archivos que contiene. Se anotan la versión de Claude Code, la de git y el sistema.

## Exit criteria

| Result | Decision |
| --- | --- |
| Copia `a`, `b` y `c`, y no `d` | Se mantiene A |
| Copia `c` y no `a` ni `b` | Se usa B y se registra en un ADR con el schema `architect` |
| Copia `a` y no `b` | Se mantiene A con un patrón por archivo en vez de por carpeta |
| No copia ninguno, o copia `d` | `git-visibility` deja fuera los worktrees y se documenta |

## Limits

- **Budget:** seis ejecuciones de `claude --worktree`, dos por sistema disponible. Gastan uso del plan del usuario: se pide permiso antes de empezar.
- **Out of scope:** worktrees de subagents, cambios en Hydor y proyectos en subcarpetas del repositorio.

## Decisions

none
