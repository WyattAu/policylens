# ARCHITECTURE.md: policylens

**Status**: build-order step 1 complete (`policylens-core`: schema,
static passes, grounding gate, fixtures); steps 2 to 4 pending.
**Decisions**: see [docs/adr/README.md](docs/adr/README.md)

## What this is

A policy-document analyzer: ingests company policies (public scrape,
internal export), detects textual defects that weaken enforcement or
open loopholes, and emits ranked redline reports in which every finding
is verifiable against quoted source text in seconds.

## Pipeline

```
  public seed list ─┐
                    ├─> ingest ─> PolicyDoc (canonical JSON) ─> static passes
  internal export ──┘                                                │
                                                                     v
                                              LLM passes (llm-kit, grounded)
                                                                     │
                                                                     v
                                          quote gate (exact-match) ─> rank ─> report
```

| Stage | Role | Estate pieces |
|---|---|---|
| ingest | fetch, extract text, version history, doc-type classification (stage 0) | `fetchkit`, `suture-driver-pdf`, Wayback CDX, `mcp-fetch-kit` extraction pattern |
| normalize | PolicyDoc assembly, modality tagging, defined-term index, content-hash cache | `clawdius-core` `datafmt` (estate.data v1), cachekit extension |
| static passes | vague-term lexicon, thresholds, quadruple completeness, quote verification | policylens-core (pure logic) |
| LLM passes | exception classification, loophole hypotheses + counter-scenarios, contradictions, severity + redlines | `llm-kit`, `FakeTransport` offline |
| gate + rank | exact-quote rejection, dedupe, severity ordering | policylens-core |
| report | per-policy scorecard, cross-corpus summary, version diffs | markdown templates |

## Module map

| Crate | io-lanes lane | Contents |
|---|---|---|
| `policylens-core` | 4 (pure logic; wasm-capable) | PolicyDoc schema, static passes, grounding gate, severity ranking |
| `policylens-ingest` | 3 (IO behind fetch traits) | public + internal adapters, doc-type classifier |
| `policylens-llm` | 4 (LLM IO via llm-kit seam) | prompts, structured-output schemas, eval harness |
| `policylens-report` | 4 | finding reports, cross-corpus summary |

## The nine defect classes (normative taxonomy, tier a)

1. discretionary obligations (duty phrased as option)
2. vague triggers on enforcement conditions
3. missing enforcement quadruple (owner, SLA, audit, consequence)
4. exceptions without criteria
5. threshold gaming (boundary conditions, undefined calendars)
6. scope carve-outs (population evaporation)
7. circular enforcement (interested party holds waiver power)
8. cross-document conflicts (lenient option selection)
9. undefined load-bearing terms

The docs copy of this taxonomy is canonical; code cites it.

## Estate composition

Fetch `fetchkit`; PDF `suture-driver-pdf`; HTML-to-text `mcp-fetch-kit`
pattern; LLM `llm-kit` (only seam); state `clawdius-core` `datafmt`
(estate.data v1 envelope); TTL cache `cachekit`; content-hash cache:
extend `cachekit` (ADR-0007). Keys: `~/.config/opencode/keys/` 0600
files, read at spawn, never in repo or state.

## Known gaps (loud)

- No OCR anywhere in the estate: scanned PDFs are flagged
  `unanalyzable`, never silently skipped.
- llm-kit is 0.1.0-dev; streaming adapter lands with the January MVP;
  policylens pins a version and tracks that milestone.
- No LLM key file provisioned yet.
- No content-hash cache exists; extension of cachekit is planned
  upstream (ADR-0007).

## Build order

1. `policylens-core`: PolicyDoc schema + static passes, fixture-driven
   tests on 10 hand-fetched public policies.
2. `policylens-llm`: grounded LLM passes against `FakeTransport`, then
   golden-set evaluation (precision@topN per class).
3. `policylens-ingest`: public path (fetchkit + suture-driver-pdf +
   Wayback), then internal export adapters.
4. `policylens-report`: scorecards and diffs.

Phase gates live in ADRs 0004 (hybrid split), 0003 (grounding), and
0010 (eval harness). Implementation starts only after these ADRs are
reviewed and moved to accepted.
