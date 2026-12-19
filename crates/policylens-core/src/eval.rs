//! Eval harness (ADR-0010): precision@topN per defect class, computed
//! against golden verdicts. Unverified findings do not count toward
//! precision — a verdict cast by nobody measures nobody (ADR-0011:
//! operator confirmation is the switch).

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::finding::{Finding, Severity};
use crate::golden::{GoldenFinding, GoldenRecord, Verdict};
use crate::taxonomy::DefectClass;

/// Precision measurement for one defect class at one cutoff.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassPrecision {
    /// The measured class.
    pub class: DefectClass,
    /// Cutoff used (top-N of the class's findings, severity-ranked).
    pub topn: usize,
    /// Confirmed verdicts among the reviewed top-N.
    pub confirmed: usize,
    /// Confirmed plus false-positive verdicts among the top-N.
    pub reviewed: usize,
    /// Confirmed / reviewed; `None` while nothing is reviewed.
    pub precision: Option<f64>,
}

/// Full eval report across the nine classes plus an overall figure.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EvalReport {
    /// Per-class measurements; classes with no findings at all are
    /// omitted.
    pub classes: Vec<ClassPrecision>,
    /// Confirmed divided by reviewed across all classes; `None` while
    /// nothing is reviewed.
    pub overall: Option<f64>,
}

/// Rank findings the way the report does (severity descending), then
/// measure precision@topN per class against golden verdicts. Findings
/// are matched to golden entries by (anchor, quote) — the ADR-0003
/// grounding pair, which is stable across re-renders.
#[must_use]
pub fn eval_precision_at_topn(
    findings: &[Finding],
    golden: &GoldenRecord,
    topn: usize,
) -> EvalReport {
    let mut ranked: Vec<&Finding> = findings.iter().collect();
    ranked.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.anchor.cmp(&b.anchor))
    });

    let mut classes: Vec<ClassPrecision> = Vec::new();
    for class in [
        DefectClass::DiscretionaryObligation,
        DefectClass::VagueTrigger,
        DefectClass::MissingQuadruple,
        DefectClass::ExceptionWithoutCriteria,
        DefectClass::ThresholdGaming,
        DefectClass::ScopeCarveOut,
        DefectClass::CircularEnforcement,
        DefectClass::CrossDocConflict,
        DefectClass::UndefinedTerm,
    ] {
        let class_findings: Vec<&Finding> = ranked
            .iter()
            .filter(|f| f.class == class)
            .take(topn)
            .copied()
            .collect();
        if class_findings.is_empty() {
            continue;
        }
        let mut confirmed: usize = 0;
        let mut reviewed: usize = 0;
        for finding in class_findings {
            if let Some(verdict) = golden_verdict(golden, finding) {
                match verdict {
                    Verdict::Confirmed => {
                        confirmed += 1;
                        reviewed += 1;
                    }
                    Verdict::FalsePositive => reviewed += 1,
                    Verdict::Unverified => {}
                }
            }
        }
        let precision = if reviewed == 0 {
            None
        } else {
            Some(
                f64::from(u32::try_from(confirmed).unwrap_or(0))
                    / f64::from(u32::try_from(reviewed).unwrap_or(1)),
            )
        };
        classes.push(ClassPrecision {
            class,
            topn,
            confirmed,
            reviewed,
            precision,
        });
    }

    let total_confirmed: usize = classes.iter().map(|c| c.confirmed).sum();
    let total_reviewed: usize = classes.iter().map(|c| c.reviewed).sum();
    let overall = if total_reviewed == 0 {
        None
    } else {
        Some(
            f64::from(u32::try_from(total_confirmed).unwrap_or(0))
                / f64::from(u32::try_from(total_reviewed).unwrap_or(1)),
        )
    };
    EvalReport { classes, overall }
}

/// Look up the golden verdict for a finding by its grounding pair.
fn golden_verdict(golden: &GoldenRecord, finding: &Finding) -> Option<Verdict> {
    golden
        .findings
        .iter()
        .find(|g: &&GoldenFinding| g.anchor == finding.anchor && g.quote == finding.quote)
        .map(|g| g.verdict)
}

