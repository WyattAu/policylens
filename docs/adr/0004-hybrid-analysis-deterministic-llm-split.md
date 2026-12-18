# ADR-0004: Hybrid analysis: deterministic passes plus grounded LLM passes

**Date**: 2026-12-18
**Status**: accepted
**Deciders**: wyatt (operator), policylens design session

## Context

The nine defect classes split by detectability. Deontic modality
(must/should/may), vague-term lexicons, defined-term indexing,
threshold extraction, and quadruple completeness are mechanically
checkable and cheap. Exception-clause classification, loophole
hypotheses with counter-scenarios, and cross-document contradiction
detection require semantic judgment. Doing everything in the LLM wastes
money on what regex solves and makes results irreproducible; doing
everything with rules misses the semantic half.

## Decision

Analysis runs as two pass families over PolicyDoc, matching the
regex-vs-LLM structured-text doctrine:

1. **Deterministic passes** (always run, no model): modality tagging,
   vague-term lexicon hits, defined-term resolution, threshold
   extraction, quadruple completeness per obligation, exact-match
   verification of quotes (ADR-0003 gate).
2. **LLM passes** (structured output, grounded): exception-clause
   classification, loophole hypotheses with counter-scenarios,
   contradiction detection across topic-clustered document pairs,
   severity and redline suggestions.

LLM passes consume deterministic pass output as input context; they do
not re-derive what pass family 1 already measured.

## Alternatives Considered

### Single LLM pass over raw policy text
- **Pros**: simplest pipeline; one prompt.
- **Cons**: expensive per document, irreproducible, ungrounded by
  construction, and cannot mechanically verify its own quotes.
- **Why not**: violates ADR-0003 and the cost model (re-analysis on
  every corpus run).

### Pure rule engine
- **Pros**: fully reproducible and free.
- **Cons**: loophole detection is semantic; rules alone produce lexicon
  noise (hundreds of "vague term" hits) without judgments.
- **Why not**: precision over recall is the product requirement.

## Consequences

### Positive
- Cost: only the semantic half of analysis incurs model spend.
- Reproducibility: deterministic findings are stable across runs;
  LLM findings are the only variance and are grounded.
- Evaluation: each pass family is tested against a labeled golden set
  independently.

### Negative
- Pipeline complexity: pass ordering and the topic-clustering step for
  contradiction detection must be built and maintained.

### Risks
- Deterministic lexicons degrade on non-English or unusually drafted
  policies; mitigated by emitting lexicon hits as low-severity signals
  for LLM confirmation rather than as standalone findings.
