# Proposal

## Why

Un equipo necesita que todos usen la misma versión de un pack y actualizarla a propósito, no cuando alguien mueve un tag.

## What Changes

- Fuentes `git` con `tag`, `rev` o `branch` y `subdir`.
- Caché de repositorios y de árboles por hash.
- `hydor.lock` con commit y hash; comando `hydor update [pack]` y `status --check-updates`.
- Medición de rendimiento en la integración continua.

## Architecture

- **Increment:** `shareable-projects`
- **ADRs:** ADR-0004, ADR-0013
- **Components and modules:** `git`, `cache` y `resolve` en `hydor-source`; `manifest` y `lock` en `hydor-core`; `app::update`
- **Data written / read:** caché y `hydor.lock`
- **Contracts provided / consumed:** lock; `--json` de `update`
- **NFRs:** NFR-1, NFR-8, NFR-9, NFR-14

## Capabilities

### New Capabilities

- `source-resolution`: resolver, fijar y actualizar fuentes.

### Modified Capabilities

- `project-manifest`: fuentes git.

## Impact

`hydor-source`, `hydor-core`, `hydor-cli`, `check.yml`. Sin dependencias nuevas.

## Definition of done

- Dos carpetas con el mismo lock generan lo mismo aunque el tag se haya movido.
- `plan` con la caché llena no ejecuta git y cumple NFR-8 en Linux y Windows.
