# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| distribution / Publicación por versión | e2e | `release.yml` con el tag `v0.1.0-rc.1`, y con uno que no coincide con la versión |
| distribution / Binarios firmados | e2e | Paso `verify-signature` de `release.yml`: `Get-AuthenticodeSignature`, `codesign` y `spctl` |
| distribution / Instalación normal, Versión concreta | e2e | Trabajo `install-test` de `release.yml`, en los cinco runners, sobre el borrador |
| distribution / Descarga alterada, Plataforma no admitida | integration | `scripts/tests/install.test.sh` e `install.tests.ps1`, con un servidor local de archivos |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-10 | `hydor --version` y `hydor plan` del pack `first-skill` con cada binario publicado | Cinco de cinco |
| NFR-1 | Hash del pack `reference` con cada binario publicado | El mismo en los cinco |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| Nombres de los archivos | consumer | Los scripts los descargan en `install-test` |

## Migration tests

N/A: primera versión.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Descarga → usuario | Checksum alterado | `rejects_wrong_checksum` en los dos scripts |
| Cambio de código → claves | Ejecutar `sign` desde una rama | El entorno `release` lo rechaza |

## Doubles and fixtures

Servidor local de archivos para los scripts.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Primera instalación | En un Windows y un macOS sin Rust: ejecutar la línea de `README.md`, `hydor init`, `hydor add` y `hydor sync` |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
