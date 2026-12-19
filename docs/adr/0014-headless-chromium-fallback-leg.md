# ADR-0014: JS-rendered pages via headless chromium fallback leg

**Date**: 2026-12-19
**Status**: accepted
**Deciders**: wyatt (operator), policylens roadmap session

## Context

Two seed pages (python.org PSF, rust-lang.org) fail ingestion loudly as
`unanalyzable`: they are JS-rendered and serve almost no content to a
plain HTTP fetch. The corporate corpus push (ADR-0011 Phase 0, now the
dominant data workstream) requires these pages — most corporate policy
portals are JS-heavy. Three approaches existed: a browser-assisted
manual inbox loop, an automated headless fetch leg inside ingest, and a
static-only corpus (which forfeits most corporate pages).

## Decision

Ingest gains an automated headless-browser fallback leg: when the HTML
fetch extracts below the 200-char floor (REQ-D-004), ingest invokes a
headless chromium (`--headless --dump-dom`, 20 s timeout) and
re-extracts; only if that also lands below the floor does the document
surface as `unanalyzable`. The chromium binary is an environment
dependency (probed via `POLICYLENS_CHROMIUM` then common names and the
playwright cache), like OCR: loud failure when absent, never a silent
skip. No new Rust crate dependency — the browser is a subprocess, so
the supply-chain surface is unchanged.

robots.txt is still honored for the plain fetch that precedes the
fallback; the render leg re-fetches the same URL the robots check
already cleared.

## Alternatives Considered

### Browser-assisted manual inbox loop
- **Pros**: zero new infra; works today.
- **Cons**: every JS page needs a manual capture step; does not scale
  to the corporate corpus push, which was the deciding workstream.
- **Why not**: the operator chose the automated leg for scale.

### chromiumoxide / headless crate dependency
- **Pros**: programmatic control (network idle waits, screenshots).
- **Cons**: new crate + its chromium management in the supply chain for
  a capability `--dump-dom` already provides.
- **Why not**: subprocess keeps the dependency surface unchanged;
  revisit only if dump-dom proves insufficient.

### Static-only corpus
- **Pros**: simplest.
- **Cons**: forfeits the target corpus.
- **Why not**: contradicts the corpus-push decision.

## Consequences

### Positive
- JS-rendered corporate policies become ingestible; the loud
  unanalyzable gate remains the backstop when chromium is absent.
- The supply chain is unchanged (no new crates).

### Negative
- An environment dependency: runners without chromium lose the JS leg
  (loudly). CI runs without chromium → JS-path tests must be
  fixture-based, not live.
- Render output is DOM, not original HTML: link capture and extraction
  see post-JS structure (acceptable; that is the point).

### Risks
- chromium version drift changes rendered DOM; mitigated by the floor
  gate and the extraction-quality signal.
- Headless hangs; mitigated by the timeout and the loud-skip rule.
