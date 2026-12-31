# Design

## Context

**Goals:** un flujo corto y legible, con las claves de firma fuera del alcance de cualquier otro trabajo.

**Non-goals:** actualización automática, gestores de paquetes y paquetes nativos.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `.github/workflows/release.yml` | `verify`, `build`, `sign`, `publish` | `check.yml` |
| `scripts/install.sh` | Instalar en macOS y Linux, en POSIX sh | `curl` o `wget`, `sha256sum` o `shasum` |
| `scripts/install.ps1` | Instalar en Windows, PowerShell 5.1 o posterior | — |

## Interfaces

- Archivos: `hydor-<versión>-<triple>.tar.gz`, y `.zip` en Windows. Cada uno contiene `hydor`, `LICENSE` y `THIRD-PARTY-LICENSES.md`.
- Variables de los scripts: `HYDOR_VERSION` y `HYDOR_INSTALL_DIR`. Por defecto, la última versión y `~/.local/bin`, o `%LOCALAPPDATA%\Programs\hydor` en Windows.

| Triple | Runner |
| --- | --- |
| `x86_64-pc-windows-msvc` | `windows-2025` |
| `aarch64-apple-darwin`, `x86_64-apple-darwin` | `macos-26`; el segundo, con el target añadido |
| `x86_64-unknown-linux-musl` | `ubuntu-24.04` |
| `aarch64-unknown-linux-musl` | `ubuntu-24.04-arm` |

## Errors

Los scripts terminan con código distinto de 0 y una frase con la causa.

## Data

N/A.

## Concurrency

Un release a la vez: `concurrency` por tag, sin cancelar.

## Dependencies

Ninguna de producto. Las licencias de terceros se generan con `cargo metadata` y los archivos de cada paquete, sin otra herramienta.

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Cambio de código → claves de firma | Un pull request que las usa | Entorno `release`, solo para tags y con aprobación manual |
| Acciones de terceros | Código alterado | Fijadas por SHA; el trabajo `sign` solo usa las del proveedor de firma |
| Descarga → usuario | Archivo alterado | Checksum, HTTPS y firma |
| Repositorio de releases | Credencial robada | Limitada a ese repositorio y a escribir contenido |

## Observability

N/A.

## Performance

N/A.

## Decisions

- Se publica un borrador y una persona lo hace público tras instalar los cinco: un release roto no se puede sustituir.
- Linux con `musl`: un solo binario para cualquier distribución.

## Risks

- La notarización de Apple tarda o falla → el flujo se puede repetir solo desde `sign`.
- SmartScreen avisa hasta que el certificado gane reputación → se explica en `README.md`.

## Architecture feedback

None

## Open questions

- Proveedor de firma para Windows (Q1), repositorio de releases (Q2) y licencia (Q3). Se resuelven antes de empezar.
