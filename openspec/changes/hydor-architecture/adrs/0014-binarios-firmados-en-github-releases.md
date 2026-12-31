# ADR-0014: Distribuir binarios firmados en GitHub Releases

- **Estado:** Aceptado
- **Fecha:** 2026-12-30

## Contexto

Hydor promete un solo binario sin runtime (ADR-0001), pero el plan no decía cómo llega a los usuarios (H17). Es software propietario, así que el código puede vivir en un repositorio privado, cuyos releases no son públicos. Windows y macOS avisan al abrir binarios sin firmar, y el producto pedirá permiso para instalar cosas que ejecutan comandos: tiene que inspirar confianza.

## Decisión

Cada tag `v<semver>` compila, prueba, firma y publica en GitHub Releases cinco binarios: `x86_64-pc-windows-msvc`, `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-musl` y `aarch64-unknown-linux-musl`. Los de Windows y macOS van firmados desde la primera versión, y los de macOS, además, notarizados.

- Cada release incluye `SHA256SUMS` y los scripts `install.sh` e `install.ps1`, que comprueban el checksum antes de instalar.
- Si el repositorio de código es privado, los releases se publican en un repositorio público que solo contiene binarios.

## Consecuencias

- Se puede probar Hydor sin Rust. La firma reduce los avisos del sistema; en Windows, SmartScreen puede seguir avisando hasta que el certificado gane reputación.
- Antes de publicar hacen falta la licencia, una cuenta de Apple Developer (99 USD al año) y un certificado de firma para Windows.
- Las claves o credenciales de firma viven en un entorno protegido de GitHub Actions, con aprobación manual. El proveedor de firma para Windows se elige en `release-binaries`.
- Publicar en otro repositorio exige una credencial con permiso solo sobre él.
- Actualizar es volver a ejecutar el script; los gestores de paquetes quedan para después.

## Alternativas consideradas

| Alternativa | Por qué no |
|---|---|
| Publicar sin firma y añadirla después | El usuario decidió firmar desde el principio (Q11). |
| winget, Homebrew y npm desde el MVP | Cada canal añade cuentas y revisiones; se pueden añadir sobre los mismos binarios. |
| `cargo install` | Exige Rust y publicar el código. |
