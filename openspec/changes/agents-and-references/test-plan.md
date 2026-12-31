# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| resource-validation / Referencias a skills | unit | `hydor-core/src/select/link.rs`: `prefers_same_pack`, `finds_unique_match_in_other_pack`, `rejects_ambiguous_name`, `locates_unresolved_reference`, `suggests_similar_name`, `rejects_reference_to_other_kind` |
| resource-validation / Nombres únicos | unit | `hydor-core/src/select/validate.rs`: `rejects_duplicate_name_across_packs` |
| pack-format / Lectura de agents | unit | `hydor-core/src/pack/agent.rs`: `reads_agent`, `rejects_empty_prompt`, `rejects_name_mismatch` |
| claude-output / Agent | unit | `hydor-target-claude/src/agent.rs`: `renders_agent_with_skills` (snapshot), `warns_about_skill_that_cannot_be_preloaded`, `accepts_plan_mode`, `bypass_mode_needs_trust`, `rejects_inline_servers` |
| Mensaje completo | e2e | `hydor-cli/tests/references.rs`: `explains_unresolved_reference` (snapshot en texto y JSON) |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-12 | `explains_unresolved_reference` | Código, posición y ayuda |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| `docs/specs/pack.md`, ejemplo de agent | consumer | `hydor-core/tests/docs.rs`: `documented_agent_parses`, sin `mcp_servers` hasta `mcp-servers` |

## Migration tests

N/A.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Pack → agente | `bypassPermissions` y servidores en línea | `bypass_mode_needs_trust`, `rejects_inline_servers` |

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
