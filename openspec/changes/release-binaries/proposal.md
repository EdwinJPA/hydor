# Proposal

## Why

Hydor promete un binario único y pide permiso para instalar cosas que ejecutan comandos. Para que alguien lo pruebe, tiene que poder instalarlo en un minuto y comprobar de dónde viene.

## What Changes

- Flujo `release.yml`: compila, prueba, firma y publica con cada tag `v*`.
- Scripts `install.sh` e `install.ps1`, que comprueban el checksum.
- `LICENSE`, avisos de licencias de terceros y `CHANGELOG.md`.

## Architecture

- **Increment:** `first-release`
- **ADRs:** ADR-0014
- **Components and modules:** ninguno del producto
- **Data written / read:** ninguno
- **Contracts provided / consumed:** nombres de los archivos del release
- **NFRs:** NFR-10; CON-4 a CON-6

## Capabilities

### New Capabilities

- `distribution`: publicar e instalar Hydor.

### Modified Capabilities

Ninguna.

## Impact

`.github/workflows/`, `scripts/`, raíz del repositorio. Sin dependencias de producto nuevas.

## Definition of done

- Los scripts instalan `hydor` en las cinco plataformas y `hydor --version` responde.
- La firma se comprueba con las herramientas de cada sistema.
