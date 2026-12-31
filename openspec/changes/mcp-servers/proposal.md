# Proposal

## Why

Configurar un servidor MCP en cada proyecto acaba con tokens escritos en `.mcp.json` y commiteados. Un pack puede distribuir la configuración y dejar el secreto en el entorno de cada persona.

## What Changes

- Lectura de servidores stdio y HTTP.
- Error si un valor sensible está escrito tal cual.
- Edición y reconciliación de claves de objeto en `.mcp.json`.
- Referencias de un agent a servidores.

## Architecture

- **Increment:** `trusted-execution`
- **ADRs:** ADR-0007, ADR-0010, ADR-0011, ADR-0012
- **Components and modules:** `pack::mcp`, `select`, `reconcile`; `mcp` en el target; `json_edit`
- **Data written / read:** `.mcp.json`; `json_keys` del state
- **Contracts provided / consumed:** formato de pack, `.mcp.json`
- **NFRs:** NFR-3, NFR-4, NFR-6, NFR-14

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `pack-format`: servidores MCP.
- `claude-output`: su traducción.
- `shared-json`: claves de objeto.
- `resource-validation`: referencias a servidores y secretos.

## Impact

`hydor-core`, `hydor-target-claude`, `hydor-fs`. Sin dependencias nuevas.

## Definition of done

- Los servidores del equipo quedan intactos y ningún valor del entorno aparece en ninguna salida.
