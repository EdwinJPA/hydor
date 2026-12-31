# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| pack-format / Lectura de rules | unit | `hydor-core/src/pack/resources.rs`: `reads_rule_with_paths`, `reads_rule_without_frontmatter`, `rejects_invalid_globs` |
| pack-format / Lectura de commands | unit | `hydor-core/src/pack/resources.rs`: `reads_command_with_argument_hint`, `rejects_files_that_cannot_be_a_resource` |
| claude-output / Rule | unit | `hydor-target-claude/src/rule.rs`: `renders_rule_with_paths`, `renders_rule_without_frontmatter` |
| claude-output / Command | unit | `hydor-target-claude/src/command.rs`: `renders_command`, `rejects_paths_field`, `body_cannot_bring_its_own_frontmatter` |
| claude-output / Nombre de invocación único | unit | `hydor-target-claude/src/lib.rs`: `rejects_skill_and_command_with_same_name` |
| Recorrido completo | e2e | `hydor-cli/tests/text_resources.rs`: `text_resources_sync_and_clean` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-1 | El pack `reference` gana una rule y un command; se actualiza su hash esperado | Igual en los tres sistemas |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| `docs/specs/pack.md`, ejemplos de rule y command | consumer | `hydor-core/tests/docs.rs`: `documented_rule_parses`, `documented_command_parses` |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Pack → agente | Command con un comando incrustado | `embedded_command_in_command_needs_trust` |

## Doubles and fixtures

Los packs se crean en la prueba; el pack `reference` tiene un recurso de cada tipo.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Rule y command activos | Tras `hydor sync`, Claude Code lista el command en `/` y aplica la rule al abrir un archivo de `paths` |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
