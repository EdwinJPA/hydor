# Tasks

## 1. Fix

- [ ] 1.1 Write a regression test that reproduces the bug; verify it fails for the diagnosed cause
- [ ] 1.2 Fix the root cause; verify the test passes and fails again without the fix
- [ ] 1.3 <!-- Mismo patrón en otro sitio, si se decidió corregir -->

## 2. Validation

- [ ] 2.1 Verify the original symptom no longer happens
- [ ] 2.2 Run every gate; verify all pass
- [ ] 2.3 Review the full diff, with another agent if the user approved it, and fix serious findings
- [ ] 2.4 Remove instrumentation, write verification.md with the evidence, then mark every task as done, this one included

## Closing

- Run `openspec validate <change> --strict` and archive the change.
