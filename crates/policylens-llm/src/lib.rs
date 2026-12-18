//! Grounded LLM passes (ADR-0004, pass family 2): exception-clause
//! classification, loophole hypotheses with counter-scenarios,
//! cross-document contradiction detection, and severity ranking.
//!
//! All model calls go through `llm-kit`, the estate's single LLM seam
//! (ADR-0010); `FakeTransport` drives offline tests. Every LLM finding
//! passes the quote-or-reject gate before ranking (ADR-0003).
//!
//! Build order step 2 per ARCHITECTURE.md. `llm-kit` is 0.1.0-dev with
//! its streaming adapter landing in the January MVP; this crate holds
//! schemas only until that lands. Not implemented yet.

// No public items yet: the crate exists to hold the module map in place
// (ADR-0009) and to keep CI green from scaffold day one.
