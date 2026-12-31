## Purpose

Define cómo se publica Hydor y cómo lo instala alguien que no tiene Rust, con la garantía de que el binario es el publicado.

## ADDED Requirements

### Requirement: Publicación por versión

Un tag `v<versión>` MUST producir un release con un binario por plataforma admitida y un archivo de checksums, solo si pasan todas las compuertas.

#### Scenario: Tag correcto

- **WHEN** se sube `v0.1.0` y la versión del workspace es `0.1.0`
- **THEN** aparece un borrador de release con cinco archivos comprimidos, `SHA256SUMS`, los dos scripts y las licencias

#### Scenario: Versión distinta

- **WHEN** se sube `v0.2.0` y la versión del workspace es `0.1.0`
- **THEN** el flujo falla antes de compilar

### Requirement: Binarios firmados

Los binarios de Windows y macOS MUST estar firmados, y los de macOS, notarizados.

#### Scenario: Comprobación en Windows

- **WHEN** se ejecuta `Get-AuthenticodeSignature hydor.exe`
- **THEN** el estado es `Valid`

#### Scenario: Comprobación en macOS

- **WHEN** se ejecuta `codesign --verify --strict` y `spctl --assess --type install` sobre lo publicado
- **THEN** los dos lo aceptan

### Requirement: Instalación comprobada

El script de instalación MUST comprobar el checksum antes de instalar y MUST NOT pedir permisos de administrador.

#### Scenario: Instalación normal

- **WHEN** se ejecuta el script en un sistema admitido
- **THEN** `hydor` queda en la carpeta de binarios del usuario y el script dice si falta añadirla al `PATH`

#### Scenario: Descarga alterada

- **GIVEN** un archivo cuyo checksum no coincide
- **WHEN** se ejecuta el script
- **THEN** termina con error, sin instalar nada y conserva la versión anterior

#### Scenario: Plataforma no admitida

- **WHEN** se ejecuta en una arquitectura sin binario
- **THEN** termina con error y muestra las que hay

#### Scenario: Versión concreta

- **WHEN** se ejecuta con una versión anterior indicada
- **THEN** instala esa versión
