# ADR-0001: Dual-corpus scope with redline-report output

**Date**: 2026-12-18
**Status**: accepted
**Deciders**: wyatt (operator), policylens design session

## Context

The project analyzes company policy documents for textual defects that
weaken enforcement or open loopholes. Two ingestion surfaces are
possible: publicly published policies (company websites, governance
pages, university policy libraries) and internal policy sets (owned by
the operator or a client). The output audience also had three candidate
shapes: fix-oriented redline reports, cross-corpus research statistics,
and reader-defense summaries.

## Decision

The corpus scope is **both**: a public scraper path and an internal
authorized-export path, feeding one analysis core. The primary output is
**fix-oriented redline reports**: ranked findings per policy, each with
quoted evidence, severity, a concrete counter-scenario, and a suggested
redline, plus a cross-corpus summary of which defect classes dominate.

## Alternatives Considered

### Public corpus only
- **Pros**: no access questions; scraper is the only ingestion work.
- **Cons**: loses internal metadata (owner, approval date, review
  cycle) that mechanically sharpens the missing-quadruple check.
- **Why not**: the internal path is cheap once the analysis core is
  corpus-agnostic, and its metadata materially improves analysis.

### Internal corpus only
- **Pros**: no scraping infrastructure at all.
- **Cons**: no cross-corpus baselines; analysis improvements cannot be
  validated against a broad, always-available corpus.
- **Why not**: public policies are the zero-auth validation corpus for
  analyzer development.

### Reader-defense output
- **Pros**: end-user product shape; summarizes enforceable vs
  discretionary content for an individual.
- **Cons**: different report structure, different evaluation bar.
- **Why not**: fix-oriented output serves governance and consulting use;
  reader defense can layer on later from the same findings.

## Consequences

### Positive
- Ingestion adapters become throwaway; the canonical schema is the
  durable asset (see ADR-0002).
- Internal metadata turns "looks like no owner" into a mechanical check
  (obligation without an owner and without an owner in metadata).
- Doc-type classification becomes a required stage 0, since defect
  priors differ across privacy notices, codes of conduct, and charters.

### Negative
- Two ingestion paths must be built and maintained.
- Scraping public pages carries rate-limit, robots.txt, and
  republishing discipline obligations.

### Risks
- Scope creep into two products; mitigated by the single analysis core
  rule: neither ingestion path may implement analysis logic.
