# Test plan

## Scenarios

| Spec / scenario | Level | Test |
| --- | --- | --- |
| N/A: `skip_specs` | integration | `hydor-cli/tests/version.rs`: `prints_version`, `unknown_argument_exits_with_one` |
| Reglas entre crates | integration | `hydor-cli/tests/architecture.rs`: `workspace_respects_dependency_rules`, `detects_target_depending_on_fs` |
| Pureza | integration | `hydor-cli/tests/architecture.rs`: `pure_crates_have_no_io`, `detects_std_fs_in_core`, `detects_hash_map_in_target` |

## NFRs

| NFR | Measurement | Threshold |
| --- | --- | --- |
| NFR-10 | `check.yml` en tres sistemas | Todos en verde |
| NFR-11 | `workspace_respects_dependency_rules` | 0 aristas prohibidas |
| NFR-13 | `cargo deny check` | 0 licencias fuera de la lista y 0 avisos |

## Contract tests

| Contract | Provider or consumer | Test |
| --- | --- | --- |
| N/A | | Ningún contrato |

## Migration tests

N/A: sin datos.

## Security tests

| Boundary | Case | Test |
| --- | --- | --- |
| Dependencias | Licencia GPL añadida a propósito y retirada después | `cargo deny check` falla con `rejected` |

## Doubles and fixtures

Manifiestos y fuentes de ejemplo como cadenas dentro de `architecture.rs`.

## Acceptance

| Scenario | How a user would check it |
| --- | --- |
| El binario existe | `cargo run -p hydor-cli -- --version` escribe `hydor 0.1.0` |

## Gates

- **Each task:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings`; `cargo test --workspace --all-features`
- **Final:** las anteriores; `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS="-D warnings"`; `cargo deny check`; `check.yml` en verde
- **Omitted:** `cargo hack` y `cargo semver-checks`: no hay features opcionales ni biblioteca publicada
