# ADR-0009: Repo shape, naming, tier, and docs convention

**Date**: 2026-12-18
**Status**: proposed
**Deciders**: wyatt (operator), policylens design session

## Context

The estate distinguishes application repos (bare nouns: `dissect`,
`argus`, `auditlog`, `contact-miner`) from reusable crates
(`*-kit`/`*-core`). Docs conventions observed in comparable repos:
crawlkit uses `docs/ADR-NNN-*.md` plus capability and traceability
matrices; skygauge uses `PLAN.md` plus `docs/`. Estate spec-standards
assign tiers: s (spec + oracle), k (library kit), a (application with
normative business rules), d (doc pipeline). The defect taxonomy is a
normative business rule set.

## Decision

- **Name**: `policylens` (application convention, bare noun compound).
- **Shape**: application repo; workspace crate `policylens-core` holds
  the PolicyDoc schema, static passes, and grounding gate as pure
  logic; it is promotable to a `*-kit` crate if a second consumer
  appears (estate extraction heuristic: 3 or more consumers make a
  crate).
- **Tier**: `a` (application with normative business rules; the defect
  taxonomy is the normative core and needs status stamps and traceable
  findings).
- **Docs**: `docs/adr/` (this index) plus `ARCHITECTURE.md` for the
  pipeline map; capability/traceability matrices deferred until
  findings exist to trace.
- **CI**: estate rust-kit workflow (tier-appropriate gates: fmt, lint,
  test, audit) per engineering-standards; docs gate at tier a per
  spec-standards adoption order.

## Alternatives Considered

### Ship as a kit from day one
- **Pros**: matches the estate composition pattern from the start.
- **Cons**: the extraction heuristic needs consumers; a kit with one
  consumer is premature abstraction.
- **Why not**: promote `policylens-core` when evidence exists.

### Naming as a kit (`policy-lens-kit`)
- **Pros**: signals composability.
- **Cons**: misleads: the deliverable is reports for an operator, not a
  library surface.
- **Why not**: name follows shape; revisit at promotion.

## Consequences

### Positive
- Naming, tier, and docs match observed estate conventions, so audits
  and the docs gate apply without exceptions.

### Negative
- Tier a docs obligations (status stamps on normative docs, adoption
  order) apply before merge.

### Risks
- The taxonomy lives in code and docs in two places; mitigated by the
  spec-standards rule that the docs copy is canonical and code cites
  it.
