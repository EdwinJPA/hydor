# Proposal

## Why

Los equipos comparten hooks copiando trozos de JSON entre proyectos. Nadie sabe cuáles son suyos, y actualizar uno obliga a editar a mano un archivo que también usa Claude Code.

## What Changes

- Lectura de hooks en TOML, con forma shell o exec, y sus assets.
- Placeholders `${pack_root}`, `${project_dir}` y `${env:VAR}`, con escape `$${`.
- Edición de JSON compartido que conserva el formato.
- Reconciliación de entradas de arreglo.
- Avisos de portabilidad.

## Architecture

- **Increment:** `trusted-execution`
- **ADRs:** ADR-0010, ADR-0011, ADR-0012
- **Components and modules:** `pack::hook`, `interpolate`, `reconcile`; `hook` y `placeholders` en el target; `json_edit` en `hydor-fs`
- **Data written / read:** `settings.local.json` o `settings.json`; `json_entries` y contenedores del state
- **Contracts provided / consumed:** formato de pack, settings de Claude Code
- **NFRs:** NFR-3, NFR-4, NFR-5, NFR-6

## Capabilities

### New Capabilities

- `shared-json`: editar archivos JSON que también edita el usuario.

### Modified Capabilities

- `pack-format`: hooks.
- `claude-output`: su traducción.

## Impact

`hydor-core`, `hydor-target-claude`, `hydor-fs`, `hydor-cli`. Entra `jsonc-parser`.

## Definition of done

- Un `settings.local.json` con hooks y comentarios del usuario vuelve igual tras `sync` y `clean`.
- La recuperación y la prueba de contenido ajeno pasan también con JSON.
