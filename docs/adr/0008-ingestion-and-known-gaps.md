# ADR-0008: Ingestion architecture and known gaps (OCR, version history)

**Date**: 2026-12-18
**Status**: accepted
**Deciders**: wyatt (operator), policylens design session

## Context

ADR-0001 fixed dual-corpus scope; ADR-0002 fixed the PolicyDoc seam;
ADR-0006 fixed the Rust stack. This ADR decides how each ingestion path
works and records the gaps the estate survey found.

## Decision

**Public path**: sitemap-discovered crawl of policy/legal/governance
sections via `fetchkit`; HTML rendered to readable text; PDFs extracted
via `suture-driver-pdf`; historical versions retrieved from the Wayback
CDX API to build `version_history` and enable quiet-weakening diffs.
Ingestion is resumable and rate-limited; robots.txt is honored; stored
artifacts keep extracts and citations rather than wholesale mirrors.

**Internal path**: authorized exports (Confluence/SharePoint document
dumps) dropped into an inbox directory; adapters normalize them to
PolicyDoc. Owner/approval/review-cycle metadata is parsed where present.

**Doc-type classification** runs as stage 0 on every PolicyDoc:
privacy-notice, code-of-conduct, governance-charter, AUP, HR policy;
defect priors are per-type.

**Known gaps, loud not silent**:
- No OCR in the estate or this project: scanned PDFs are detected
  (empty text layer) and reported as `unanalyzable`, never skipped
  silently.
- No content-hash cache exists in the estate: ADR-0007 records the
  extend-cachekit plan.
- LLM key provisioning: `~/.config/opencode/keys/` has no LLM key file
  yet.

## Alternatives Considered

### Wayback versioning optional / later
- **Pros**: simpler first cut.
- **Cons**: version diffing (did the retaliation clause weaken?) is a
  headline finding class and needs history that cannot be rebuilt
  later from live pages alone.
- **Why not**: history is gathered at ingest time or not at all.

### Full crawlkit-style site spidering
- **Pros**: discovers policies without curated sitemaps.
- **Cons**: crawlkit is the estate's scanner for that job; policy
  discovery is a seed-list problem at MVP scale (10 policies).
- **Why not**: seed lists first; spidering defers to crawlkit
  integration if needed.

## Consequences

### Positive
- Both paths emit identical PolicyDocs; analysis stays corpus-agnostic.
- Unanalyzable inputs are surfaced, so corpus coverage is measurable.

### Negative
- Wayback retrieval adds an external dependency and rate limits.

### Risks
- Policy pages buried behind PDF viewers or JS-rendered platforms
  yield empty extractions; mitigated by the loud-unanalyzable rule and
  per-domain extraction fixtures in the golden set.
