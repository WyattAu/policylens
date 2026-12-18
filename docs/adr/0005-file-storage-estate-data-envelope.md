# ADR-0005: File storage with estate.data v1 envelope, no database

**Date**: 2026-12-18
**Status**: proposed
**Deciders**: wyatt (operator), policylens design session

## Context

The project persists runtime state: ingested PolicyDocs, analysis
results, finding reports, and caches keyed by document content hash.
The estate data standard (estate.data v1) mandates that every JSON file
written as durable runtime state use the envelope format with `fmt`,
`ver`, `kind`, `updated_at`, and `data`, with atomic writes and
deterministic serialization. Databases were considered for the corpus.

## Decision

All persisted state is files on disk, each JSON artifact wrapped in the
estate.data v1 envelope with a namespaced `kind`
(`policylens.<purpose>`) and a `ver` that bumps on breaking payload
changes. Writes are atomic (tmp plus rename). Loaders reject unknown
kinds and newer versions, and start empty loudly on corrupt files. No
database in the MVP.

## Alternatives Considered

### SQLite corpus
- **Pros**: queryable; contradiction-detection joins get easier at
  scale.
- **Cons**: schema churn is expensive exactly when the PolicyDoc schema
  is still moving; adds an operational surface before value exists.
- **Why not**: premature; revisit at cross-corpus scale (ADR-0002
  names the trigger).

### Postgres
- **Pros**: real corpus service shape; multi-consumer ready.
- **Cons**: full ops burden for a single-operator analysis tool.
- **Why not**: no consumer needs it; the estate standard for persisted
  state is the envelope, not a service.

## Consequences

### Positive
- Corpus and findings are git-diffable and reviewable.
- Zero infrastructure; backup is the filesystem.
- Envelope compliance keeps the artifacts loadable by estate tooling
  (kind-validated, version-checked).

### Negative
- Cross-corpus queries become scripted scans rather than SQL.

### Risks
- Unbounded file sprawl as the corpus grows; mitigated by the
  content-hash cache making re-analysis of unchanged documents free,
  and by the SQLite revisit trigger recorded above.
