# ADR-0007: Estate kit composition map and the content-hash cache gap

**Date**: 2026-12-18
**Status**: proposed
**Deciders**: wyatt (operator), policylens design session

## Context

The estate survey mapped available components. This ADR records which
estate components policylens consumes, which are near-misses, and which
gaps require new code. The estate-first rule applies: extend the
original rather than fork logic locally.

## Decision

| Concern | Consumed | Notes |
|---|---|---|
| HTTP fetch | `fetchkit` | retry + circuit breaker; public and Wayback fetches |
| HTML to readable text | extraction pattern from `mcp-fetch-kit` | nav/script stripping; shared extraction logic with the MCP server where practical |
| PDF text | `suture-driver-pdf` (lopdf) | text-layer PDFs only; no OCR (gap) |
| LLM calls | `llm-kit` | sole LLM seam; `FakeTransport` for offline tests |
| Envelope state | `clawdius-core` `datafmt` | estate.data v1 save/load |
| TTL caching | `cachekit` | fetch-level response caching only |
| Content-hash cache | **new** | keyed on document content sha256; extend `cachekit` with a hash-keyed mode rather than a new crate (estate-first near-miss rule); nearest estate precedent is `bar-store-kit` snapshot hashing |
| Report rendering | plain templates | markdown out; `ldir-md`/`docs-core` are doc-site machinery, too heavy for finding reports |
| Keys | `~/.config/opencode/keys/` | 0600 per-service files; no LLM key file exists yet, must be provisioned before first LLM pass |

## Alternatives Considered

### Implement as a crawlkit plugin
- **Pros**: crawlkit already ships a plugin SDK (3 shipped analyzers) and
  a scanner engine; fleet-wide site scanning integration comes free.
- **Cons**: crawlkit analyzers are per-page quality checks over a scan
  session; policy analysis needs a full-document pipeline with section
  trees, version history, and LLM passes, which does not fit the plugin
  shape.
- **Why not**: wrong granularity for MVP; revisit if fleet-wide policy
  scanning becomes a crawlkit product surface.

### New content-hash cache crate
- **Pros**: no changes to cachekit's API surface.
- **Cons**: estate-first rule says extend the near-miss (cachekit) so
  there is one cache implementation with many consumers.
- **Why not**: prefer extending cachekit; fall back to a local module
  only if the extension is rejected upstream.

## Consequences

### Positive
- New code is confined to domain logic: PolicyDoc schema, static
  passes, LLM prompts and grounding gate, severity ranking, reports.
- Every infrastructure concern has an estate owner and an upgrade path.

### Negative
- Upstream dependencies: the cachekit extension and llm-kit January
  milestone are external gates.

### Risks
- llm-kit single-provider posture (OpenAI dialect) couples provider
  choice; the seam makes adding a provider an llm-kit contribution, not
  a policylens fork.
