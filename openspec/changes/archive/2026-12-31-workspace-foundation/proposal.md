# Proposal

## Why

No hay código ni comprobaciones. Las reglas que protegen el diseño, como la pureza del núcleo y la ausencia de licencias copyleft, solo sirven si una máquina las comprueba desde el primer commit.

## What Changes

- Workspace con los cinco crates, versiones y lints compartidos.
- Binario `hydor` que responde a `--version`.
- Prueba de arquitectura: dependencias entre crates y pureza.
- Integración continua en los tres sistemas y control de dependencias.

## Architecture

- **Increment:** `walking-skeleton`
- **ADRs:** ADR-0001
- **Components and modules:** los cinco crates, vacíos
- **Data written / read:** ninguno
- **Contracts provided / consumed:** ninguno
- **NFRs:** NFR-10, NFR-11 (reglas entre crates), NFR-13

## Capabilities

### New Capabilities

Ninguna. `skip_specs: true`: prepara el proyecto y no cambia ningún comportamiento especificado.

### Modified Capabilities

Ninguna.

## Impact

Archivos nuevos en la raíz, `crates/` y `.github/workflows/`. Se actualizan los comandos de `README.md` y `CLAUDE.md` si difieren.

## Definition of done

- Las cinco compuertas pasan en local.
- `check.yml` termina en verde en Linux, Windows y macOS.
- Romper una regla entre crates o usar `std::fs` en `hydor-core` hace fallar la prueba de arquitectura.
