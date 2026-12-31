# Infrastructure

## Environments

| Environment | Purpose | Differs from production in |
| --- | --- | --- |
| Local | Desarrollo y compuertas rápidas | Un solo sistema operativo |
| Integración continua | Compuertas completas en los tres sistemas | Compilación de depuración, salvo la medición de NFR-8 |
| Release | Compilar, firmar y publicar un tag | Es producción |

## Platform

| Container | Platform | Managed | ADR |
| --- | --- | --- | --- |
| Compuertas | GitHub Actions: `ubuntu-24.04`, `windows-2025`, `macos-26` | Sí | ADR-0014 |
| Compilación de release | `windows-2025`, `macos-26` (arm64 y x64), `ubuntu-24.04`, `ubuntu-24.04-arm` | Sí | ADR-0014 |
| Publicación | GitHub Releases | Sí | ADR-0014 |

## Infrastructure as code

`.github/workflows/check.yml` para cada push a `main` y cada pull request; `.github/workflows/release.yml` para cada tag `v*`. Las acciones se fijan por SHA. Permisos por defecto, `contents: read`; solo el trabajo que publica tiene `contents: write` o, si publica en otro repositorio (ADR-0014), una credencial limitada a él en el entorno `release`.

## Network

La herramienta solo abre conexiones a través de git, hacia las fuentes del manifiesto. Los scripts de instalación descargan por HTTPS desde GitHub Releases.

## Capacity

| Container | Scaling | Limits | NFR |
| --- | --- | --- | --- |
| `hydor` | N/A: un proceso por ejecución | Los de NFR-9 | NFR-8, NFR-9 |

## Recovery

| Container | RPO / RTO | Backup | Restore test |
| --- | --- | --- | --- |
| Proyecto del usuario | 0 / un `sync` | git, para lo commiteado | Prueba de corte de NFR-5 |
| Release defectuoso | N/A | Los anteriores siguen publicados | Instalar una versión concreta con el script |

## SLO

| Flow | Indicator | Objective |
| --- | --- | --- |
| Compuertas en `main` | Duración de `check.yml` | Menos de 15 minutos |
| `plan` con caché | Mediana de NFR-8 | Menos de 500 ms |

## Cost

| Environment | Monthly estimate | Assumptions and drivers |
| --- | --- | --- |
| Integración continua | 0 USD dentro de los minutos del plan | Si el repo es privado, macOS y Windows consumen más minutos que Linux; el multiplicador vigente no se ha comprobado |
| Firma macOS | 8,25 USD | Apple Developer, 99 USD al año |
| Firma Windows | Sin comprobar | Depende del proveedor y de los requisitos por país; se decide en `release-binaries` |

## Delivery

- Un tag `v<semver>` publica un borrador; se hace público a mano tras instalar los cinco binarios.
- Señal para revertir: la instalación falla, o `sync` o `clean` pierden contenido.
- Reversión: el release se marca como retirado y el anterior vuelve a ser el último. Un binario publicado no se sustituye: sale una versión nueva.
