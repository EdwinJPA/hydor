# Decisions

## Resolved by the repository

| Decision | Answer | Source |
| --- | --- | --- |
| Lenguaje y límites entre crates | Rust, workspace de cinco crates | ADR-0001 |
| Modelo neutral con un adapter por herramienta | Se mantiene | ADR-0002 |
| Materializar los recursos | Copiando, sin symlinks | ADR-0003 |
| Formato del manifiesto y del lock | TOML; git del sistema detrás de un trait | ADR-0004 |
| Recursos del MVP | Rules, skills, agents, commands, hooks y MCP | ADR-0005 |
| Valores con variables de entorno | `ValueRef` por partes | ADR-0007 |
| Salida para máquinas | Sobre común versionado y códigos estables | ADR-0008 |
| Idioma | Documentos y mensajes en español; código, identificadores y pruebas en inglés | `CLAUDE.md` |

## Phases

- context: Resolved
- triage: Resolved (Q1, Q2)
- requirements: Resolved (Q8, Q10, Q11)
- domain: Repository: `docs/glossary.md`
- strategy: Resolved (Q1, Q7, Q8)
- adrs: Resolved (Q1, Q3, Q5, Q9)
- c4: Resolved (Q8)
- clients: Repository: `docs/specs/cli.md`
- data: Resolved (Q1, Q9)
- contracts: Resolved (Q3, Q10)
- infrastructure: Resolved (Q5, Q6, Q11)
- crosscutting: Resolved (Q1, Q4, Q8)
- risks: Resolved (Q11)
- roadmap: Resolved (Q2, Q5)

## Questions

### Q1 (strategy): ¿Qué mejoras de arquitectura se incorporan?

- A. Confianza en todo lo ejecutable (recommended): cierra el hueco por el que un pack se salta el permiso.
- B. Separar estado deseado y plan (recommended): el target describe y el núcleo compara con state y disco.
- C. Reconciliar sin falsos conflictos (recommended): adopta lo que ya es igual y se recupera si el proceso muere.
- D. Editar JSON sin cambiar el formato (recommended): el resto del archivo no cambia ni un byte.

**Answer:** las cuatro.

### Q2 (roadmap): ¿Hasta dónde se detallan los artefactos?

- A. M0 y M1 completos (recommended): M2 a M4 quedan como incrementos en la hoja de ruta.
- B. M0 a M4 completos: M3 y M4 habría que rehacerlos.
- C. Solo M0: sin plan detallado del MVP.

**Answer:** A.

### Q3 (contracts): ¿Cómo se reparten `docs/specs/` y `openspec/specs/`?

- A. Formatos y comportamiento (recommended): `docs/specs/` define formatos y contratos; `openspec/specs/`, comportamiento con escenarios.
- B. Mover a `docs/contracts/`: más uniforme con el harness, a cambio de tocar enlaces, skills y agente revisor.
- C. Solo `docs/specs/`: se pierden los escenarios de los que salen las pruebas.

**Answer:** A.

### Q4 (crosscutting): ¿Quién revisa la arquitectura y cada cambio?

- A. Otros agentes en ambos (recommended).
- B. Solo la arquitectura.
- C. Ninguno.

**Answer:** A.

### Q5 (infrastructure): ¿Se añade la distribución al MVP?

- A. Binarios en GitHub Releases (recommended): Windows x64, macOS arm64 y x64, Linux x64 y arm64, con checksums y script de instalación.
- B. Releases y gestores de paquetes: más canales que mantener.
- C. Fuera del MVP: solo se compila desde el código.

**Answer:** A.

### Q6 (infrastructure): ¿Dónde corre la integración continua?

- A. GitHub Actions (recommended).
- B. GitLab CI.
- C. Solo local por ahora.

**Answer:** A.

### Q7 (strategy): ¿Qué dependencias se aprueban?

- A. La lista completa (recommended): producto, serde, serde_json, toml, toml_edit, serde-saphyr, jsonc-parser, clap, miette, thiserror, sha2, tempfile, tracing, tracing-subscriber, etcetera, schemars y similar; pruebas, insta, assert_cmd y proptest; herramientas, cargo-deny.
- B. Solo las imprescindibles.
- C. Revisar una a una.

