# Strategy

## Candidates

- **A. Tubería funcional con núcleo puro y bordes de I/O:** cada etapa recibe datos y devuelve datos; el disco y git quedan en dos crates. Encaja con el dominio, que es una compilación. Costo: hay que pasar la observación del disco al núcleo.
- **B. Capas con el target planificando** (diseño actual): menos tipos, pero el target necesita el state para proponer borrados y cada target repite la lógica de propiedad.
- **C. Motor de recursos con estado, como Terraform:** cada recurso tiene su ciclo leer, planear y aplicar. Muy extensible, pero mezcla I/O y traducción en cada recurso y pesa demasiado para seis tipos de archivo.

## Trade-offs

| NFR (importance H) | A | B | C |
| --- | --- | --- | --- |
| NFR-1 Determinismo | Puro de extremo a extremo | Igual | Depende de cada recurso |
| NFR-2 Idempotencia | Una sola función la decide | Repetida por target | Repetida por recurso |
| NFR-3 Reversibilidad | El state registra contenedores y origen | No los registra | Posible |
| NFR-4 Integridad | Tabla única, probada por completo | Lógica repartida | Lógica repartida |
| NFR-5 Recuperación | El diario usa el mismo plan | Sin diario | Estado por recurso |
| NFR-6 Confianza | El target declara y el núcleo exige | Solo hooks y MCP | Cada recurso decide |
| NFR-7 Contención | Un solo crate escribe | Igual | Cada recurso escribe |
| NFR-10 Portabilidad | Las rutas se tratan en un sitio | Igual | Repetido |
| NFR-11 Extensibilidad | Un target solo traduce | Un target traduce y planea | Alta, con más código |

## Choice

A. Conserva los cinco crates y las reglas de pureza ya aceptadas, y concentra en una función pura lo más peligroso del producto: decidir qué se escribe y qué se borra. B se descarta por H1 y porque duplicaría esa lógica en cada target. C, por peso. Haría cambiar de idea un recurso cuyo estado viva fuera del disco, como el scope de usuario de MCP, que necesita la operación `Exec`.

**Posicionamiento.** APM, AGPM y Nodus ya ofrecen lockfile, y APM también aprueba hooks y MCP. Lo que Hydor puede defender es la propiedad estricta: nunca pierde trabajo del usuario, limpia sin dejar rastro y explica cada permiso, también los que se esconden en skills y agents. Por eso NFR-3 a NFR-7 tienen importancia H y van primero en la hoja de ruta.

## Build or buy

| Piece | Decision | Reason |
| --- | --- | --- |
| Descarga de packs | `git` del sistema | Reutiliza las credenciales del usuario (ADR-0004) |
| Lectura de YAML | `serde-saphyr` | Con mantenimiento, `serde` y posiciones; `serde_yaml` no lo tiene y `serde_yml` tiene RUSTSEC-2025-0068 |
| Escritura de frontmatter | Propia, unas líneas | Un escalar entre comillas dobles y los valores anidados en JSON ya son YAML válido y determinista |
| Edición de JSON compartido | `jsonc-parser`, árbol concreto | Conserva formato y comentarios; probado en ida y vuelta |
| Edición de `hydor.toml` | `toml_edit` | Conserva comentarios en `add` |
| Errores con código fuente | `miette`, solo en `hydor-cli` | El núcleo usa su propio `Diagnostic`, que también alimenta `--json` |
| Bloqueo entre procesos | `std::fs::File::try_lock` | Está en la biblioteca estándar |
| Empaquetado | Flujo propio de GitHub Actions | Cinco compilaciones, firma y checksums caben en un flujo corto; `cargo-dist` sería otra dependencia por aprobar |

## Technology

| Area | Direction | ADR |
| --- | --- | --- |
| Lenguaje | Rust 1.100.1, edición 2024 | ADR-0001 |
| Núcleo | Estado deseado y reconciliación | ADR-0009, ADR-0010 |
| JSON compartido | Árbol concreto | ADR-0011 |
| Seguridad | Concesiones declaradas por el target | ADR-0012 |
| Git | Objetos crudos desde un repositorio bare | ADR-0013 |
| Distribución | GitHub Releases con firma | ADR-0014 |
| Specs | Formatos y comportamiento separados | ADR-0015 |

## Ownership

| Container or area | Responsible |
| --- | --- |
| Todos los crates | Edwin J. Páez |
| Integración continua y distribución | Edwin J. Páez |

## ADR list

| ID | Decision |
| --- | --- |
| ADR-0009 | El target describe el estado deseado y el núcleo calcula el plan. Reemplaza ADR-0002 |
| ADR-0010 | Propiedad por reconciliación de tres estados, con diario y sin `forget`. Reemplaza ADR-0006 |
| ADR-0011 | Editar los JSON compartidos sobre su árbol concreto |
| ADR-0012 | Pedir confianza para todo lo que ejecuta o amplía permisos |
| ADR-0013 | Leer los packs git desde sus objetos, sin checkout |
| ADR-0014 | Distribuir binarios firmados en GitHub Releases |
| ADR-0015 | Formatos en `docs/specs/` y comportamiento en `openspec/specs/` |
