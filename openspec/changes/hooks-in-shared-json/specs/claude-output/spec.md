## ADDED Requirements

### Requirement: Hook en Claude Code

Hydor MUST añadir cada hook al arreglo de su evento, en el archivo que indica `hooks_file`, y sus assets en `.claude/hydor/<pack>/<hook>/`.

#### Scenario: Forma exec con asset

- **GIVEN** un hook `check-secrets` del pack `harness`, con `program = "bash"` y `args = ["${pack_root}/check.sh"]`
- **WHEN** se planea
- **THEN** la entrada tiene `command: "bash"` y `args` con `${CLAUDE_PROJECT_DIR}/.claude/hydor/harness/check-secrets/check.sh`

#### Scenario: Forma shell con ruta

- **GIVEN** un hook shell que usa `${project_dir}`
- **WHEN** se planea
- **THEN** la ruta va entre comillas dobles, para que funcione con espacios

#### Scenario: Evento propio de Claude Code

- **GIVEN** un hook con `event = "stop"` y `extensions.claude.event = "SubagentStop"`
- **WHEN** se planea
- **THEN** la entrada va en `/hooks/SubagentStop`

#### Scenario: Siempre es una concesión

- **GIVEN** cualquier hook
- **WHEN** se planea
- **THEN** su concesión `runs_command` muestra el comando completo, tal como se ejecutará

### Requirement: Hooks portables

Hydor MUST rechazar lo que no puede funcionar y avisar de lo que falla en algún sistema.

#### Scenario: Variable sin shell

- **GIVEN** un hook shell con `${env:TOKEN}` y sin `shell`
- **WHEN** se planea
- **THEN** el diagnóstico es `validate.shell_required_for_env`

#### Scenario: Variable en forma exec

- **GIVEN** un hook exec con `${env:TOKEN}` en `args`
- **WHEN** se planea
- **THEN** el diagnóstico es `validate.env_in_exec`

#### Scenario: Script como programa

- **GIVEN** un hook exec con `program = "${pack_root}/check.sh"`
- **WHEN** se planea
- **THEN** el aviso `validate.exec_script_not_portable` propone usar el intérprete

#### Scenario: Matcher que se ignora

- **GIVEN** un hook de `stop` con `matcher`
- **WHEN** se planea
- **THEN** aparece el aviso `target.claude.matcher_ignored`
