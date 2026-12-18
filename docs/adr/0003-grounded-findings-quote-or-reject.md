# ADR-0003: Findings are grounded: quote-or-reject invariant

**Date**: 2026-12-18
**Status**: accepted
**Deciders**: wyatt (operator), policylens design session

## Context

The defect-analysis layer uses LLM passes for semantic judgments
(exception classification, loophole hypotheses, contradiction
detection). LLMs will invent plausible-sounding flaws that the source
text does not support. An ungrounded finding is worse than no finding:
it destroys the report's credibility, and the tool's value proposition
is that a human can verify every claim in seconds.

## Decision

Every finding MUST carry a verbatim quote of the source text it
accuses, plus the section anchor it came from. Findings without a
resolvable quote and anchor are rejected mechanically before ranking.
This invariant applies to deterministic and LLM findings alike.

The finding shape is fixed:

```
Finding {
  class: one of the 9 defect classes
  quote: verbatim source text
  anchor: PolicyDoc section reference
  severity: exploitability x damage-if-exploited
  counter_scenario: concrete description of how the clause is gamed
  redline_suggestion: proposed replacement text
}
```

## Alternatives Considered

### LLM findings identified by paragraph number only
- **Pros**: no extraction of verbatim text required.
- **Cons**: unverifiable against source; paragraph numbers shift on
  every policy revision.
- **Why not**: verification cost must be seconds, not minutes.

### Confidence scores without mandatory quotes
- **Pros**: preserves low-confidence signals.
- **Cons**: a confidence score is not evidence; operators will skip
  low-confidence findings entirely, so they add noise without value.
- **Why not**: the tool competes on trust, not recall.

## Consequences

### Positive
- Hallucinated loopholes are structurally impossible to ship.
- Human review queue cost drops: each finding is falsifiable in
  seconds.
- Findings survive policy revision analysis because quotes can be
  re-anchored by text match.

### Negative
- Recall loss: paraphrase-level flaws that never state themselves in
  quotable text will be missed.

### Risks
- The LLM quotes text that almost matches the source; mitigated by
  mechanical exact-match verification against the PolicyDoc, with
  fuzzy-match failures rejected, not auto-corrected.