**Answer:** A. Cada una entra en el cambio que la necesita. Cualquier otra se pregunta.

### Q8 (requirements): ¿Se confirman estos valores?

1. Casos de uso en un módulo de `hydor-cli` separado de la presentación, sin crate nuevo.
2. `plan` en menos de 500 ms con 200 recursos en caché.
3. Límites por pack: 5.000 archivos, 10 MiB por archivo y 50 MiB en total.
4. Pide permiso todo lo que ejecuta o amplía permisos, salvo `allowed-tools` de solo lectura (`Read`, `Grep`, `Glob`).
5. Un bloqueo impide dos `sync` a la vez.
6. Artefactos en español y sin commits hasta que el usuario los pida.

- A. Confirmar todos (recommended).
- B. Crate `hydor-app` desde ya.
- C. Permiso para cualquier `allowed-tools`.

**Answer:** A.

### Q9 (data): ¿Qué hace `clean` con lo adoptado?

- A. Conservarlo y avisar (recommended): `clean --force` borra también lo adoptado y lo editado a mano.
- B. Borrarlo todo.
- C. Preguntar cada vez.

**Answer:** A.

### Q10 (contracts): ¿Se confirman estos comportamientos?

1. Un archivo gestionado que se borró a mano se vuelve a crear en el siguiente `sync`.
2. `plan` con conflictos los muestra y sale con código 3.
3. `update` solo cambia `hydor.lock`; aplicar es otro `sync`.
4. Un campo de `extensions.claude` que Hydor no conoce avisa y pide permiso.
5. Se rechazan las URL git `http://` y las que llevan credenciales.
6. `--adopt-existing` desaparece, porque adoptar es automático.

- A. Confirmar todos (recommended).
- B. Todos, pero `update` aplica.
- C. Todos, pero lo borrado se respeta.

**Answer:** A.

### Q11 (infrastructure): ¿Cómo salen los binarios del MVP?

- A. Sin firmar, con checksums (recommended).
- B. Firmar desde el principio: exige cuenta de Apple Developer y certificado de firma para Windows antes de publicar.
- C. Solo Linux y Windows.

**Answer:** B.

## Terms and ADR candidates

- Términos nuevos: estado deseado, artefacto, reconciliación, adopción, concesión, diario, observación.
- Términos que cambian: plan, FileOp, trust, state.
- Candidatos a ADR: estado deseado y plan; propiedad por reconciliación; edición de JSON; confianza ampliada; lectura de git por objetos; distribución firmada; reparto de specs.

## Accepted assumptions

- Los valores de Q8 y Q10, aceptados de forma explícita.

## Later questions

Nacen de la revisión de arquitectura del 2026-12-30.

### Q12 (data): ¿Dónde se guardan las aprobaciones?

- A. En la carpeta de datos del usuario (recommended): ningún repositorio puede falsificarlas; mover el proyecto o abrir un worktree las vuelve a pedir.
- B. En el proyecto, firmadas con una clave local.
- C. En el proyecto, sin cambios.

**Answer:** A.

### Q13 (data): ¿Qué hace `sync` con lo adoptado que deja de desearse?

- A. Conservarlo y avisar (recommended).
- B. Borrarlo.
- C. Detenerse y preguntar.

**Answer:** A.

### Q14 (contracts): ¿Qué comprueba `plan --check` en un clon sin state?

- A. Solo lo commiteado (recommended): packs, lock, `.mcp.json` y `settings.json`.
- B. Todo, siempre.
- C. Solo el lock.

**Answer:** A.

### Q15 (contracts): ¿Cómo se sale de un conflicto o de una edición manual?

- A. Perfil o `--force=<destino>` (recommended): sin `forget`; excluir el recurso conserva la versión propia.
- B. Mantener `forget`, permanente.
- C. Solo `--force` global.

**Answer:** A.

**Status:** Ready, 2026-12-30
