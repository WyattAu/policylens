//! Cross-revision diff analysis: quiet-weakening detection (ADR-0008,
//! ADR-0011 Phase 2). Compares two revisions of the same document and
//! surfaces what enforcement language disappeared: removed obligations
//! and removed consequence sentences. Added text is reported for
//! completeness; the weakening signals are the finding class.
//!
//! Sentence matching is exact modulo whitespace (the same normalization
//! the grounding gate uses), so paraphrased rewording shows as
//! remove-plus-add honestly rather than being silently merged.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::finding::normalize_ws;
use crate::passes::has_consequence_cue;
use crate::policydoc::PolicyDoc;
use crate::taxonomy::DefectClass;
use crate::{split_sentences, tag_modality, Finding, Modality, Severity};

/// The result of comparing two revisions.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VersionDiff {
    /// Normalized sentences present before and absent after.
    pub removed: Vec<String>,
    /// Normalized sentences present after and absent before.
    pub added: Vec<String>,
    /// Weakening signals among the removed sentences.
    pub weakening: Vec<Finding>,
}

/// Diff two revisions of one document. `old` is the earlier revision.
/// Weakening findings carry class and severity like static findings
/// (CircularEnforcement-class severity rules do not apply here; removed
/// obligations are High, removed consequences Medium) and are grounded
/// in the earlier revision's text.
#[must_use]
pub fn diff_versions(old: &PolicyDoc, new: &PolicyDoc) -> VersionDiff {
    let old_set = sentence_set(old);
    let new_set = sentence_set(new);
    let mut removed: Vec<String> = old_set.difference(&new_set).cloned().collect();
    removed.sort();
    let mut added: Vec<String> = new_set.difference(&old_set).cloned().collect();
    added.sort();

    let mut weakening: Vec<Finding> = Vec::new();
    for sentence in &removed {
        if tag_modality(sentence) == Modality::Obligation {
            weakening.push(Finding {
                class: DefectClass::DiscretionaryObligation,
                quote: String::from(sentence),
                anchor: anchor_for(old, sentence),
                severity: Severity::High,
                counter_scenario: String::from(
                    "An obligation present in the earlier revision disappeared in this one: \
                     whatever it required is no longer required at all.",
                ),
                redline_suggestion: String::from(
                    "Restore the obligation, or record the deliberate policy change with \
                     reasons and a date.",
                ),
            });
        } else if has_consequence_cue(sentence) {
            weakening.push(Finding {
                class: DefectClass::MissingQuadruple,
                quote: String::from(sentence),
                anchor: anchor_for(old, sentence),
                severity: Severity::Medium,
                counter_scenario: String::from(
                    "Consequence language was removed between revisions: the enforcement \
                     teeth for this policy weakened quietly.",
                ),
                redline_suggestion: String::from(
                    "Restore the consequence language, or record the deliberate policy \
                     change with reasons and a date.",
                ),
            });
        }
    }
    VersionDiff {
        removed,
        added,
        weakening,
    }
}

/// Normalized sentence set for a document (order-independent compare).
fn sentence_set(doc: &PolicyDoc) -> BTreeSet<String> {
    doc.sections
        .iter()
        .flat_map(|s| split_sentences(&s.text))
        .map(normalize_ws)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Find the section id holding `sentence` in `doc`, falling back to the
/// first section.
fn anchor_for(doc: &PolicyDoc, sentence: &str) -> String {
    doc.sections
        .iter()
        .find(|s| normalize_ws(&s.text).contains(sentence))
        .map_or_else(
            || {
                doc.sections
                    .first()
                    .map(|s| s.id.clone())
                    .unwrap_or_default()
            },
            |s| s.id.clone(),
        )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use crate::policydoc::{DocType, PolicyMetadata, Section, Source};
    use std::collections::BTreeMap;

    fn doc(text: &str) -> PolicyDoc {
        PolicyDoc {
            source: Source::Public,
            doc_type: DocType::HrPolicy,
            version_history: Vec::new(),
            sections: vec![Section {
                id: String::from("s1"),
                heading: String::from("Rules"),
                text: String::from(text),
                normative_sentences: Vec::new(),
            }],
            defined_terms: BTreeMap::new(),
            cross_refs: Vec::new(),
            metadata: PolicyMetadata::default(),
            outbound_links: Vec::new(),
        }
    }

    #[test]
    fn removed_obligation_is_a_weakening_signal() {
        let old = doc("Managers must acknowledge reports within 2 days. Staff may request leave.");
        let new = doc("Staff may request leave.");
        let d = diff_versions(&old, &new);
        let first = d.weakening.first().expect("obligation removal must signal");
        assert_eq!(first.class, DefectClass::DiscretionaryObligation);
        assert_eq!(first.severity, Severity::High);
        assert!(d.removed.iter().any(|s| s.contains("must acknowledge")));
    }

    #[test]
    fn removed_consequence_is_a_weakening_signal() {
        let old = doc("Staff may request leave. Violations will result in disciplinary action.");
        let new = doc("Staff may request leave.");
        let d = diff_versions(&old, &new);
        let first = d
            .weakening
            .first()
            .expect("consequence removal must signal");
        assert_eq!(first.class, DefectClass::MissingQuadruple);
        assert_eq!(first.severity, Severity::Medium);
    }

    #[test]
    fn added_sentences_reported_not_flagged() {
        let old = doc("Staff may request leave.");
        let new = doc("Staff may request leave. Reports must be handled promptly.");
        let d = diff_versions(&old, &new);
        assert!(d.weakening.is_empty(), "additions are not weakening");
        assert!(d
            .added
            .iter()
            .any(|s| s.contains("must be handled promptly")));
    }

    #[test]
    fn identical_revisions_diff_empty() {
        let d = diff_versions(&doc("One rule only."), &doc("One rule only."));
        assert!(d.removed.is_empty() && d.added.is_empty() && d.weakening.is_empty());
    }
}
