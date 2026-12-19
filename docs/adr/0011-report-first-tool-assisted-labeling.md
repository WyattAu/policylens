# ADR-0011: Phase 0 sequencing: report-first with tool-assisted labeling

**Date**: 2026-12-19
**Status**: accepted
**Deciders**: wyatt (operator), policylens roadmap session

## Context

The tool is functional but not yet trustworthy: findings exist, but the
eval harness that would measure them (ADR-0010's golden set) does not,
and no human-readable report renders. The LLM passes (build-order step
2) stay gated on llm-kit's January streaming adapter, so all interim
work must be llm-kit-independent. Three Phase 0 lanes compete: report
rendering, corpus growth, and golden-set labeling. Labeling 20 policies
by hand is the most expensive lane; corpus growth before labeling would
force relabeling when documents change.

## Decision

Phase 0 executes in this order:

1. **Report rendering** (build-order step 4): markdown redline report
   per document (scorecard, ranked findings with quote, anchor,
   counter-scenario, redline) plus a cross-corpus summary.
2. **Tool-assisted golden-set labeling**: run `analyze`, review the
   generated findings, correct them, and store corrections as
   `policylens.golden` envelopes. Reviewing generated findings and
   correcting them is substantially faster than reading raw policies
   cold, and every correction doubles as a precision measurement.
3. **Corpus growth** to about 25 documents with doc-type and source
   diversity (including at least one real PDF policy) plus an
   extraction-quality signal.
4. **Defined-term extractor**: populate `defined_terms` from glossary
   patterns ("X means..."), before labeling, since it changes findings.

Default-branch CI triage is item 0 and orthogonal: nothing builds on
red.

## Alternatives Considered

### Corpus growth first
- **Pros**: label once against the final corpus.
- **Cons**: delays all visible value; labeling cost is the same per doc
  either way and corrections transfer when docs are appended.
- **Why not**: report-first unlocks the labeling workflow; growth slots
  behind it.

### CI triage first as a lane
- **Pros**: green default branch is a hygiene gate.
- **Cons**: it is a bounded fix (Makefile vet flag plus two diagnosed
  failures), not a lane.
- **Why not**: kept as item 0; the Phase 0 lane order above is
  unaffected.

## Consequences

### Positive
- The ADR-0001 deliverable (human-readable redline report) exists
  before any LLM work, making the tool demonstrable and reviewable.
- The golden set is built at minimal cost and measures precision from
  day one.
- Defined-term extraction lands before labeling, so labels reflect
  final pass behavior for class 9.

### Negative
- Reports may change finding formats after labeling begins; the golden
  envelope stores class + quote + anchor, which survive formatting
  changes (ADR-0003 anchors are stable).

### Risks
- Label drift if the taxonomy changes mid-labeling; mitigated by
  ADR-0009's rule that the ARCHITECTURE.md taxonomy copy is canonical
  and changes require an ADR.
