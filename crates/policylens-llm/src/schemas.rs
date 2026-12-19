//! Structured-output schemas for the LLM passes. Each schema is the
//! serde contract the model must satisfy; failures re-prompt once, then
//! degrade to deterministic-pass findings only (ADR-0010). All emitted
//! findings still pass the quote-or-reject gate (ADR-0003).

use policylens_core::{DefectClass, Finding, Severity};
use serde::{Deserialize, Serialize};

/// Pass 2a: classification of one candidate exception clause
/// (deterministic pass flagged it; the LLM judges criteria presence).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExceptionJudgment {
    /// Verbatim quote of the clause (must match the flagged span).
    pub quote: String,
    /// Section anchor the clause came from.
    pub anchor: String,
    /// True when the clause grants an exception or waiver.
    pub is_exception: bool,
    /// True when the clause states objective criteria, a decider, and a
    /// recording duty — the three legs of a criteria'd exception.
    pub criteria_present: bool,
    /// Why: one or two sentences, citing the clause's own words.
    pub rationale: String,
}

/// Pass 2b batch: loophole hypotheses for one document, in the Finding
/// shape so the gate and report consume them unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassBatch {
    /// Hypothesized findings; each must quote verbatim source text.
    pub findings: Vec<Finding>,
    /// Model self-assessment of coverage (which sections were examined).
    pub sections_examined: Vec<String>,
}

/// Pass 2c: one cross-document contradiction (class 8, corpus-level).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContradictionPair {
    /// Slug of the first document.
    pub doc_a: String,
    /// Slug of the second document.
    pub doc_b: String,
    /// Verbatim quote from A.
    pub quote_a: String,
    /// Section anchor in A.
    pub anchor_a: String,
    /// Verbatim quote from B.
    pub quote_b: String,
    /// Section anchor in B.
    pub anchor_b: String,
    /// The conflict, stated concretely (what a reader can now pick).
    pub conflict: String,
    /// Severity of acting on the lenient option.
    pub severity: Severity,
    /// Class: always `CrossDocConflict`; kept explicit for envelope
    /// round-trips.
    pub class: DefectClass,
}

impl ContradictionPair {
    /// Convert to a grounding-candidate finding against doc A (the
    /// gate verifies the quote in A; B's quote is recorded in the
    /// conflict description).
    #[must_use]
    pub fn to_finding(&self) -> Finding {
        Finding {
            class: self.class,
            quote: self.quote_a.clone(),
            anchor: self.anchor_a.clone(),
            severity: self.severity,
            counter_scenario: format!(
                "Contradicts `{}` ({}): {}. A reader selects the lenient option.",
                self.doc_b, self.anchor_b, self.conflict
            ),
            redline_suggestion: String::from(
                "Align the two documents on the stricter requirement, or record which \
                 governs and when.",
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[test]
    fn schemas_round_trip() {
        let j = ExceptionJudgment {
            quote: String::from("may be waived"),
            anchor: String::from("s2"),
            is_exception: true,
            criteria_present: false,
            rationale: String::from("no criteria stated"),
        };
        let json = serde_json::to_string(&j).expect("serialize");
        let back: ExceptionJudgment = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(j, back);

        let c = ContradictionPair {
            doc_a: String::from("a"),
            doc_b: String::from("b"),
            quote_a: String::from("within 24 hours"),
            anchor_a: String::from("s1"),
            quote_b: String::from("immediately"),
            anchor_b: String::from("s1"),
            conflict: String::from("reporting deadline differs"),
            severity: Severity::Medium,
            class: DefectClass::CrossDocConflict,
        };
        let json = serde_json::to_string(&c).expect("serialize");
        let back: ContradictionPair = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(c, back);
    }

    #[test]
    fn contradiction_pair_finds_against_doc_a() {
        let c = ContradictionPair {
            doc_a: String::from("a"),
            doc_b: String::from("b"),
            quote_a: String::from("within 24 hours"),
            anchor_a: String::from("s1"),
            quote_b: String::from("immediately"),
            anchor_b: String::from("s1"),
            conflict: String::from("deadline differs"),
            severity: Severity::Medium,
            class: DefectClass::CrossDocConflict,
        };
        let f = c.to_finding();
        assert_eq!(f.class, DefectClass::CrossDocConflict);
        assert_eq!(f.quote, "within 24 hours");
        assert!(f.counter_scenario.contains("deadline differs"));
    }
}
