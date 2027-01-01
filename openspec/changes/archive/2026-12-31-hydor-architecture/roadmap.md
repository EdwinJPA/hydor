# Roadmap

Reemplaza a `docs/roadmap.md`. La columna «Slice» conserva los identificadores que citan otros documentos. S0.1 y S0.2 están terminados.

Cambios respecto al orden anterior: S0.4 (tipos sin lógica) desaparece, porque cada tipo nace en el cambio que lo usa; la detección de conflictos y drift pasa de S12 al principio, porque es el mayor riesgo; se añaden la confianza ampliada y la distribución.

## Increments

### 0. `walking-skeleton`

- **Goal:** `hydor plan` lee un pack local con una skill y muestra el plan en texto y en JSON, con las compuertas en marcha en los tres sistemas.
- **Covers:** FR-1, FR-2, FR-4, FR-8 y FR-14 en su forma mínima; NFR-9 a NFR-13; ADR-0001, ADR-0008, ADR-0009, ADR-0015; los cinco crates. Hasta `execution-trust`, un recurso con concesiones es un error.
- **Depends on:** un repositorio en GitHub, solo para la integración continua.
- **Done when:** los snapshots del plan pasan en los tres sistemas.
- **Status:** Pending

### 1. `safe-apply`

- **Goal:** aplicar, repetir, recuperarse y limpiar sin perder nada del usuario.
- **Covers:** FR-5 con el lock de fuentes `path`, FR-6 para archivos, `status`, `plan --diff` y `sync --expect-plan`; NFR-1 a NFR-5, NFR-7; CON-3; ADR-0010.
- **Depends on:** `walking-skeleton`
- **Done when:** las filas 1 a 12 y 14 de reconciliación están probadas una a una y `clean` deja el árbol idéntico.
- **Status:** Pending

### 2. `text-resources`

- **Goal:** rules, commands y agents, con sus referencias a skills.
- **Covers:** FR-2, FR-3 (nombres, campos y referencias), FR-8; NFR-12.
- **Depends on:** `safe-apply`
- **Done when:** un pack con los cuatro recursos de texto se aplica y una referencia rota se explica con su posición.
- **Status:** Pending

### 3. `trusted-execution`

- **Goal:** nada que ejecute o amplíe permisos se instala sin aprobación; hooks y MCP conviven con los del usuario.
- **Covers:** FR-2 y FR-3 para hooks y MCP, incluida la referencia de un agent a un servidor; FR-6 para claves y entradas; FR-7, FR-8, FR-9; NFR-3 a NFR-6 sobre JSON, NFR-14; ADR-0007, ADR-0011, ADR-0012.
- **Depends on:** `text-resources`
- **Done when:** la fila 13 y las filas A1 a A11 están probadas, los hooks y servidores del usuario quedan intactos y cambiar un script aprobado vuelve a preguntar.
- **Status:** Pending

### 4. `shareable-projects`

- **Goal:** compartir packs por git, fijados en el lock, y elegir recursos por perfil.
- **Covers:** FR-3 (referencias a recursos excluidos), FR-10, FR-11 con `update`; NFR-1, NFR-8; ADR-0004, ADR-0013.
- **Depends on:** `trusted-execution`
- **Done when:** dos carpetas con el mismo lock generan lo mismo y `plan` cumple NFR-8.
- **Status:** Pending

### 5. `daily-use`

- **Goal:** empezar un proyecto con dos comandos y no ensuciar git ni perder los recursos en los worktrees.
- **Covers:** FR-1 (capas), FR-12, FR-13; NFR-3 para los bloques.
- **Depends on:** `shareable-projects`, EXP-1
- **Done when:** `init`, `add` y `sync` funcionan en una carpeta vacía sin git, y en un repositorio `git status` no muestra los artefactos privados.
- **Status:** Pending

### 6. `first-release`

- **Goal:** instalar Hydor sin Rust en las cinco plataformas.
- **Covers:** FR-15; CON-4 a CON-6; ADR-0014.
- **Depends on:** `daily-use`, licencia y cuentas de firma
- **Done when:** los scripts comprueban el checksum e instalan un binario, firmado en Windows y macOS, que ejecuta `hydor --version`.
- **Status:** Blocked: licencia y cuentas de firma

