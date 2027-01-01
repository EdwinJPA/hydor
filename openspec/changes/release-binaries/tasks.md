# Tasks

## 1. Setup

- [ ] 1.1 Resolver Q1, Q2 y Q3 con el usuario y anotarlas; `grill-me.md` queda en Ready
- [ ] 1.2 Con el permiso del usuario, crear el entorno `release` con sus credenciales y, si toca, el repositorio de releases; un trabajo de prueba desde una rama no puede leerlas

## 2. Compilar y empaquetar

- [ ] 2.1 Escribir en `release.yml` la comprobación de versión; un tag que no coincide falla
- [ ] 2.2 Añadir la compilación de los cinco binarios y el empaquetado con licencias y `SHA256SUMS`; cada binario responde a `--version`

## 3. Firmar

- [ ] 3.1 Añadir `sign` para macOS con notarización y su comprobación; `spctl` lo acepta
- [ ] 3.2 Añadir `sign` para Windows y su comprobación; `Get-AuthenticodeSignature` da `Valid`

## 4. Instalar

- [ ] 4.1 Escribir las pruebas de los dos scripts; fallan
- [ ] 4.2 Escribir `install.sh` e `install.ps1`; pasan
- [ ] 4.3 Añadir `install-test` sobre el borrador; pasa en los cinco runners

## 5. Publicar

- [ ] 5.1 Escribir `CHANGELOG.md` e «Instalar» en `README.md`; `LICENSE` ya existe, MIT
- [ ] 5.2 Con el permiso del usuario, subir `v0.1.0-rc.1` y completar la aceptación en un Windows y un macOS sin Rust

## 6. Validation loop

- [ ] 6.1 Every final gate passes
- [ ] 6.2 Evaluate every scenario, with another agent if the user approved it
- [ ] 6.3 Review the diff, and its security if needed, with another agent if the user approved it
- [ ] 6.4 Fix serious findings and repeat, three rounds at most
- [ ] 6.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate release-binaries --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
