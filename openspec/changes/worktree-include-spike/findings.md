# Findings

## Answer

Sí. Claude Code copia a un worktree nuevo los archivos que coinciden con `.worktreeinclude` y que solo ignora `.git/info/exclude`, tanto si el patrón nombra un archivo como si nombra una carpeta. Según los criterios fijados, se mantiene la opción A.

**Confidence:** alta en Windows; sin comprobar en Linux y macOS.

## Data

Windows 11, Claude Code 2.1.358, git 2.56.1, el 2027-01-01. Cuatro ejecuciones de `claude -p --worktree <nombre>`, con 0,0008 USD de gasto en total.

| Ejecución | Repositorio | Resultado |
| --- | --- | --- |
| 1 | El de `proposal.md` | Copia `a`, `b` y `c`; no copia `d` |
| 2 | El mismo, otro worktree | Igual que la 1 |
| 3 | Proyecto de Hydor con los seis tipos de recurso y el pack en `../pack` | Copia todo lo que Hydor lista, idéntico byte a byte. No copia una rule personal ignorada que no está en la lista |
| 4 | Igual, con el pack dentro del repositorio | Copia todo. En el worktree, `plan` solo pide las aprobaciones y su bloque; tras `sync`, `plan --check` termina con 0 y `git status` está limpio |

## Conditions

- `--setting-sources project`, `--strict-mcp-config` y sin herramientas: los hooks y servidores generados no se ejecutaron.
- Los repositorios estaban en una carpeta temporal y no en `.harness/spikes/`, para que Claude Code no leyera el `CLAUDE.md` de Hydor.

## Limits

- Worktrees de subagents y proyectos en una subcarpeta del repositorio: fuera del experimento.
- Dos ejecuciones del presupuesto quedan sin usar: no hay otro sistema disponible con Claude Code.

## Other findings

Claude Code crea el worktree en `.claude/worktrees/<nombre>/`. Desde ahí, una fuente `path` de fuera del repositorio, como `../pack`, no existe: lo generado llega y funciona, pero `plan` y `sync` terminan con `manifest.path_not_found`. Con una fuente git o un pack dentro del repositorio no ocurre.

## Recommendation

Mantener el diseño de `git-visibility` y documentar el límite de las fuentes `path` de fuera del repositorio.
