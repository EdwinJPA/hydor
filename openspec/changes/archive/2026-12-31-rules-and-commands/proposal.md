# Proposal

## Why

Las rules son lo que más comparten los equipos y hoy se copian a mano entre proyectos. Los commands usan casi el mismo formato.

## What Changes

- Lectura de `rules/*.md`, con `paths`, y de `commands/*.md`, con `argument_hint`.
- Su traducción a Claude Code.
- Error si una skill y un command comparten nombre.

## Architecture

- **Increment:** `text-resources`
- **ADRs:** ADR-0005
- **Components and modules:** `pack`, `ir`; `rule` y `command` en `hydor-target-claude`
- **Data written / read:** artefactos de archivo
- **Contracts provided / consumed:** formato de pack
- **NFRs:** NFR-1, NFR-12

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `pack-format`: rules y commands.
- `claude-output`: sus archivos y la colisión de nombres.

## Impact

`hydor-core` y `hydor-target-claude`. Sin dependencias nuevas.

## Definition of done

- Un pack con rules, skills y commands se aplica y se limpia sin cambiar `reconcile` ni `apply`.
