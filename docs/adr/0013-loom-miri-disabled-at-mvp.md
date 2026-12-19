# ADR-0013: House extras loom and miri disabled at MVP

**Date**: 2026-12-19
**Status**: accepted
**Deciders**: wyatt (operator), policylens roadmap session

## Context

The scaffolded ci.yml ships tier-a house extras `loom: true` and
`miri: true`. Both fail on this repository: rust-kit hard-fails loom
without a required `loom-args` input ("one cargo test selection per
line", rust-kit.yml:1002), which the template never passes; and the
miri job needs `cargo-miri` on nightly, which the pinned stable
`rust-toolchain.toml` does not install. Meanwhile the crate contract
makes both tools inapplicable: every crate carries `#![forbid(unsafe_code)]`
(miri's UB surface in our own code is nil), and there is no shared-state
concurrency for loom to model.

## Decision

`loom: false` and `miri: false` in ci.yml (and the forgejo mirror).
Re-enable triggers, recorded here so the change is reversible with
evidence:

1. unsafe code or shared-state concurrency lands (loom needs
   `loom-args` naming the concurrency tests at that point);
2. dependency-UB auditing becomes a wanted gate (then the miri
   toolchain install must also be fixed upstream in rust-kit, not
   parallel-installed here).

## Alternatives Considered

### Fix the inputs instead
- **Pros**: keeps the maximal tier-a posture.
- **Cons**: loom-args with no concurrency tests is a no-op gate;
  installing cargo-miri from ci.yml would add CI-only steps, violating
  the repo's non-negotiable contract (scripts are canonical); the
  toolchain install belongs to rust-kit.
- **Why not**: apply the estate fix path instead (ADR + upstream work).

### Drop the whole quality matrix to tier b
- **Pros**: skygauge posture; fewer house jobs.
- **Cons**: tier a's core gates (clippy pedantic deny family, coverage)
  are working and valuable; only the two house extras are broken.
- **Why not**: scope the change to the broken inputs.

## Consequences

### Positive
- CI is green on applicable gates; failures are meaningful again.
- The template bug (loom defaults) is now documented for the upstream
  scaffold ADR.

### Negative
- No miri coverage of third-party macros/dependencies until re-enabled.

### Risks
- Silent rot: if concurrency lands later without revisiting this ADR,
  loom stays off; mitigated by the re-enable triggers being part of the
  decision record.
