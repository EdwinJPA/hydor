# Proposal

## Why

Si `git status` se llena de archivos generados, alguien los commitea; y si un worktree no los tiene, el agente trabaja sin las reglas del equipo.

## What Changes

- Bloque gestionado en el archivo de exclusión de git, uno por proyecto y worktree.
- Bloque gestionado en `.worktreeinclude`.
- `clean` y `status` los tienen en cuenta.

## Architecture

- **Increment:** `daily-use`
- **ADRs:** ADR-0010
- **Components and modules:** `blocks` en `hydor-core`; `managed_block` y `git_layout` en `hydor-fs`
- **Data written / read:** `.git/info/exclude`, `.worktreeinclude`; `blocks` del state
- **Contracts provided / consumed:** state
- **NFRs:** NFR-3, NFR-4, NFR-5, NFR-7

## Capabilities

### New Capabilities

- `git-visibility`: ocultar lo generado y llevarlo a los worktrees.

### Modified Capabilities

Ninguna.

## Impact

`hydor-core`, `hydor-fs`, `hydor-cli`. Sin dependencias nuevas.

## Definition of done

- Tras `sync`, `git status` no muestra ningún artefacto privado, también desde un worktree y desde una subcarpeta.
- Tras `clean`, los dos archivos vuelven a su contenido original.
