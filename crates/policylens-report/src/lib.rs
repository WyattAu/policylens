//! Redline report rendering (ADR-0001): ranked findings per policy, each
//! with quoted evidence, severity, counter-scenario, and suggested
//! redline; per-policy scorecard across the nine defect classes;
//! cross-corpus summary and version diffs.
//!
//! The scorecard below is the first report primitive (build-order step 4
//! per ARCHITECTURE.md); full markdown rendering and version diffs are
//! not implemented yet.

use policylens_core::{DefectClass, Finding};

/// Aggregate findings into a per-class scorecard in canonical class
/// order (ARCHITECTURE.md order, which is the derived `Ord` of
/// `DefectClass`). Classes with zero findings are omitted.
#[must_use]
pub fn scorecard(findings: &[Finding]) -> Vec<(DefectClass, usize)> {
    const ALL: [DefectClass; 9] = [
        DefectClass::DiscretionaryObligation,
        DefectClass::VagueTrigger,
        DefectClass::MissingQuadruple,
        DefectClass::ExceptionWithoutCriteria,
        DefectClass::ThresholdGaming,
        DefectClass::ScopeCarveOut,
        DefectClass::CircularEnforcement,
        DefectClass::CrossDocConflict,
        DefectClass::UndefinedTerm,
    ];
    let mut out: Vec<(DefectClass, usize)> = Vec::new();
    for class in ALL {
        let count = findings.iter().filter(|f| f.class == class).count();
        if count > 0 {
            out.push((class, count));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use policylens_core::Severity;

    fn finding(class: DefectClass) -> Finding {
        Finding {
            class,
            quote: String::from("quote"),
            anchor: String::from("s1"),
            severity: Severity::Low,
            counter_scenario: String::from("scenario"),
            redline_suggestion: String::from("redline"),
        }
    }

    #[test]
    fn scorecard_counts_in_canonical_order() {
        let findings = vec![
            finding(DefectClass::VagueTrigger),
            finding(DefectClass::VagueTrigger),
            finding(DefectClass::CircularEnforcement),
        ];
        let card = scorecard(&findings);
        assert_eq!(
            card,
            vec![
                (DefectClass::VagueTrigger, 2),
                (DefectClass::CircularEnforcement, 1)
            ]
        );
    }

    #[test]
    fn empty_findings_yield_empty_scorecard() {
        assert!(
            scorecard(&[]).is_empty(),
            "no findings must yield no scorecard rows"
        );
    }
}
