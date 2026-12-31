# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| resource-validation / Referencias a skills | unit | `hydor-core/src/select.rs`: `prefers_same_pack`, `finds_unique_match_in_other_pack`, `rejects_ambiguous_name`, `locates_unresolved_reference`, `suggests_similar_name`, `rejects_reference_to_other_kind` |
| resource-validation / Nombres únicos | unit | `hydor-core/src/select.rs`: `rejects_duplicate_name_across_packs` |
| pack-format / Lectura de agents | unit | `hydor-core/src/pack/resources.rs`: `reads_agent`, `rejects_incomplete_agents`, `rejects_files_that_cannot_be_a_resource` |
| claude-output / Agent | unit | `hydor-target-claude/src/agent.rs`: `renders_agent_with_skills`, `accepts_modes_that_do_not_widen`, `other_modes_need_trust`, `rejects_inline_servers`; `src/lib.rs`: `warns_about_skill_that_cannot_be_preloaded` |
| Mensaje completo | e2e | `hydor-cli/tests/text_resources.rs`: `explains_unresolved_reference` (snapshot) |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-12 | `explains_unresolved_reference` | Código, posición y ayuda |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| `docs/specs/pack.md`, ejemplo de agent | consumer | `hydor-core/tests/docs.rs`: `documented_servers_and_agent_parse`, en `mcp-servers`: el ejemplo usa `mcp_servers` |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Pack → agente | `bypassPermissions` y servidores en línea | `other_modes_need_trust`, `rejects_inline_servers` |

## Doubles and fixtures

Los packs se construyen en memoria con `PackTree`.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| Agent activo | Tras `hydor sync`, `/agents` en Claude Code lo muestra, y al usarlo conoce la skill precargada |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; pruebas del crate que cambia
- **Final:** `cargo test --workspace --all-features`; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde en los tres sistemas
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