/// Severity tiebreak helper retained for callers ranking outside the
/// report (kept `pub` for the LLM-pass ranking parity).
#[must_use]
pub fn severity_rank(finding: &Finding) -> u8 {
    match finding.severity {
        Severity::Low => 1,
        Severity::Medium => 2,
        Severity::High => 3,
        Severity::Critical => 4,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::policydoc::DocType;

    fn finding(class: DefectClass, quote: &str, anchor: &str, severity: Severity) -> Finding {
        Finding {
            class,
            quote: String::from(quote),
            anchor: String::from(anchor),
            severity,
            counter_scenario: String::from("scenario"),
            redline_suggestion: String::from("redline"),
        }
    }

    fn golden_entry(
        class: DefectClass,
        quote: &str,
        anchor: &str,
        verdict: Verdict,
    ) -> GoldenFinding {
        GoldenFinding {
            class,
            quote: String::from(quote),
            anchor: String::from(anchor),
            severity: Severity::Low,
            verdict,
            note: String::new(),
        }
    }

    #[test]
    fn precision_counts_only_cast_verdicts() {
        let findings = vec![
            finding(DefectClass::VagueTrigger, "q1", "s1", Severity::Low),
            finding(DefectClass::VagueTrigger, "q2", "s1", Severity::Low),
            finding(DefectClass::VagueTrigger, "q3", "s1", Severity::Low),
        ];
        let golden = GoldenRecord {
            doc: String::from("doc"),
            doc_type: DocType::HrPolicy,
            findings: vec![
                golden_entry(DefectClass::VagueTrigger, "q1", "s1", Verdict::Confirmed),
                golden_entry(
                    DefectClass::VagueTrigger,
                    "q2",
                    "s1",
                    Verdict::FalsePositive,
                ),
                golden_entry(DefectClass::VagueTrigger, "q3", "s1", Verdict::Unverified),
            ],
        };
        let report = eval_precision_at_topn(&findings, &golden, 5);
        let cp = report.classes.first().expect("vague class present");
        assert_eq!((cp.confirmed, cp.reviewed), (1, 2));
        let p = cp.precision.expect("reviewed findings exist");
        assert!((p - 0.5).abs() < 1e-9);
        let overall = report.overall.expect("reviewed findings exist");
        assert!((overall - 0.5).abs() < 1e-9);
    }

    #[test]
    fn topn_cuts_by_severity_rank() {
        let findings = vec![
            finding(DefectClass::CircularEnforcement, "low", "s1", Severity::Low),
            finding(
                DefectClass::CircularEnforcement,
                "high",
                "s2",
                Severity::High,
            ),
        ];
        let golden = GoldenRecord {
            doc: String::from("doc"),
            doc_type: DocType::CodeOfConduct,
            findings: vec![
                golden_entry(
                    DefectClass::CircularEnforcement,
                    "high",
                    "s2",
                    Verdict::Confirmed,
                ),
                golden_entry(
                    DefectClass::CircularEnforcement,
                    "low",
                    "s1",
                    Verdict::FalsePositive,
                ),
            ],
        };
        let report = eval_precision_at_topn(&findings, &golden, 1);
        let cp = report.classes.first().expect("class present");
        assert_eq!(
            (cp.confirmed, cp.reviewed),
            (1, 1),
            "top-1 by severity is the High finding"
        );
        assert_eq!(cp.precision, Some(1.0));
    }

    #[test]
    fn unmeasured_classes_report_none_not_omitted() {
        let findings = vec![finding(DefectClass::VagueTrigger, "q", "s1", Severity::Low)];
        let golden = GoldenRecord {
            doc: String::from("doc"),
            doc_type: DocType::Other,
            findings: vec![],
        };
        let report = eval_precision_at_topn(&findings, &golden, 5);
        // Findings exist but nobody reviewed: the class is reported with
        // precision None (informative), and the overall is None.
        let cp = report
            .classes
            .first()
            .expect("class with findings is present");
        assert_eq!(cp.class, DefectClass::VagueTrigger);
        assert_eq!((cp.confirmed, cp.reviewed), (0, 0));
        assert!(cp.precision.is_none());
        assert!(report.overall.is_none());
    }
}
