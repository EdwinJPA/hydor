# Context

## Request

- **Goal:** instalar Hydor sin Rust en Windows, macOS y Linux, con binarios de confianza.
- **Why now:** cierra el MVP; sin esto solo lo prueba quien compila.
- **Origin:** incremento `first-release`, cambio nuevo, de `docs/architecture/roadmap.md`.
- **Constraints:** CON-4, CON-5, CON-6; ADR-0014.

## Sources

- `docs/adr/0014`: plataformas, firma y publicación.
- `docs/architecture/infrastructure.md`: runners, permisos, costo y reversión.
- `.github/workflows/check.yml`.

## Stack

- Producto: Rust 1.100.1, edición 2024, Cargo. Skill `rust-developer`.
- Publicación: GitHub Actions y GitHub Releases. Sin skill.

## Quality gates

Definidas por `workspace-foundation` en `.github/workflows/check.yml`:

- **Format, lint, types:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Tests:** `cargo test --workspace --all-features`
- **Build:** `cargo doc --workspace --no-deps`, con `RUSTDOCFLAGS="-D warnings"`
- **Dependency audit:** `cargo deny check`

## Sibling changes

- Todos los de M0 y M1: tienen que estar terminados.

## Architectural significance

N/A: nace de la hoja de ruta.

## Gaps

- Licencia comercial sin definir: blocking.
- Cuenta de Apple Developer y certificado «Developer ID Application»: blocking.
- Proveedor de firma para Windows: blocking.
- Si el repositorio de código es privado, falta el repositorio público de releases: blocking.
- Precio y requisitos por país de los proveedores de firma, sin comprobar: blocking para elegir.

**Read at:** f0ee574, con la arquitectura de `hydor-architecture` publicada y sin commitear. El código que cita lo crean los cambios anteriores: se relee antes de empezar.
