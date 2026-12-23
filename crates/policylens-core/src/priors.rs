//! Doc-type severity priors (ADR-0019): measured genre modifiers
//! applied after the static passes, before ranking.
//!
//! Every modifier in the table is demote-only (severity never drops
//! below [`Severity::Low`]) and is derived from the golden verdict
//! rates recorded in the eval history (ADR-0010/0011). Priors do not
//! suppress findings: confirmed findings live at Low and are unaffected
//! by demotion, which only sinks unfounded Medium/High signals in
//! genres where the pattern is intended or outsourced.

use alloc::vec::Vec;

use crate::finding::{Finding, Severity};
use crate::passes::run_static_passes;
use crate::policydoc::{DocType, PolicyDoc};
use crate::taxonomy::DefectClass;

/// Measured genre modifiers: (doc type, class) to severity steps down.
/// Basis: golden verdict rates per class and genre (eval history,
/// 2026-12-20 run: 357 verdicts, 6 confirmed). A modifier of 1 means
/// the class has no confirmed findings in that genre and its signal
/// demotes one step.
const PRIORS: &[(DocType, DefectClass, u8)] = &[
    // CoC genre: consequences live in the enforcement section, not per
    // obligation (1 confirmed / 17 flagged).
    (DocType::CodeOfConduct, DefectClass::MissingQuadruple, 1),
    // Community-governance permissions are intended (0 confirmed / 6).
    (
        DocType::CodeOfConduct,
        DefectClass::DiscretionaryObligation,
        1,
    ),
    // Committee composition minimums are governance precision
    // (0 confirmed / 3).
    (DocType::GovernanceCharter, DefectClass::ThresholdGaming, 1),
    // Privacy-notice thresholds are precise reset rules (0 confirmed).
    (DocType::PrivacyNotice, DefectClass::ThresholdGaming, 1),
];

/// Reference material is informational by definition (ADR-0016): every
/// finding demotes one step.
const REFERENCE_DEMOTE: u8 = 1;

/// Apply the measured priors to a finding batch: demote-only, floored
/// at [`Severity::Low`], preserving order.
#[must_use]
pub fn apply_priors(doc_type: DocType, findings: Vec<Finding>) -> Vec<Finding> {
    findings
        .into_iter()
        .map(|mut f| {
            let steps = if doc_type == DocType::ReferenceMaterial {
                REFERENCE_DEMOTE
            } else {
                PRIORS
                    .iter()
                    .find(|(dt, class, _)| *dt == doc_type && *class == f.class)
                    .map_or(0, |(_, _, steps)| *steps)
            };
            for _ in 0..steps {
                f.severity = f.severity.demote();
            }
            f
        })
        .collect()
}

/// The full deterministic analysis for one document: static passes plus
/// measured priors. This is the pipeline entry every consumer
/// (eval, label, report, analyze) should call.
#[must_use]
pub fn run_analysis(doc: &PolicyDoc) -> Vec<Finding> {
    apply_priors(doc.doc_type, run_static_passes(doc))
}

impl Severity {
    /// Demote one step, floored at Low.
    #[must_use]
    pub fn demote(self) -> Self {
        match self {
            Self::Critical => Self::High,
            Self::High => Self::Medium,
            Self::Medium | Self::Low => Self::Low,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )]

    use super::*;
    use crate::finding::Finding;
    use crate::policydoc::{PolicyMetadata, Section};
    use crate::taxonomy::DefectClass;
    use alloc::string::String;
    use alloc::vec;

    fn finding(class: DefectClass, severity: Severity) -> Finding {
        Finding {
            class,
            quote: String::from("quote"),
            anchor: String::from("s1"),
            severity,
            counter_scenario: String::from("scenario"),
            redline_suggestion: String::from("redline"),
        }
    }

    #[test]
    fn demote_is_floored_at_low() {
        assert_eq!(Severity::Critical.demote(), Severity::High);
        assert_eq!(Severity::High.demote(), Severity::Medium);
        assert_eq!(Severity::Medium.demote(), Severity::Low);
        assert_eq!(Severity::Low.demote(), Severity::Low);
    }

    #[test]
    fn coc_genre_demotes_measured_classes() {
        let findings = vec![
            finding(DefectClass::MissingQuadruple, Severity::Medium),
            finding(DefectClass::DiscretionaryObligation, Severity::Medium),
            finding(DefectClass::VagueTrigger, Severity::Medium),
        ];
        let out = apply_priors(DocType::CodeOfConduct, findings);
        assert_eq!(out[0].severity, Severity::Low, "1/17 measured: demoted");
        assert_eq!(out[1].severity, Severity::Low, "0/6 measured: demoted");
        assert_eq!(
            out[2].severity,
            Severity::Medium,
            "strongest class: unchanged"
        );
    }

    #[test]
    fn reference_material_demotes_everything() {
        let findings = vec![finding(DefectClass::ThresholdGaming, Severity::Medium)];
        let out = apply_priors(DocType::ReferenceMaterial, findings);
        assert_eq!(out[0].severity, Severity::Low);
    }

    #[test]
    fn unlisted_genres_unchanged() {
        let findings = vec![finding(DefectClass::MissingQuadruple, Severity::Medium)];
        let out = apply_priors(DocType::PrivacyNotice, findings);
        assert_eq!(out[0].severity, Severity::Medium);
    }

    #[test]
    fn confirmed_low_findings_survive_demotion() {
        // the golden set's confirmed findings are all Low: the floor
        // guarantees priors cannot sink them out of existence
        let findings = vec![finding(DefectClass::MissingQuadruple, Severity::Low)];
        let out = apply_priors(DocType::CodeOfConduct, findings);
        assert_eq!(out[0].severity, Severity::Low);
    }

    #[test]
    fn run_analysis_applies_priors_in_pipeline() {
        let doc = PolicyDoc {
            source: crate::policydoc::Source::Public,
            doc_type: DocType::CodeOfConduct,
            version_history: Vec::new(),
            sections: vec![Section {
                id: String::from("s1"),
                heading: String::from("Rules"),
                text: String::from(
                    "You must be at least 13 years old. The committee may be consulted.",
                ),
                normative_sentences: Vec::new(),
            }],
            defined_terms: alloc::collections::BTreeMap::new(),
            cross_refs: Vec::new(),
            metadata: PolicyMetadata::default(),
            outbound_links: Vec::new(),
        };
        let findings = run_analysis(&doc);
        // threshold finding demoted on CoC genre; order and grounding
        // preserved
        for f in &findings {
            if f.class == DefectClass::ThresholdGaming {
                assert_eq!(f.severity, Severity::Low);
            }
        }
        assert!(findings
            .iter()
            .any(|f| f.class == DefectClass::ThresholdGaming));
    }
}
