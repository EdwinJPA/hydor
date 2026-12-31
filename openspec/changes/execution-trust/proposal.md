# Proposal

## Why

Un pack es código de otra persona. Hoy puede llevar hooks escondidos en una skill o saltarse las confirmaciones de Claude Code con `allowed-tools`, y Hydor es quien lo instalaría.

## What Changes

- Skills, commands y agents con concesiones dejan de ser un error y pasan a pedir aprobación.
- `sync` pregunta, con el comando o el permiso exacto; `--yes` y `--approve <id>` responden por adelantado.
- Aprobaciones guardadas fuera del proyecto.
- `plan` y `--json` muestran las concesiones pendientes.

## Architecture

- **Increment:** `trusted-execution`
- **ADRs:** ADR-0008, ADR-0012
- **Components and modules:** `trust` en `hydor-core`; `extensions` y `embedded` en el target; `approvals` en `hydor-fs`; `ui::prompt`
- **Data written / read:** aprobaciones
- **Contracts provided / consumed:** archivo de aprobaciones; `trust` y `action: "approve"` en `--json`
- **NFRs:** NFR-6

## Capabilities

### New Capabilities

- `execution-trust`: pedir, guardar e invalidar aprobaciones.

### Modified Capabilities

- `claude-output`: los recursos que piden permisos ya no se rechazan, tampoco los agents.

## Impact

Todos los crates menos `hydor-source`. Entra `etcetera`.

## Definition of done

- Ningún recurso con concesiones se escribe sin aprobación vigente, con un caso por cada tipo de concesión.
- Un proyecto con aprobaciones falsificadas dentro no consigue nada.
