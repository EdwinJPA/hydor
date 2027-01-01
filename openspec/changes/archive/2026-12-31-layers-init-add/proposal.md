# Proposal

## Why

Hoy hay que escribir `hydor.toml` a mano para probar Hydor, y quien quiere otro perfil en su máquina tiene que cambiar el del equipo.

## What Changes

- `hydor init` y `hydor add <fuente>`.
- Capas de usuario y local.

## Architecture

- **Increment:** `daily-use`
- **ADRs:** ADR-0004
- **Components and modules:** `manifest::layers`; `manifest_edit` en `hydor-fs`; `app::{init, add}`
- **Data written / read:** `hydor.toml`; lee la configuración de usuario y `hydor.local.toml`
- **Contracts provided / consumed:** manifiesto; `--json` de `init` y `add`
- **NFRs:** NFR-1, NFR-12

## Capabilities

### New Capabilities

- `project-setup`: crear un proyecto y añadir fuentes.

### Modified Capabilities

- `project-manifest`: capas.

## Impact

`hydor-core`, `hydor-fs`, `hydor-cli`. Entra `toml_edit`.

## Definition of done

- En una carpeta vacía, `init`, `add` y `sync` dejan el proyecto listo.
- `add` conserva comentarios y formato.
