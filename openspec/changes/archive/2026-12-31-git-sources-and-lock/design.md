# Design

## Context

**Goals:** que git solo sirva para traer objetos y que el camino habitual no lo ejecute.

**Non-goals:** limpiar la caché, `gix`, LFS y fuentes comprimidas.

## Structure

| Module | Responsibility | May depend on |
| --- | --- | --- |
| `hydor-core::git` | `GitUrl`, `GitRef`, `CommitId`: qué se acepta, sin ejecutar nada | `id` |
| `hydor-core::manifest` | `Source::Git` | `git` |
| `hydor-source::git` | Trait `Git` y `SystemGit` | `hydor-core` |
| `hydor-source::cache` | `git/` y `trees/`, bloqueos y verificación | `hydor-core` |
| `hydor-source::resolve` | Una fuente y su entrada del lock → pack y entrada nueva | `git`, `cache` |
| `hydor-cli::app::update` | Resolver de nuevo y escribir el lock | `resolve` |

## Interfaces

```rust
pub enum Source { Path { path: String }, Git { url: GitUrl, reference: GitRef, subdir: Option<RelPath> } }
pub enum GitRef { Tag(String), Rev(String), Branch(String) }

pub trait Git {
    fn find(&self, repo: &Path, url: &GitUrl, reference: &GitRef) -> Result<Option<CommitId>, GitError>;
    fn expand(&self, repo: &Path, url: &GitUrl, commit: &str) -> Result<Option<CommitId>, GitError>;
    fn fetch(&self, repo: &Path, url: &GitUrl, commit: &CommitId) -> Result<(), GitError>;
    fn read_pack(&self, repo: &Path, commit: &CommitId, subdir: Option<&RelPath>, label: &str, limits: &Limits) -> Result<Result<PackTree, Diagnostics>, GitError>;
}

pub struct GitSource<'a> { pub name: &'a Name, pub url: &'a GitUrl, pub reference: &'a GitRef, pub subdir: Option<&'a RelPath>, pub label: &'a str, pub location: &'a Location }
impl GitSource<'_> {
    pub fn resolve(&self, locked: Option<&LockedPack>, cache: &Cache, git: &dyn Git) -> Result<(PackTree, LockedPack), Diagnostics>;
    pub fn latest(&self, cache: &Cache, git: &dyn Git) -> Result<CommitId, Diagnostic>;
}
```

Órdenes de git, siempre con `Command` y argumentos separados:

- `git init --bare --template= <repo>`
- `git ls-remote -- <url> <refs>`; un tag anotado se resuelve a su commit con `^{}`
- `git fetch --no-tags --depth 1 -- <url> <commit>`; si el servidor lo rechaza, todas las ramas y los tags, sin límite de profundidad, y se comprueba que el commit existe
- `git ls-tree -r -z -l <commit> -- <carpetas>`; con `subdir`, delante de cada carpeta
- `git cat-file --batch`

Un `rev` abreviado se busca descargando las ramas y los tags, con `git rev-parse --verify <rev>^{commit}`.

Entorno: `GIT_TERMINAL_PROMPT=0` sin terminal o con `--json`, `GIT_ALLOW_PROTOCOL=https:ssh:file`, `GIT_LFS_SKIP_SMUDGE=1` y `LC_ALL=C`. Se quitan `GIT_DIR`, `GIT_WORK_TREE` y `GIT_INDEX_FILE`.

## Errors

- `ls-tree -l` da el tamaño de cada objeto: los límites de NFR-9 se comprueban antes de leerlos.
- Códigos nuevos: `source.git_not_found`, `source.git_too_old`, `source.unreachable`, `source.ref_not_found`, `source.commit_missing`, `source.hash_mismatch`, `source.unknown_pack`, `source.cache_io`, `manifest.invalid_source`, `manifest.invalid_url`, `manifest.url_with_credentials`, `pack.submodule`, `pack.lfs_pointer`.
- La salida de git se incluye en el diagnóstico tras quitar cualquier credencial.

## Data

- Caché: `<caché>/hydor/`, o `HYDOR_CACHE_DIR`. `trees/<hash>/` contiene el pack normalizado; al usarlo se vuelve a calcular el hash y, si difiere, se borra y se regenera.
- El lock se escribe al final del `sync` o en `update`, siempre con un cambio de nombre desde `.hydor/lock.tmp`.

## Concurrency

- Un bloqueo por repositorio bare durante la descarga. Los árboles se preparan en una carpeta temporal y se cambian de nombre; si otro proceso llegó antes, se usa el suyo.
- Las fuentes se resuelven de una en una. Si NFR-8 no se cumple con la caché llena, el problema no es este.

## Dependencies

Ninguna nueva. Git 2.31 o posterior.

## Security

| Trust boundary | Threat | Mitigation |
| --- | --- | --- |
| Manifiesto → git | Opciones, transportes u otra máquina en la URL | Se valida al leer, también lo que git decodifica; `--` y lista de protocolos |
| Carpeta del proyecto → git | Un proyecto clonado con forma de repositorio bare, cuya configuración ejecuta comandos | Toda orden se ejecuta en el repositorio de la caché y con `--git-dir` |
| Lock → pack | Un commit legítimo con el hash de otro pack | La caché guarda qué contenido tiene cada versión |
| Repositorio → máquina | Hooks, filtros o submódulos | Repositorio bare sin plantilla y sin checkout |
| Repositorio → memoria | Objeto enorme, o un árbol con billones de rutas en pocos bytes | Tamaño comprobado antes de leer; al superar el límite se detiene git, que en Windows sigue escribiendo aunque nadie lea |
| Muerte → caché | Un repositorio a medias o con un `.lock` huérfano | Se quitan los `.lock`, y lo que no se puede leer se descarga otra vez |
| Servidor → máquina | git que no termina | 10 minutos como mucho, y un minuto casi sin datos en `https` |
| git → pantalla | Credenciales en la salida | Se quitan |

## Observability

- `-vv` muestra cada orden de git, sin credenciales, y su duración. `-v`, si cada fuente salió de la caché.

## Performance

| NFR | Budget | Measurement |
| --- | --- | --- |
| NFR-8 | Mediana < 500 ms | `perf_plan`: pack generado con 200 recursos, caché llena, binario release, 10 ejecuciones tras una de calentamiento |

## Decisions

- `resolve` trabaja con una fuente cada vez: `sync` pasa la entrada del lock y `update` no pasa ninguna. Así no hace falta un modo aparte, y los `path` siguen el mismo recorrido en `app::project`.
- Las pruebas de `hydor-source` usan repositorios reales en carpetas temporales. Los nombres que el sistema no admite se crean con `git fast-import`, que no los escribe en disco.
- La caché de árboles evita git en el camino habitual: en Windows, crear un proceso cuesta decenas de milisegundos.
- `perf_plan` es una prueba ignorada por defecto que `check.yml` ejecuta en release en Linux y Windows, no un `criterion`: hay un umbral que cumplir, no una curva que estudiar.

## Risks

- Los runners compartidos dan tiempos variables → se usa la mediana y el presupuesto deja margen. Si falla sin cambios, se mide antes de tocar el umbral.

## Architecture feedback

None

## Open questions

None
