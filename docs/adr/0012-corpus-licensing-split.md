# ADR-0012: Corpus licensing split: OGL in-repo, copyrighted overlay local

**Date**: 2026-12-19
**Status**: proposed
**Deciders**: wyatt (operator), policylens roadmap session

## Context

The ingested corpus is committed to the public repo. Gov.uk documents
are Open Government Licence and clean to store and quote. Copyrighted
extractions (currently the Apple privacy policy) store full verbatim
section text in a public repository. ADR-0008 already requires "extracts
and citations rather than wholesale mirrors" for scraping discipline;
the same tension applies to what the repo itself publishes. The corpus
will grow in Phase 0, so the posture must be settled while it is small.

## Decision

Corpus storage splits by license:

- `corpus/` (committed): documents under open licenses (OGL,
  public-domain, CC) with provenance in the envelope.
- `corpus-local/` (gitignored): copyrighted extractions, stored locally
  under the same estate.data envelope format; the gitignore entry and
  the ingest/analyze tooling treat the two directories as one logical
  corpus.

Findings and reports continue to quote short verbatim spans with
attribution (ADR-0003 requires exact quotes); the licensing concern is
wholesale full-text republication, not analytical quotation. The Apple
document moves to the overlay as part of Phase 0.

## Alternatives Considered

### Commit everything
- **Pros**: one directory; fixtures reproducible from any clone.
- **Cons**: the public repo becomes a growing archive of copyrighted
  policy text; posture degrades with every added document.
- **Why not**: the risk scales with the corpus, which is the growth
  direction.

### Private repo
- **Pros**: sidesteps licensing entirely.
- **Cons**: loses the estate's public visibility, CI badge posture, and
  the crate-surface conventions the repo was scaffolded for.
- **Why not**: the split keeps the repo public at trivial cost.

## Consequences

### Positive
- Licensing posture is clean and scales with corpus growth.
- The public repo keeps only reproducible, openly licensed fixtures.

### Negative
- Clones without the local overlay see a partial corpus; analysis
  totals differ per environment. Mitigated by the envelope provenance
  (`origin_url` re-fetch is always possible) and by a corpus manifest
  that lists expected documents per directory.

### Risks
- Accidental commit of overlay files; mitigated by the gitignore entry
  landing in the same commit as the split.
