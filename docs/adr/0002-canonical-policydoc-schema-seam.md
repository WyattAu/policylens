# ADR-0002: Canonical PolicyDoc schema as the single seam

**Date**: 2026-12-18
**Status**: accepted
**Deciders**: wyatt (operator), policylens design session

## Context

Two ingestion paths (public scrape, internal export) must feed one
analysis core. Without a fixed intermediate representation, every
downstream stage would need per-source branches, and cross-corpus
contradiction detection becomes impossible because documents from
different sources are structurally incomparable.

## Decision

All ingestion adapters emit one canonical `PolicyDoc` shape, and every
downstream stage consumes only that shape:

```
PolicyDoc {
  source: public | internal
  doc_type: privacy-notice | code-of-conduct | governance-charter | ...
  version_history: [ {retrieved_at, content_hash, origin_url} ]
  sections: [ {id, heading, text,
               normative_sentences: [ {text, modality} ] } ]
  defined_terms: { term -> section anchor }
  cross_refs: [ resolved section anchors ]
  metadata: { owner?, approved_at?, review_cycle? }   // internal only
}
```

## Alternatives Considered

### Per-source formats with analysis-time conversion
- **Pros**: each ingestion path stays simple.
- **Cons**: analysis logic forks per source; findings are not
  comparable across the corpus; contradiction detection needs a
  unifier anyway.
- **Why not**: the unifier is the hard part; better to make it the
  seam.

### Relational rows (documents/sections/sentences tables)
- **Pros**: queryable corpus; joins come free.
- **Cons**: operational burden before any analysis exists; schema
  churn is expensive in a database and cheap in files (see ADR-0005).
- **Why not**: premature persistence layer; file-backed state with the
  estate.data envelope covers MVP scale.

## Consequences

### Positive
- The schema is versioned and validated once; both ingestion paths are
  thin and replaceable.
- Content-hash version history is first-class, enabling quiet-weakening
  diffs between policy revisions.
- Analysis stages become independently testable against fixture
  PolicyDocs.

### Negative
- Early schema churn: every analysis discovery may demand a schema
  field; mitigated by treating the schema as the only versioned
  contract (bump on breaking change).

### Risks
- Adapters quietly leaking source-specific quirks into analysis;
  mitigated by the rule from ADR-0001 that adapters implement no
  analysis logic.
