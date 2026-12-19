//! Grounded LLM passes (ADR-0004, pass family 2): exception-clause
//! classification, loophole hypotheses with counter-scenarios, and
//! cross-document contradiction detection.
//!
//! This crate holds the pass contracts: structured-output schemas and
//! the prompt texts that encode the grounding contract. All model calls
//! go through `llm-kit`, the estate's single LLM seam (ADR-0010);
//! `FakeTransport` drives offline tests when the January streaming
//! adapter lands. Every LLM finding passes the quote-or-reject gate
//! before ranking (ADR-0003) and is measured against the golden set by
//! [`policylens_core::eval_precision_at_topn`] (ADR-0010).

pub mod prompts;
pub mod schemas;

pub use prompts::{CONTRADICTION_PROMPT, EXCEPTION_PROMPT, LOOPHOLE_PROMPT};
pub use schemas::{ContradictionPair, ExceptionJudgment, PassBatch};
