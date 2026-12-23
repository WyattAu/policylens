# ADR-0019: Measured doc-type priors, demote-only with a Low floor

**Date**: 2026-12-23
**Status**: accepted
**Deciders**: wyatt (operator), policylens calibration session

## Context

The priors guardrail (ADR-0011: genre-spread labels before tuning) is
crossed: 357 golden verdicts across 27 documents and three populations
(18 reference, 6 foundation CoCs, 3 corporate). The measured per-class
rates identified two genre-broken classes: missing_quadruple 1/17 on
CoCs (consequences live in enforcement sections, not per obligation)
and threshold_gaming 0/3 on governance charters (committee minimums are
precision). Discretionary_obligation measured 0/6 on the CoC genre.

## Decision

Priors are a measured, demote-only severity-modifier table applied
after the static passes (`apply_priors`), with these properties:

1. **Demote-only**: severity steps down, never up; the floor is
   [`Severity::Low`].
2. **Low floor protects the golden set**: every confirmed finding in
   the golden set is Low, so no prior can sink a confirmed finding out
   of existence or out of its measurement window by severity.
3. **Table-driven and traceable**: each `(DocType, Class, steps)` entry
   cites its measured basis in the comment.
4. **Pipeline entry**: `run_analysis(doc)` = static passes + priors;
   every consumer (eval, label, report, analyze) calls it, so priors
   are applied uniformly.

Current table: CoC missing_quadruple and discretionary_obligation
demoted; governance threshold_gaming demoted; privacy-notice
threshold_gaming demoted; reference material demotes everything
(ADR-0016 informational mode).

## Alternatives Considered

### Suppression (drop findings in demoted cells)
- **Pros**: bigger precision denominator improvement.
- **Cons**: suppresses true positives irrecoverably; the confirmed
  python.org finding (Low) would have been lost under suppression.
- **Why not**: demotion preserves recall while sinking noise; revisit
  suppression only with holdout evidence.

### Promote side of priors
- **Pros**: vague_trigger on duties could rank up systematically.
- **Cons**: promotion landed already as the ranking calibration
  (duty-adjacent boost, golden-validated); a table entry would
  duplicate it.
- **Why not**: keep one mechanism per effect.

## Consequences

### Positive
- The priors mechanism is data-driven, tested (8 tests), and wired
  uniformly; the table grows with the eval history.
- Confirmed findings are structurally protected (Low floor).

### Negative
- Near-term corpus effect is minimal: current findings are mostly Low
  already, so demotion changes little until corporate Medium/High
  findings accumulate.

### Risks
- Stale priors: the table must be revisited as the overlay label base
  grows; the eval history (ADR-0018) is the revisit trigger.
- The tune/holdout discipline: the current table derives from ALL
  verdicts; when labels pass ~500, split holdout docs and re-derive
  the table from the tune set only.
