# Proposal

## Why

`plan` ya dice qué cambiaría. Falta aplicarlo sin perder nunca nada del usuario, ni siquiera si algo edita un archivo a la vez o se va la luz.

## What Changes

- Comandos `hydor sync` y `hydor status`, y la opción `sync --expect-plan`.
- `.hydor/state.json` con diario, y `hydor.lock` con las fuentes `path`.
- Reconciliación completa de archivos, sin forzar.
- Bloqueo por proyecto y registro con `-v`.

## Architecture

- **Increment:** `safe-apply`
- **ADRs:** ADR-0003, ADR-0010
- **Components and modules:** `reconcile`, `state` y `lock` en `hydor-core`; `observe`, `apply` y `store` en `hydor-fs`; `app::sync`, `app::status`
- **Data written / read:** escribe artefactos, state y lock
- **Contracts provided / consumed:** state, lock y `--json` de `sync` y `status`
- **NFRs:** NFR-1, NFR-2, NFR-4, NFR-5, NFR-7

## Capabilities

### New Capabilities

- `apply-changes`: aplicar un plan, repetirlo y recuperarse.
- `ownership`: distinguir lo de Hydor de lo del usuario.

### Modified Capabilities

Ninguna.

## Impact

`hydor-core`, `hydor-fs`, `hydor-cli`. Entran `tracing`, `tracing-subscriber` y `tempfile` como dependencias de producto.

## Definition of done

- Hay una prueba con nombre por cada fila de la 1 a la 12 y la 14.
- Con el proceso cortado en cualquier punto, el siguiente `sync` termina con código 0.
- El segundo `sync` no cambia ninguna fecha.
