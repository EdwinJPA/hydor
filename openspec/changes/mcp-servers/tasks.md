# Tasks

## 1. Lectura y validación

- [x] 1.1 Escribir las pruebas de `pack/mcp.rs`, `documented_servers_and_agent_parse` y las de secretos; fallan
- [x] 1.2 Implementar `McpServer`, `Setting` y `validate.literal_secret`; pasan
- [x] 1.3 Escribir las pruebas de referencias a servidores; añadir `mcp_servers`; pasan

## 2. Claves de objeto

- [x] 2.1 Escribir `json_key_rows` y la ida y vuelta con claves; fallan
- [x] 2.2 Implementar `Set`, `Unset` y las filas para claves; pasan
- [x] 2.3 Ampliar `--force=<destino>` con `<archivo>#<puntero>`; una prueba resuelve el conflicto de `db`

## 3. Claude Code

- [x] 3.1 Escribir las pruebas de `mcp.rs` y `documented_server_matches`; fallan
- [x] 3.2 Implementar la traducción y las concesiones; pasan

## 4. Recorrido completo

- [x] 4.1 Escribir las pruebas de `tests/mcp.rs` y `sentinel_value_never_appears`; pasan
- [x] 4.2 Ampliar la recuperación y el pack `reference` con claves; pasan en Windows (los otros dos, en 5.1)
- [x] 4.3 Comprobar `docs/architecture/target-claude.md` contra el código y la documentación vigente de MCP; corregir la diferencia

## 5. Validation loop

- [ ] 5.1 Every final gate passes. En Windows, todas; falta `check.yml` en Linux y macOS
- [x] 5.2 Evaluate every scenario, with another agent if the user approved it
- [x] 5.3 Review the diff, and its security if needed, with another agent if the user approved it
- [x] 5.4 Fix serious findings and repeat, three rounds at most
- [ ] 5.5 verification.md: evidence per scenario and NFR, then mark every task as done, this one included

## Closing

- `openspec validate mcp-servers --strict` passes
- docs/architecture/feedback.md updated
- Roadmap status Done
- Change archived
