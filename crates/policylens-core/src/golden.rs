//! Golden-set records: the evaluation harness ground truth (ADR-0010).
//! A `GoldenRecord` stores per-finding human verdicts for one document;
//! precision per defect class is computed against it by the LLM-pass
//! evaluation and by the labeling workflow (ADR-0011).

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::finding::Severity;
use crate::policydoc::DocType;
use crate::taxonomy::DefectClass;

/// Human verdict on one finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Not yet reviewed by a human (seed state from the label workflow).
    Unverified,
    /// A real defect the report should keep.
    Confirmed,
    /// A false positive the report must learn to suppress.
    FalsePositive,
}

/// One labeled finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldenFinding {
    /// Defect class from the canonical nine.
    pub class: DefectClass,
    /// Verbatim quoted source text (ADR-0003).
    pub quote: String,
    /// Section anchor the quote came from.
    pub anchor: String,
    /// Reviewer severity opinion (informational; the class carries the
    /// prior).
    pub severity: Severity,
    /// Human verdict.
    pub verdict: Verdict,
    /// Reviewer note: why confirmed or why false positive.
    pub note: String,
}

/// Labeled findings for one document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldenRecord {
    /// Corpus slug of the document.
    pub doc: String,
    /// Stage-0 classification of the document.
    pub doc_type: DocType,
    /// Labeled findings.
    pub findings: Vec<GoldenFinding>,
}

impl GoldenRecord {
    /// Confirmed finding count.
    #[must_use]
    pub fn confirmed(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.verdict == Verdict::Confirmed)
            .count()
    }

    /// False-positive count.
    #[must_use]
    pub fn false_positives(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.verdict == Verdict::FalsePositive)
            .count()
    }

    /// Precision over verdicts cast so far: confirmed divided by
    /// confirmed plus false positives. `None` while unverified, per
    /// ADR-0010 (precision@topN needs human verdicts, not guesses).
    #[must_use]
    pub fn precision(&self) -> Option<f64> {
        let reviewed = self.confirmed() + self.false_positives();
        if reviewed == 0 {
            return None;
        }
        Some(
            f64::from(u32::try_from(self.confirmed()).unwrap_or(0))
                / f64::from(u32::try_from(reviewed).unwrap_or(1)),
        )
    }
}

/// `Confirmed` as a display helper for reports (no Display derive noise).
#[must_use]
pub fn verdict_label(verdict: Verdict) -> String {
    match verdict {
        Verdict::Unverified => String::from("unverified"),
        Verdict::Confirmed => String::from("confirmed"),
        Verdict::FalsePositive => String::from("false-positive"),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;

    #[test]
    fn precision_is_none_until_reviewed() {
        let r = GoldenRecord {
            doc: String::from("doc"),
            doc_type: DocType::Other,
            findings: vec![],
        };
        assert!(r.precision().is_none());
    }

    #[test]
    fn precision_over_cast_verdicts() {
        let r = GoldenRecord {
            doc: String::from("doc"),
            doc_type: DocType::HrPolicy,
            findings: vec![
                GoldenFinding {
                    class: DefectClass::VagueTrigger,
                    quote: String::from("q"),
                    anchor: String::from("s1"),
                    severity: Severity::Low,
                    verdict: Verdict::Confirmed,
                    note: String::new(),
                },
                GoldenFinding {
                    class: DefectClass::VagueTrigger,
                    quote: String::from("q"),
                    anchor: String::from("s1"),
                    severity: Severity::Low,
                    verdict: Verdict::FalsePositive,
                    note: String::new(),
                },
                GoldenFinding {
                    class: DefectClass::VagueTrigger,
                    quote: String::from("q"),
                    anchor: String::from("s1"),
                    severity: Severity::Low,
                    verdict: Verdict::Unverified,
                    note: String::new(),
                },
            ],
        };
        let p = r.precision().expect("reviewed findings exist");
        assert!((p - 0.5).abs() < 1e-9);
    }
}
