# ADR-0016: Reference-material routing at stage 0

**Date**: 2026-12-19
**Status**: accepted
**Deciders**: wyatt (operator), policylens roadmap session

## Context

The first measured precision baseline (4/70 = 0.06) decomposed cleanly:
every false positive sat on documents that are *reference material about*
rules (gov.uk statutory pages) rather than documents that *bind* a party
(codes of conduct, privacy notices, charters). The detector flagged real
textual patterns; the corpus population was wrong. Stage-0
classification (ADR-0008) therefore gains a purpose beyond priors:
routing documents that only describe rules into an informational mode.

## Decision

1. `DocType::ReferenceMaterial` joins the taxonomy. Classification
   checks reference signals first — known reference-portal domains
   (gov.uk, acas.org.uk, hse.gov.uk, legislation.gov.uk) and the OGL
   publication marker — so a gov.uk page mentioning "code of conduct"
   classifies as reference, never as a conduct code.
2. Reports for reference documents are marked `reference (informational
   only; findings are not enforcement defects)`.
3. The eval runner excludes reference documents from the precision
   denominator and prints them separately. Their golden verdicts remain
   recorded: they caught the 0.06 and calibrate future genre detectors.
4. Binding-instrument analysis is unchanged.

## Alternatives Considered

### Exclude reference pages from the corpus
- **Pros**: precision measures only binding instruments.
- **Cons**: loses the calibration corpus that caught the baseline; the
  genre detector needs reference examples to keep recognizing them.
- **Why not**: route and mark keeps the corpus and the honesty.

### Analyze everything identically
- **Pros**: no code.
- **Cons**: the 0.06 noise persists in every report; precision stays
  meaningless.
- **Why not**: the measurement exists precisely to drive this split.

## Consequences

### Positive
- Precision measures the target population (binding instruments).
- The corporate corpus push (ADR-0011 movement 2) feeds an unpolluted
  denominator.

### Negative
- Doc-type misclassification now changes measurement semantics; a
  corporate page wrongly classified as reference would silently exit
  the denominator. Mitigated by the domain+marker signals being
  conservative (known portals only) and by the reference count being
  printed in every eval run.

### Risks
- Genre drift (new reference portals); the markers list is
  extensible and the eval prints the reference share.
