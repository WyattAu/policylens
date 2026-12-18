//! Findings and the quote-or-reject grounding gate (ADR-0003).
//!
//! Every finding MUST carry a verbatim quote plus the section anchor it
//! came from. `verify_quote` and `gate` enforce this mechanically: a
//! quote that does not resolve to its cited section as an exact match
//! modulo whitespace is rejected, never auto-corrected and never
//! fuzzy-matched.

use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::policydoc::PolicyDoc;
use crate::taxonomy::DefectClass;

/// How easily a defect is exploited, weighted by damage if exploited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Signal for LLM confirmation or human review; may be noise.
    Low,
    /// Reliable enough to act on after verification.
    Medium,
    /// High-confidence defect worth a redline on its own.
    High,
    /// Enforcement-defeating defect (e.g. interested party holds waiver
    /// power); fix before anything else.
    Critical,
}

/// A grounded defect finding. The quote is verbatim source text and the
/// anchor is the section it came from (ADR-0003).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    /// Defect class from the canonical nine.
    pub class: DefectClass,
    /// Verbatim quoted source text.
    pub quote: String,
    /// Section identifier the quote came from.
    pub anchor: String,
    /// Ranked severity.
    pub severity: Severity,
    /// Concrete description of how the clause is gamed or left
    /// unenforced.
    pub counter_scenario: String,
    /// Proposed replacement or addition.
    pub redline_suggestion: String,
}

/// Why a finding was rejected by the grounding gate.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GroundingError {
    /// The cited section does not exist in the document.
    #[error("unknown section anchor: {anchor}")]
    SectionNotFound {
        /// The anchor that failed to resolve.
        anchor: String,
    },
    /// The quote is not an exact (whitespace-normalized) match inside
    /// the cited section. Paraphrases are rejected, not corrected.
    #[error("quote not found in section {anchor}; paraphrases are rejected")]
    QuoteNotInAnchor {
        /// The anchor the quote was checked against.
        anchor: String,
    },
}

/// Collapse whitespace runs to single spaces and trim, so matching is
/// exact modulo insignificant whitespace.
#[must_use]
pub fn normalize_ws(input: &str) -> String {
    input.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// Verify that `quote` occurs inside the section `anchor` of `doc`,
/// exact modulo whitespace (ADR-0003 gate).
///
/// # Errors
///
/// Returns `GroundingError::SectionNotFound` when the anchor does not
/// resolve, and `GroundingError::QuoteNotInAnchor` when the quote is
/// absent from the section text.
pub fn verify_quote(doc: &PolicyDoc, quote: &str, anchor: &str) -> Result<(), GroundingError> {
    let section = doc
        .sections
        .iter()
        .find(|s| s.id == anchor)
        .ok_or_else(|| GroundingError::SectionNotFound {
            anchor: String::from(anchor),
        })?;
    let haystack = normalize_ws(&section.text);
    let needle = normalize_ws(quote);
    if haystack.contains(&needle) {
        Ok(())
    } else {
        Err(GroundingError::QuoteNotInAnchor {
            anchor: String::from(anchor),
        })
    }
}

/// A finding the gate rejected, with the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedFinding {
    /// The quote that failed verification.
    pub quote: String,
    /// The anchor it was checked against.
    pub anchor: String,
    /// Why it was rejected.
    pub reason: GroundingError,
}

/// Outcome of the grounding gate: accepted findings move on to ranking;
/// rejected findings are surfaced loudly (never dropped silently).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GateReport {
    /// Findings whose quotes verified.
    pub accepted: Vec<Finding>,
    /// Findings that failed verification, with reasons.
    pub rejected: Vec<RejectedFinding>,
}

/// Run the quote-or-reject gate over a batch of findings (ADR-0003).
#[must_use]
pub fn gate(doc: &PolicyDoc, findings: Vec<Finding>) -> GateReport {
    let mut accepted: Vec<Finding> = Vec::new();
    let mut rejected: Vec<RejectedFinding> = Vec::new();
    for finding in findings {
        match verify_quote(doc, &finding.quote, &finding.anchor) {
            Ok(()) => accepted.push(finding),
            Err(reason) => rejected.push(RejectedFinding {
                quote: finding.quote,
                anchor: finding.anchor,
                reason,
            }),
        }
    }
    GateReport { accepted, rejected }
}
