# Proposal

## Why

Un usuario solo confía en una herramienta que escribe en su proyecto si puede deshacerlo todo y si, ante un bloqueo, entiende qué versión gana.

## What Changes

- Comando `hydor clean`, con `--force`.
- `sync --force` para ediciones de lo gestionado y `sync --force=<destino>`, repetible, también para conflictos.
- `plan --diff` con el contenido antes y después.

## Architecture

- **Increment:** `safe-apply`
- **ADRs:** ADR-0010
- **Components and modules:** `reconcile` y `apply`; `app::clean`; `ui::diff`
- **Data written / read:** borra artefactos y state
- **Contracts provided / consumed:** `--json` de `clean` y campos `before` y `after` de `plan --diff`
- **NFRs:** NFR-3, NFR-4

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `ownership`: limpiar y forzar.
- `plan-preview`: diferencias de contenido.

## Impact

`hydor-core`, `hydor-fs`, `hydor-cli`. Entra `similar`.

## Definition of done

- El árbol es idéntico tras `sync` y `clean`, salvo `hydor.lock`.
- En 1.000 proyectos generados al azar, ningún contenido ajeno cambia sin `--force`.
