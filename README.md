# Hydor

> Ambienta cualquier proyecto para trabajar con agentes de IA, a partir de un archivo que se versiona y se comparte.

Un **harness** es todo lo que rodea al agente para que trabaje como tu equipo: reglas, skills, subagentes, comandos, hooks y servidores MCP. Mantenerlo a mano significa copiar decenas de archivos entre repositorios, hasta que nadie sabe qué versión tiene cada uno.

Con Hydor, ese harness vive en un solo sitio, un **pack**. Cada proyecto declara qué packs usa en `hydor.toml`, y Hydor genera los archivos que entiende la herramienta, los actualiza y los quita sin tocar lo que escribiste tú.

**Estado:** funciona con Claude Code, en Windows, macOS y Linux. Todavía no hay binarios publicados: se instala desde el código.

- [Instalar](#instalar)
- [Primeros pasos](#primeros-pasos)
- [Cómo ambienta un proyecto](#cómo-ambienta-un-proyecto)
- [Comandos](#comandos)
- [`hydor.toml`](#hydortoml)
- [Crear un pack](#crear-un-pack)
- [Integración continua](#integración-continua)
- [Límites](#límites)
- [Desarrollo](#desarrollo)

## Instalar

Necesitas [Rust](https://rustup.rs) 1.100 o posterior, y git 2.31 o posterior si usas packs de un repositorio.

```bash
cargo install --locked --git https://github.com/EdwinJPA/hydor hydor-cli
hydor --version
```

## Primeros pasos

En la carpeta de tu proyecto:

```bash
hydor init                 # crea hydor.toml
hydor add ../harness       # comprueba el pack y lo añade
hydor plan                 # enseña qué va a cambiar, sin escribir nada
hydor sync                 # pregunta por lo que ejecuta comandos, y aplica
```

Después, commitea `hydor.toml` y `hydor.lock`. Quien clone el proyecto solo tiene que ejecutar `hydor sync` para tener el mismo harness.

Si no tienes un pack, [crea uno](#crear-un-pack): es una carpeta con archivos Markdown y TOML.

## Cómo ambienta un proyecto

### El recorrido

```
hydor.toml → leer packs → elegir recursos → comparar con el disco → plan → aprobar → aplicar
```

1. **Lee los packs.** Cada uno es una carpeta o un repositorio git. De un repositorio, `hydor.lock` fija el commit exacto.
2. **Elige los recursos.** Si hay un [perfil](#perfiles) activo, solo se usan los que incluye.
3. **Los traduce.** Cada recurso se convierte en los archivos que entiende Claude Code.
4. **Compara.** Mira qué hay en tu proyecto, qué generó la última vez y qué debería haber. De ahí sale el plan.
5. **Pide permiso** para todo lo que ejecuta comandos o amplía lo que el agente puede hacer.
6. **Aplica** los cambios y anota lo que escribió, para poder actualizarlo o quitarlo.

### Dónde va cada recurso

| Recurso | Para qué sirve | Dónde lo escribe Hydor |
| --- | --- | --- |
| Rule | Normas que el agente sigue, siempre o solo en ciertas rutas | `.claude/rules/<nombre>.md` |
| Skill | Un procedimiento que el agente carga cuando hace falta | `.claude/skills/<nombre>/`, con sus archivos |
| Agent | Un subagente especializado | `.claude/agents/<nombre>.md` |
| Command | Un comando `/nombre` | `.claude/commands/<nombre>.md` |
| Hook | Un programa que se ejecuta ante un evento | Una entrada en `.claude/settings.local.json`, y sus scripts en `.claude/hydor/` |
| Servidor MCP | Herramientas y datos externos para el agente | Una clave en `.mcp.json` |

Un proyecto ambientado queda así:

```
mi-app/
├── hydor.toml                     # lo que declaras             (se commitea)
├── hydor.lock                     # versión exacta de cada pack (se commitea)
├── .mcp.json                      # tus servidores y los del pack (se commitea)
├── .claude/
│   ├── rules/arquitectura.md      ┐
│   ├── skills/review/…            │
│   ├── agents/revisor.md          │ generado: git no lo muestra
│   ├── commands/notas.md          │
│   ├── hydor/harness/formato/…    │
│   └── settings.local.json        ┘
└── .hydor/state.json              # qué generó Hydor en esta copia
```

Todo son copias normales, sin enlaces simbólicos ni submódulos, así que Claude Code funciona igual aunque desinstales Hydor.

### Lo tuyo no se toca

Hydor anota en `.hydor/state.json` la huella de cada cosa que escribe. Solo cambia o borra lo que sigue exactamente como lo dejó.

| Situación | Qué hace |
| --- | --- |
| Ya había un archivo tuyo en ese destino | Se detiene sin escribir nada y te lo dice |
| Editaste a mano algo generado | Se detiene hasta que decidas: la versión del pack o la tuya |
| El archivo ya era idéntico | Lo adopta: lo gestiona, pero `clean` no lo borra |
| Un recurso sale del pack o del perfil | Lo borra, salvo que lo hayas editado |
| El proceso muere a medias | El siguiente `sync` lo detecta y termina el trabajo |

En los archivos compartidos, `.mcp.json` y `settings.local.json`, solo cambia sus propias claves y entradas. Tus servidores, tus hooks, tus comentarios y el orden se conservan:

```jsonc
{
  "mcpServers": {
    "mio": { "type": "stdio", "command": "mi-servidor" },   // tuyo: intacto
    "docs": { "type": "http", "url": "https://docs.example.com/mcp" }   // del pack
  }
}
```

Hydor nunca toca `CLAUDE.md`, `AGENTS.md`, la memoria de Claude Code, `~/.claude.json`, los permisos ni los demás ajustes. El contexto propio de cada proyecto lo escribe su equipo.

### Nada se ejecuta sin tu permiso

Un pack puede traer hooks, servidores o comandos incrustados, y eso es código que correrá en tu máquina. Hydor no instala nada de eso sin enseñártelo entero:

```
Necesitan tu aprobación
  harness:hook/formato  pide permiso por primera vez
    ejecuta  (../harness/hooks/formato/hook.toml:6)
      cuándo:
      │ evento PostToolUse, matcher Edit|Write
      qué:
      │ bash ${CLAUDE_PROJECT_DIR}/.claude/hydor/harness/formato/formatear.sh
```

- La aprobación vale para ese contenido exacto. Si cambia un solo byte, también en un script, vuelve a preguntar.
- Se guarda en tu carpeta de usuario, fuera del proyecto: un repositorio no puede traer aprobaciones puestas.
- Hydor instala los hooks, pero nunca los ejecuta. Eso lo hace Claude Code.

### Git se queda limpio

- Lo generado se oculta con `.git/info/exclude`, que es solo tuyo. No cambia el `.gitignore` del equipo.
- Lo mismo se apunta en `.worktreeinclude`, para que Claude Code lo copie a los worktrees que crea.
- En una carpeta sin git, Hydor funciona igual y no escribe ninguno de los dos.

Cada bloque va entre marcas, y tus líneas se respetan:

```
# >>> hydor .
/.claude/agents/revisor.md
/.claude/skills/review/
/.hydor/
# <<< hydor . f3ce0cc6e5e0
```

## Comandos

| Comando | Qué hace | Qué escribe |
| --- | --- | --- |
| [`hydor init`](#hydor-init) | Crea el manifiesto | `hydor.toml` |
| [`hydor add`](#hydor-add-fuente) | Comprueba un pack y lo añade | `hydor.toml` |
| [`hydor plan`](#hydor-plan) | Muestra qué cambiaría | Nada en el proyecto |
| [`hydor sync`](#hydor-sync) | Aplica los cambios | Los recursos, `hydor.lock` y `.hydor/` |
| [`hydor status`](#hydor-status) | Muestra packs y recursos | Nada |
| [`hydor update`](#hydor-update-pack) | Busca versiones nuevas | `hydor.lock` |
| [`hydor clean`](#hydor-clean) | Quita lo generado | Deja el proyecto como estaba |

### `hydor init`

Crea el `hydor.toml` más pequeño que funciona. Si ya existe, falla y no lo toca.

```toml
schema_version = 1

[project]
targets = ["claude"]
```

### `hydor add <fuente>`

Lee un pack, comprueba que es válido y lo añade a `hydor.toml`, conservando tus comentarios y tu formato. No instala nada: eso lo hace `sync`.

```bash
hydor add ../harness                                              # una carpeta
hydor add https://github.com/tu-org/harness --tag v1.2.0          # un repositorio
hydor add git@github.com:tu-org/ia.git --branch main --subdir packs/web --name web
```

```
harness añadido a hydor.toml: path+../harness
  harness:rule/arquitectura
  harness:skill/review
  harness:agent/revisor
  harness:command/notas
  harness:hook/formato
  harness:mcp/docs
```

| Opción | Descripción |
| --- | --- |
| `--tag`, `--rev`, `--branch` | Versión del repositorio. Hace falta exactamente una; si no la pones, Hydor te propone los últimos tags |
| `--subdir <carpeta>` | Carpeta del pack dentro del repositorio |
| `--name <nombre>` | Nombre del pack en este proyecto. Por defecto, el de la carpeta o el repositorio |

Una dirección puede ser `https`, `ssh` o `file`. Se rechazan las que llevan una contraseña o un token, porque acabarían commiteadas.

### `hydor plan`

Muestra lo que haría `sync`, sin escribir nada en el proyecto.

```
claude (loose)
  + .claude/agents/revisor.md                       harness:agent/revisor
  + .claude/hydor/harness/formato/formatear.sh      harness:hook/formato
  + .claude/settings.local.json#/hooks/PostToolUse  harness:hook/formato
  ~ .claude/skills/review/checklist.md              harness:skill/review
  - .claude/rules/antigua.md                        harness:rule/antigua
  ! .claude/rules/arquitectura.md                   harness:rule/arquitectura
```

`+` crea, `~` cambia, `-` borra y `!` está bloqueado: hay algo tuyo o editado, y debajo se explica cómo resolverlo. `archivo#/clave` señala la parte de un JSON que cambia.

| Opción | Descripción |
| --- | --- |
| `--diff` | Muestra las líneas que cambian en cada archivo |
| `--check` | Termina con código 2 si hay cambios y con 3 si hay conflictos. Pensado para [integración continua](#integración-continua) |

### `hydor sync`

Calcula el plan, pide las aprobaciones que falten, aplica los cambios y actualiza `hydor.lock`. Repetirlo sin cambios no escribe nada.

Por cada recurso que ejecuta comandos o amplía permisos, muestra qué hace y pregunta `¿Lo apruebas? [s/N]`. Al primer no, se detiene sin escribir nada. Si no hay una terminal, falla con código 3 en vez de preguntar.

| Opción | Descripción |
| --- | --- |
| `--approve <id>` | Aprueba un recurso sin preguntar, por ejemplo `harness:hook/formato`. Se puede repetir |
| `--yes` | Aprueba todo sin preguntar. Úsalo solo con packs que ya revisaste |
| `--force` | Recupera la versión del pack en todo lo generado que se editó a mano. Nunca pisa lo que no es de Hydor |
| `--force=<destino>` | Lo mismo con un solo destino, **aunque el archivo sea tuyo**: lo reemplaza sin guardar copia |
| `--expect-plan <hash>` | Falla si el plan ya no es el que revisaste. El hash sale de `hydor plan --json` |

Cuando algo está bloqueado, tienes dos salidas:

```
error: `.claude/rules/arquitectura.md` cambió desde el último sync
  = ayuda: para usar la versión del pack: `hydor sync --force=.claude/rules/arquitectura.md`;
    para conservar la tuya, excluye `harness:rule/arquitectura` en el perfil
```

### `hydor status`

Muestra los packs con su versión y cómo está cada recurso.

```
Packs
  harness  1.2.0  path+../harness
           Agents, hooks y reglas del equipo

Recursos
  editado       harness:rule/arquitectura
  aplicado      harness:skill/review
  aplicado      harness:hook/formato
```

Con un perfil activo, los recursos que quedan fuera aparecen como `no incluido`.

| Opción | Descripción |
| --- | --- |
| `--check-updates` | Pregunta a los repositorios si hay una versión más nueva de cada pack |

### `hydor update [pack]`

Vuelve a mirar a qué commit apunta cada rama o tag y lo anota en `hydor.lock`. No toca nada más: revisa después con `hydor plan` y aplica con `hydor sync`. Sin nombre, actualiza todos los packs.

```
  harness  aff5f45 → e44ed0f

hydor.lock actualizado; revisa los cambios con `hydor plan`
```

- **Si usas `branch`**, `update` avanza al último commit.
- **Si usas `tag`**, cambia el tag en `hydor.toml` y ejecuta `hydor sync`.
- **Si usas una carpeta**, no hace falta: `sync` siempre lee lo que hay en ella.

### `hydor clean`

Quita del proyecto lo que generó Hydor: archivos, claves, hooks, bloques de git, las carpetas que creó y las aprobaciones. `hydor.toml` y `hydor.lock` se quedan, así que un `sync` posterior lo repone todo.

Lo que editaste a mano y lo que ya existía antes se conserva, y se nombra:

```
Borrados: 9. Conservados: 1.
aviso: se conserva `harness:rule/arquitectura`, porque alguien lo editó: `.claude/rules/arquitectura.md`
  = ayuda: ejecuta `hydor clean --force` para borrarlo también
```

| Opción | Descripción |
| --- | --- |
| `--force` | Borra también lo editado a mano y lo adoptado |

### Opciones de todos los comandos

| Opción | Descripción |
| --- | --- |
| `--project <ruta>` | Raíz del proyecto. Por defecto, la carpeta actual |
| `--profile <nombre>` | Usa otro perfil solo en esta ejecución |
| `--json` | Un único documento JSON en la salida, también si hay un error. Nunca pregunta |
| `-v`, `-vv` | Muestra las etapas y su duración; con `-vv`, cada operación |
| `--no-color` | Sin colores. También respeta `NO_COLOR` |
| `-h`, `-V` | Ayuda y versión |

| Código de salida | Significado |
| --- | --- |
| 0 | Todo bien |
| 1 | Error de uso, de un pack o al escribir |
| 2 | `plan --check` encontró cambios |
| 3 | Hace falta que decidas: un conflicto, algo editado o una aprobación |

## `hydor.toml`

```toml
schema_version = 1

[project]
targets = ["claude"]
profile = "backend"

[sources]
harness = { git = "https://github.com/tu-org/harness", tag = "v1.2.0" }
estilo = { path = "../estilo" }

[profiles.backend]
include = ["harness:*", "estilo:rule/*"]
exclude = ["harness:command/notas"]

[profiles.ligero]
include = ["*:rule/*"]

[targets.claude]
hooks_file = "local"
```

El nombre de cada fuente es el que identifica sus recursos: `harness:skill/review` es la skill `review` del pack `harness`.

### Perfiles

Un perfil elige qué recursos usa un proyecto. Se aplica primero `include` y luego `exclude`; sin perfil, entra todo.

| Patrón | Incluye |
| --- | --- |
| `harness:*` | Todo el pack |
| `harness:skill/*` | Todas sus skills |
| `harness:skill/review` | Una sola |
| `*:hook/*` | Los hooks de todos los packs |

Los tipos son `rule`, `skill`, `agent`, `command`, `hook` y `mcp`. Un patrón que no coincide con nada es un error, porque casi siempre es una errata.

### Lo que cambia cada persona

`hydor.toml` es del equipo. Para elegir otro perfil solo en tu copia, crea `hydor.local.toml`, que git no muestra:

```toml
schema_version = 1

[project]
profile = "ligero"
```

Tus preferencias para todos los proyectos van en `~/.config/hydor/config.toml`, o `%APPDATA%\hydor\config.toml` en Windows. Gana lo más cercano: `--profile`, después `hydor.local.toml`, `hydor.toml` y tu archivo de usuario. Estos archivos solo pueden cambiar el perfil y las opciones de `[targets]`, para que dos personas con el mismo `hydor.lock` partan de los mismos packs.

### Hooks compartidos

Por defecto, los hooks van a `.claude/settings.local.json`, que es personal. Con `hooks_file = "project"` van a `.claude/settings.json`, que se commitea.

## Crear un pack

Un pack es una carpeta con un `hydor-pack.toml`. Todas las demás carpetas son opcionales:

```
harness/
├── hydor-pack.toml
├── rules/arquitectura.md
├── skills/review/
│   ├── SKILL.md
│   └── checklist.md
├── agents/revisor.md
├── commands/notas.md
├── hooks/formato/
│   ├── hook.toml
│   └── formatear.sh
└── mcp/docs.toml
```

El nombre de cada recurso es el de su archivo o carpeta, en minúsculas y con guiones.

**`hydor-pack.toml`**

```toml
schema_version = 1

[pack]
name = "harness"
version = "1.2.0"
description = "Agents, hooks y reglas del equipo"
```

**`rules/arquitectura.md`**: con `paths`, la regla solo se carga al trabajar en esos archivos.

```markdown
---
paths:
  - "src/**"
---
El dominio no importa nada de infraestructura.
```

**`skills/review/SKILL.md`**: la descripción le dice al agente cuándo usarla. Los demás archivos de la carpeta viajan con ella.

```markdown
---
description: Revisa un cambio antes de integrarlo
---
1. Lee `checklist.md`.
2. Revisa el diff punto por punto.
```

**`agents/revisor.md`**: puede usar skills y servidores de los packs; Hydor comprueba que existan.

```markdown
---
description: Revisor de código. Úsalo cuando pidan revisar cambios.
model: sonnet
skills: [review]
mcp_servers: [docs]
---
Eres un revisor de código exigente y concreto.
```

**`commands/notas.md`**: se invoca con `/notas`.

```markdown
---
description: Genera notas de versión desde los commits
argument_hint: "[tag-anterior]"
---
Lee los commits desde $ARGUMENTS y agrúpalos por tipo.
```

**`hooks/formato/hook.toml`**: `event` es `session_start`, `user_prompt_submit`, `pre_tool_use`, `post_tool_use` o `stop`.

```toml
event = "post_tool_use"
matcher = "Edit|Write"
timeout = 60

[run]
program = "bash"
args = ["${pack_root}/formatear.sh"]
```

Un hook sin scripts cabe en un solo archivo, `hooks/<nombre>.toml`, con `command = "…"` en lugar de `program` y `args`.

**`mcp/docs.toml`**: un servidor es `[http]` o `[stdio]`, este último con `command`, `args` y `env`.

```toml
description = "Documentación interna"

[http]
url = "https://docs.example.com/mcp"
headers = { Authorization = "Bearer ${env:DOCS_TOKEN}" }
```

Escribe los secretos siempre como `${env:VARIABLE}`. Hydor rechaza una contraseña escrita en `env` o en `headers`, pero no puede detectarla en `args` ni en la dirección.

Los campos propios de Claude Code que Hydor no conoce van en `extensions.claude`, y los que amplían permisos también piden aprobación:

```yaml
extensions:
  claude:
    allowed-tools: Read, Grep, Glob
```

## Integración continua

```bash
hydor plan --check
```

En un clon limpio comprueba que los packs son válidos, que `hydor.lock` corresponde a `hydor.toml` y que lo commiteado, como `.mcp.json`, está al día. No exige los archivos que git ignora.

Con `--json`, cada aviso y error lleva un `code` estable, como `fs.conflict` o `trust.required`, para que otra herramienta decida sin leer el texto.

## Límites

- Solo genera para Claude Code. El núcleo está separado de la herramienta para poder añadir otras.
- No gestiona permisos, estilos de salida ni otros ajustes de Claude Code.
- Claude Code crea sus worktrees en `.claude/worktrees/`. Desde ahí, un pack de una carpeta de fuera del repositorio, como `../harness`, no se encuentra: lo ya generado funciona, pero `plan` y `sync` fallan. Usa un repositorio git o una carpeta dentro del proyecto.

## Desarrollo

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo doc --workspace --no-deps
cargo deny check          # requiere cargo-deny
```

| Crate | Responsabilidad |
| --- | --- |
| `hydor-core` | Modelo, lectura de packs, perfiles y cálculo del plan. Sin disco ni red |
| `hydor-source` | Obtener los packs de carpetas y repositorios git |
| `hydor-fs` | Leer y escribir el proyecto de forma atómica |
| `hydor-target-claude` | Traducir los recursos a Claude Code |
| `hydor-cli` | El comando `hydor` |

El comportamiento esperado está descrito en [`openspec/specs/`](openspec/specs).

## Licencia

[MIT](LICENSE)
