#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]
//! Pure-logic core for `policylens` (io-lanes lane 4: no kernel IO,
//! wasm-capable by construction).
//!
//! Contents:
//!
//! - [`policydoc`]: the canonical `PolicyDoc` schema, the single seam
//!   of the pipeline (ADR-0002)
//! - [`taxonomy`]: the nine defect classes; the ARCHITECTURE.md copy is
//!   canonical (ADR-0009)
//! - [`finding`]: findings and the quote-or-reject grounding gate
//!   (ADR-0003)
//! - [`passes`]: deterministic static defect passes (ADR-0004, family 1)
//!
//! Requirement tags live in REQUIREMENTS.md at the repo root; doc
//! comments on implementing items carry the `REQ-D-*` tags.

extern crate alloc;

pub mod eval;
pub mod finding;
pub mod golden;
pub mod passes;
pub mod policydoc;
pub mod priors;
pub mod taxonomy;
pub mod versiondiff;

pub use eval::{eval_precision_at_topn, ClassPrecision, EvalReport};
pub use finding::{
    gate, normalize_ws, verify_quote, Finding, GateReport, GroundingError, RejectedFinding,
    Severity,
};
pub use golden::{GoldenFinding, GoldenRecord, Verdict};
pub use passes::{run_static_passes, split_sentences, tag_modality};
pub use policydoc::{
    DocType, Modality, NormativeSentence, PolicyDoc, PolicyMetadata, Section, Source, VersionRecord,
};
pub use priors::{apply_priors, run_analysis};
pub use taxonomy::DefectClass;
pub use versiondiff::{diff_versions, VersionDiff};
