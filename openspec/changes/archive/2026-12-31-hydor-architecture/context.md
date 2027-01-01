# Context

## Rules for this change

- Mark [new], [modified] or [removed]; omit what does not change.
- An N/A artifact holds only its reason.
- A significant decision found later adds a Proposed ADR.
- Idioma: español, como fija `CLAUDE.md`. Los encabezados de las plantillas y las palabras clave de OpenSpec se conservan en inglés.
- Los ADR usan la plantilla y la numeración de cuatro dígitos de `docs/adr/0000-plantilla.md`, para publicarse sin reescribirlos.
- Los contratos se publican en `docs/specs/`, no en `docs/contracts/` (Q3 de `grill-me.md`).

## Request

- **Goal:** plan de trabajo de inicio a fin para desarrollar Hydor, con los schemas de OpenSpec, pruebas unitarias y de integración; antes, investigar el proyecto y proponer mejoras de arquitectura.
- **Why now:** la documentación inicial está lista (S0.1 y S0.2) y el código empieza en S0.3. Corregir el diseño ahora no cuesta migraciones.
- **System:** existente en documentación, sin código.
- **Constraints:** Rust; seis recursos para Claude Code; software propietario, sin dependencias copyleft; Hydor nunca toca `CLAUDE.md`, `AGENTS.md`, la memoria ni `~/.claude.json`.

## Sources

