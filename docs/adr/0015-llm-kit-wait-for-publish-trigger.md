# ADR-0015: llm-kit wait-for-publish with January 15 trigger

**Date**: 2026-12-19
**Status**: accepted
**Deciders**: wyatt (operator), policylens roadmap session

## Context

llm-kit's fetch-kit streaming adapter has landed upstream
(641c001, lane A), ahead of the January README milestone — but llm-kit
remains 0.1.0-dev and unpublished to crates.io. Phase 1 wiring (grounded
LLM passes measured against the golden set) needs a dependency
decision now. Everything on the policylens side is staged: schemas,
prompts, and the eval runner are built and tested; wiring is
approximately one day either way (ADR-0010).

## Decision

Wait for llm-kit's crates.io publish as the canonical path, with a hard
trigger: **if llm-kit is not published by 2026-01-15, wire a
SHA-pinned git dependency** and proceed with Phase 1. On wiring,
policylens pins the crate version and tracks the milestone rather than
main (ADR-0010). The fork-the-seam option remains rejected.

## Alternatives Considered

### Git dependency immediately
- **Pros**: measured precision weeks early.
- **Cons**: 0.1.0-dev API churn lands as rework in policylens; git deps
  complicate cargo-vet before the crate has release history.
- **Why not**: the staged prep means the wait costs little; the trigger
  bounds the wait.

### No trigger
- **Pros**: zero maintenance.
- **Cons**: Phase 1 drifts indefinitely on an upstream milestone.
- **Why not**: the trigger date makes the dependency someone's action
  item with a deadline.

## Consequences

### Positive
- Canonical dependency posture preserved; wiring stays a day.
- The trigger converts upstream timing into a bounded, dated decision.

### Negative
- If the publish slips past the trigger, the git dep carries churn risk
  after all — recorded as the accepted cost of the backstop.

### Risks
- Nobody revisits the trigger; mitigated by recording it here and in
  the roadmap (the operator reviews this repo's ADR index).
