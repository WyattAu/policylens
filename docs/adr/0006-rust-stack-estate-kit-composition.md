# ADR-0006: Rust-first stack composing estate kits; no Python analysis layer

**Date**: 2026-12-18
**Status**: accepted
**Deciders**: wyatt (operator), policylens design session

## Context

Early design discussion proposed a Python NLP stack (pymupdf, trafilatura,
structured LLM output) for prototyping speed. The estate survey reversed
that assumption: the estate has no first-party Python analysis tooling,
but it does have every piece this project needs as Rust crates: `llm-kit`
(typed provider seam, OpenAI-compatible transport over `fetch-kit`),
`suture-driver-pdf` (per-page PDF text extraction via lopdf),
`mcp-fetch-kit` (HTML-to-readable-text), `fetchkit` (resilient HTTP with
retry and circuit breaker), and `clawdius-core` `datafmt` (estate.data
envelope persistence). A Python layer would fork the estate's single LLM
seam, its persistence standard, and its caching surface.

## Decision

The implementation is Rust. Ingestion composes estate crates (`fetchkit`,
`suture-driver-pdf`, HTML-to-text from the `mcp-fetch-kit` extraction
pattern); analysis is a pure-logic crate (io-lanes lane 4: no kernel IO,
wasm-capable by construction); LLM passes go through `llm-kit` only;
state uses `clawdius-core` `datafmt`.

## Alternatives Considered

### Python NLP prototype stack
- **Pros**: fastest NLP iteration; pymupdf and trafilatura are mature;
  structured-output libraries are ergonomic.
- **Cons**: orphans the estate's LLM seam (llm-kit is the one surface;
  keys, budgets, and usage ledging flow through it); forks persistence
  (datafmt is the estate standard, with a Python helper that exists for
  standards scripting, not for application state); no estate precedent
  for Python applications.
- **Why not**: dogfood contract outweighs prototyping ergonomics; the
  deterministic passes are plain regex and lexicon work, which Rust
  handles without NLP libraries.

### Hybrid: Rust pipeline plus Python analysis workers
- **Pros**: keeps the Python NLP library option open.
- **Cons**: two runtimes, two key surfaces, IPC boundary across the
  seam; the LLM half already lives in llm-kit, so the Python layer
  would only host regex.
- **Why not**: complexity with no capability that llm-kit does not
  already provide.

## Consequences

### Positive
- One runtime, one key surface (`~/.config/opencode/keys/`), one state
  standard, one LLM seam; every estate CI and audit gate applies
  unmodified.
- The analysis core is pure logic and testable offline via llm-kit's
  `FakeTransport` contract.

### Negative
- No pymupdf-grade PDF parsing: `suture-driver-pdf` covers text-layer
  PDFs; scanned PDFs need OCR, which the estate lacks entirely
  (recorded as a known gap in ADR-0008).

### Risks
- llm-kit is 0.1.0-dev with the fetch-kit streaming adapter landing in
  the January MVP; policylens LLM passes must track that milestone or
  gate on a local adapter until it lands.
