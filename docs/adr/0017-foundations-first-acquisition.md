# ADR-0017: Foundations-first corporate corpus acquisition

**Date**: 2026-12-19
**Status**: accepted
**Deciders**: wyatt (operator), policylens roadmap session

## Context

The corporate corpus push needs a target population of binding
instruments. The licensing posture (ADR-0012: OGL/open in the public
repo, copyrighted material in the gitignored corpus-local overlay)
constrains what can be committed. Open-source foundation governance
documents (codes of conduct, participation guidelines, governance
charters) are binding instruments for real communities, published under
open licenses, at stable URLs, in clean static HTML — and two are
already ingested (python.org, rust-lang.org).

## Decision

Acquisition order for the corpus push:

1. **Open-source foundations first** (public repo, open licenses):
   PSF and Rust (done), then Contributor Covenant, Apache Software
   Foundation, Django, Mozilla participation guidelines, and similar
   stable static sources.
2. **Corporate policies second** (corpus-local overlay): corporate
   codes of conduct, privacy policies, and security policies — the
   actual target population for redline reports — ingested via the
   chromium leg with licensing split applied.
3. PDFs enter as sources are found (the PDF leg is built; corporate
   handbooks are the expected PDF population).

## Alternatives Considered

### Corporate direct
- **Pros**: the target population immediately.
- **Cons**: every document lands in the gitignored overlay; the public
  corpus stalls; no open-licensed calibration material.
- **Why not**: foundations grow both labels and the public corpus
  while corporate captures accumulate locally.

### Parallel 50/50
- **Pros**: fastest label growth.
- **Cons**: most bookkeeping; the overlay fills before the analysis
  quality justifies it.
- **Why not**: sequence by license friction, not by volume.

## Consequences

### Positive
- The public corpus grows with clean-licensed binding instruments.
- Foundation CoCs are real, enforced policies with real-world
  enforcement history — genuine calibration material for the priors.
- The corporate overlay starts populated the moment captures begin.

### Negative
- Genre concentration in the public corpus (foundation CoCs share
  structure); mitigated by corporate overlay diversity feeding the
  same analyzer.

### Risks
- Foundation CoCs are short and well-drafted → few findings → thin
  labels per doc; mitigated by volume (each doc adds some) and by the
  corporate overlay carrying the hard cases.