- `docs/vision.md`: problema, objetivos, no-objetivos y criterios de éxito.
- `docs/architecture/overview.md`, `ir.md`, `target-claude.md`: pipeline, crates, modelo y traducción.
- `docs/specs/manifest.md`, `pack.md`, `lock-and-state.md`, `cli.md`: formatos y contratos.
- `docs/adr/0001` a `0008`: decisiones aceptadas.
- `docs/roadmap.md`: hitos M0 a M4 y slices S0.1 a S12.
- Documentación oficial de Claude Code, leída el 2026-12-30: [skills](https://code.claude.com/docs/en/skills), [sub-agents](https://code.claude.com/docs/en/sub-agents), [hooks](https://code.claude.com/docs/en/hooks), [mcp](https://code.claude.com/docs/en/mcp), [worktrees](https://code.claude.com/docs/en/worktrees).
- Productos comparables: [APM de Microsoft](https://github.com/microsoft/APM), [dotagents de Sentry](https://github.com/getsentry/dotagents), [AGPM](https://docs.rs/crate/agpm-cli/0.4.12) y [Nodus](https://docs.rs/crate/nodus/0.13.0).
- Registro de crates.io, consultado el 2026-12-30: versiones, licencias y MSRV.

### Hallazgos de la investigación

| # | Hallazgo | Evidencia | Dónde se resuelve |
| --- | --- | --- | --- |
| H1 | El target tendría que proponer `Delete`, pero no conoce el state | `overview.md` (trait `Target`), glosario («Plan») | ADR-0009 |
| H2 | `.mcp.json` se commitea y `.hydor/state.json` no: cada compañero vería conflictos | `lock-and-state.md`, regla 3 | ADR-0010 |
| H3 | Si el proceso muere a mitad del plan, los archivos escritos quedan fuera del state | `lock-and-state.md`, regla 1: solo cubre el fallo, no la muerte | ADR-0010 |
| H4 | «Nunca reescribe el resto del archivo» contradice «formato estable al reescribir: 2 espacios, LF» | ADR-0006 frente a `target-claude.md` | ADR-0011 |
| H5 | `clean` no puede dejar el proyecto igual: el state no guarda qué archivos, carpetas y objetos JSON creó Hydor | `vision.md` frente a `lock-and-state.md` | ADR-0010, `data.md` |
| H6 | Skills, agents y commands también ejecutan o amplían permisos (`hooks`, `permissionMode`, `allowed-tools`, `` !`comando` ``) y no piden confirmación | Documentación de skills y sub-agents | ADR-0012 |
| H7 | El checkout y `git archive` cambian los bytes en Windows (`autocrlf`, `.gitattributes`); los objetos crudos no | Prueba local con git 2.56 | ADR-0013 |
| H8 | El hash de un pack `path` incluiría `.git/` o `node_modules/` | `lock-and-state.md`: «contenido normalizado del pack», sin definir | `contracts.md` |
| H9 | Un servidor MCP con `url` y sin `type` es un error y Claude Code lo omite | Documentación de MCP | `contracts.md` |
| H10 | `RelPath` admite `:`, puntos finales y nombres que solo difieren en mayúsculas | `ir.md` | `contracts.md` |
| H11 | Nada impide escribir a través de un symlink del proyecto | `lock-and-state.md`, `overview.md` | `crosscutting.md` |
| H12 | `hydor-source` escribe `hydor.lock`, pero solo `hydor-fs` puede escribir en el proyecto | `lock-and-state.md` frente a la regla 4 de `overview.md` | `c4.md` |
| H13 | Opciones de target tipadas en el núcleo y códigos `validate.*` propios de Claude obligan a tocar `hydor-core` por cada target | `vision.md`, criterio 4 | `c4.md`, `contracts.md` |
| H14 | En un worktree falta el state: Hydor vería todo como ajeno | `target-claude.md`, «Ocultar y worktrees» | `contracts.md`, EXP-1 |
| H15 | `skills` y `mcpServers` de un agent son listas YAML de nombres; una skill con `disable-model-invocation: true` no se puede precargar | Documentación de sub-agents. Cierra el punto 3 de S0.2 | `contracts.md` |
| H16 | `serde_yaml` no tiene mantenimiento y `serde_yml` tiene un aviso de seguridad | [RUSTSEC-2025-0068](https://rustsec.org/advisories/RUSTSEC-2025-0068) | `strategy.md` |
| H17 | El plan no llega a los usuarios: falta distribuir binarios | `docs/roadmap.md` | ADR-0014 |
| H18 | Ya hay competidores con lockfile y aprobación de hooks, dos de ellos en Rust: el binario único no basta para diferenciarse | APM, AGPM, Nodus | `strategy.md`, RSK-6 |

## Baseline

- `docs/vision.md`, `docs/glossary.md`, `docs/roadmap.md`
- `docs/architecture/overview.md`, `docs/architecture/ir.md`, `docs/architecture/target-claude.md`
- `docs/specs/manifest.md`, `docs/specs/pack.md`, `docs/specs/lock-and-state.md`, `docs/specs/cli.md`
- `docs/adr/0001` a `docs/adr/0008`
- `CLAUDE.md`, `README.md`, `docs/README.md`, `.claude/skills/implementar-slice/SKILL.md` y `.claude/agents/revisor-arquitectura.md`: citan la hoja de ruta, la fuente de verdad o quién escribe el lock

## Code

- Ninguno. No hay `Cargo.toml`, integración continua ni remoto de git.

## Specs

`openspec/specs/` está vacío.

## Feedback to address

Ninguno: `docs/architecture/feedback.md` no existe.

## Implementation schemas

- `coder`: funcionalidad con decisiones, contratos o dependencias.
- `quick-change`: cambio en una sola zona ya especificada.
- `spike`: experimento que responde una pregunta.
- `bugfix`: defecto; hoy no hay ninguno.

## Next identifiers

FR-1, NFR-1, CON-1, ASM-1, RSK-1, EXP-1, ADR-0009.

## Gaps

- Sin remoto en GitHub: bloquea `workspace-foundation` en su comprobación de integración continua, no antes.
- Licencia comercial sin definir: bloquea `release-binaries`.
- Cuentas de firma (Apple Developer y certificado de Windows) sin contratar: bloquea `release-binaries`.
- `.worktreeinclude` no documenta si cuenta lo ignorado por `.git/info/exclude`: no bloquea; EXP-1 lo responde antes de `git-visibility`.

**Read at:** f0ee574