### 7. `claude-complete`

- **Goal:** modo `plugin` con `enabledPlugins`, `hydor doctor`, `hydor schema`, secretos de MCP con `userConfig` y pulido de Windows.
- **Covers:** FR-8, FR-14.
- **Depends on:** `first-release` y la opinión de sus primeros usuarios
- **Done when:** el plugin generado pasa `claude plugin validate --strict`.
- **Status:** Pending; se detalla con `architect`, porque añade un modo de salida

### 8. `sharing`

- **Goal:** `export` e `import` con `--vendor`, `adopt` de un `.claude/` existente y `link` para desarrollar packs.
- **Covers:** FR nuevos.
- **Depends on:** `claude-complete`
- **Done when:** un `.claude/` real se convierte en pack y vuelve a generar lo mismo.
- **Status:** Pending; se detalla con `architect`

### 9. `second-target`

- **Goal:** Codex o Cursor sin tocar `hydor-core`, con la matriz de capabilities.
- **Covers:** NFR-11.
- **Depends on:** `claude-complete`
- **Done when:** el mismo pack genera las dos salidas y `git diff` no toca `hydor-core`.
- **Status:** Pending; se detalla con `architect`

## Implementation changes

| Increment | Change | Slice | Area | Schema | Order | Status |
| --- | --- | --- | --- | --- | --- | --- |
| `walking-skeleton` | `workspace-foundation` | S0.3 | Workspace, integración continua | coder | 1 | Pending |
| `walking-skeleton` | `first-skill-plan` | S0.4, S1 | Todos los crates | coder | 2 | Pending |
| `safe-apply` | `sync-and-state` | S2, S3, S12 | `hydor-core`, `hydor-source`, `hydor-fs`, `hydor-cli` | coder | 3 | Pending |
| `safe-apply` | `clean-and-drift` | S3, S12 | `hydor-core`, `hydor-fs`, `hydor-cli` | coder | 4 | Pending |
| `text-resources` | `rules-and-commands` | S4, S5 | `hydor-core`, `hydor-target-claude` | coder | 5 | Pending |
| `text-resources` | `agents-and-references` | S5 | `hydor-core`, `hydor-target-claude` | coder | 6 | Pending |
| `trusted-execution` | `execution-trust` | Nuevo | `hydor-core`, `hydor-target-claude`, `hydor-fs`, `hydor-cli` | coder | 7 | Pending |
| `trusted-execution` | `hooks-in-shared-json` | S6 | Todos menos `hydor-source` | coder | 8 | Pending |
| `trusted-execution` | `mcp-servers` | S7 | `hydor-core`, `hydor-target-claude` | coder | 9 | Pending |
| `shareable-projects` | `profile-selection` | S8 | `hydor-core` | quick-change | 10 | Pending |
| `shareable-projects` | `git-sources-and-lock` | S9 | `hydor-source`, `hydor-cli` | coder | 11 | Pending |
| `daily-use` | `worktree-include-spike` | S10 | Experimento | spike | 12 | Pending |
| `daily-use` | `git-visibility` | S10 | `hydor-fs`, `hydor-target-claude` | coder | 13 | Pending |
| `daily-use` | `layers-init-add` | S11 | `hydor-core`, `hydor-fs`, `hydor-cli` | coder | 14 | Pending |
| `first-release` | `release-binaries` | Nuevo | Distribución | coder | 15 | Blocked |

`worktree-include-spike` puede hacerse en cualquier momento, y `profile-selection`, desde que termina `agents-and-references`.

## Backlog

- Aplicación de escritorio sobre la salida `--json` (ADR-0008); requiere su propio ADR.
- Permisos y otras claves de `settings.json`; output styles, workflows y servidores LSP.
- Scope de usuario, con MCP en `~/.claude.json` a través de `claude mcp add`, y la operación `Exec`.
- Targets externos como binarios `hydor-target-<x>` con protocolo JSON.
- Registro público de packs.
- winget, Homebrew y npm.
