# Clients

## Línea de comandos `hydor`

- **Platforms:** CON-4.
- **Rendering or execution:** proceso corto, sin demonio; un hilo salvo que NFR-8 exija otra cosa.
- **Modules and navigation:** `app`, con un caso de uso por comando, y `ui`, con texto, JSON y preguntas. `app` no imprime ni pregunta, para que la aplicación gráfica pueda usar el binario o, más adelante, esa misma capa.
- **State and offline:** con los packs en caché y el lock presente, `plan`, `sync`, `status` y `clean` funcionan sin conexión.
- **Contracts consumed:** `docs/specs/manifest.md`, `docs/specs/pack.md`, `docs/specs/lock-and-state.md`.
- **Design system:** N/A: salida de texto.
- **Accessibility:** ningún dato depende solo del color: cada cambio lleva `+`, `~`, `-` o `!`. Se respetan `NO_COLOR` y `--no-color`. Se comprueba con snapshots sin color.
- **Languages:** mensajes en español; códigos, claves JSON y nombres de comandos en inglés.
- **Performance budget:** NFR-8.
- **Security:** nunca muestra valores de variables de entorno; escapa los caracteres de control que vengan de un pack antes de imprimirlos, para que un comando no se pueda disfrazar en la confirmación.
- **Commands and exit codes:** `docs/specs/cli.md`. Códigos 0 a 3. `plan` con bloqueos sale con 3.
