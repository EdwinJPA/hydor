# Proposal

## Why

Hydor necesita demostrar cuanto antes que su tubería funciona completa: manifiesto, pack, IR, target y plan. Una sola skill basta para fijar los tipos centrales y el contrato `--json`.

## What Changes

- Comando `hydor plan`, con `--project`, `--json` y `--no-color`.
- Lectura de `hydor.toml` con fuentes `path` y opciones de `[targets.claude]`.
- Lectura de `hydor-pack.toml` y de skills con sus assets, con límites, nombres seguros y normalización.
- Traducción de una skill a Claude Code.
- Sobre JSON común, catálogo de códigos de diagnóstico y códigos de salida.

## Architecture

- **Increment:** `walking-skeleton`
- **ADRs:** ADR-0008, ADR-0009, ADR-0015
- **Components and modules:** `diagnostic`, `id`, `manifest`, `pack`, `ir`, `select`, `target`, `reconcile`; `observe`; `ClaudeTarget`; `app` y `ui`
- **Data written / read:** lee manifiesto, pack y proyecto; no escribe
- **Contracts provided / consumed:** provee `--json` de `plan`; consume manifiesto y pack
- **NFRs:** NFR-1, NFR-7, NFR-9, NFR-10, NFR-11, NFR-12

## Capabilities

### New Capabilities

- `project-manifest`: carga y validación de `hydor.toml`.
- `pack-format`: lectura de un pack y de sus skills.
- `claude-output`: archivos que se generan para Claude Code.
- `plan-preview`: vista previa sin escribir.
- `machine-output`: salida JSON, diagnósticos y códigos de salida.

### Modified Capabilities

Ninguna.

## Impact

Los cinco crates y `tests/fixtures/`. Entran `serde`, `serde_json`, `toml`, `serde-saphyr`, `sha2`, `clap` y `miette`; en pruebas, `insta`, `assert_cmd`, `proptest` y `tempfile`.

## Definition of done

- Snapshots del plan en texto y en `--json`, iguales en los tres sistemas.
- El árbol del proyecto no cambia tras `plan`.
- Un target de prueba compila y funciona sin tocar `hydor-core`.
