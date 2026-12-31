# Proposal

## Why

Un agent compartido suele depender de skills compartidas. Si la referencia está rota, Claude Code lo ignora en silencio y el equipo no se entera.

## What Changes

- Lectura de `agents/*.md`, con `model` y `skills`.
- Resolución de referencias entre packs y sus errores.
- Error por nombres repetidos entre packs.
- Traducción de agents a Claude Code.

## Architecture

- **Increment:** `text-resources`
- **ADRs:** ADR-0009
- **Components and modules:** `pack::agent`, `select`; `agent` en `hydor-target-claude`
- **Data written / read:** artefactos de archivo
- **Contracts provided / consumed:** formato de pack
- **NFRs:** NFR-12

## Capabilities

### New Capabilities

- `resource-validation`: referencias y nombres entre recursos de todos los packs.

### Modified Capabilities

- `pack-format`: agents.
- `claude-output`: su archivo.

## Impact

`hydor-core` y `hydor-target-claude`. Sin dependencias nuevas.

## Definition of done

- Una referencia rota, ambigua o repetida se explica con archivo, línea y columna.
