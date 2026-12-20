//! Deterministic static passes over `PolicyDoc` (ADR-0004, pass family 1).
//!
//! Every finding emitted here is grounded by construction: the quote is
//! an exact sentence substring of the cited section, so the ADR-0003
//! gate accepts it. Heuristics are deliberately conservative and emit
//! Low/Medium severity signals; the LLM passes (family 2) confirm,
//! classify, and rank. Lexicon hits are signals for confirmation, not
//! standalone verdicts.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::finding::{Finding, Severity};
use crate::policydoc::{Modality, PolicyDoc, Section};
use crate::taxonomy::DefectClass;

/// Vague qualifiers that make enforcement triggers unmeasurable.
const VAGUE_TERMS: &[&str] = &[
    "reasonable",
    "appropriate",
    "promptly",
    "as needed",
    "periodically",
    "significant",
    "timely",
    "practicable",
    "as applicable",
    "from time to time",
    "sufficient",
    "adequate",
    "substantial",
];

/// Duration units that combine with digits into gamed thresholds.
const DURATION_UNITS: &[&str] = &["day", "hour", "week", "month", "year"];

/// Calendar and notice phrases that depend on unstated conventions.
const CALENDAR_PHRASES: &[&str] = &[
    "business day",
    "working day",
    "written notice",
    "business hours",
];

/// Phrases that convert a duty into an untested escape hatch.
const EXCEPTION_PHRASES: &[&str] = &[
    "sole discretion",
    "at its discretion",
    "unless otherwise determined",
    "in exceptional circumstances",
    "may be waived",
    "may waive",
    "as deemed necessary",
    "at management discretion",
];

/// Role cues that make a waiver power circular when held by the
/// interested party.
const ROLE_CUES: &[&str] = &[
    "chief",
    "ceo",
    "cfo",
    "director",
    "officer",
    "head of",
    "committee",
    "their own",
];

/// Duty verbs: when a sentence with one of these is Permission-modality,
/// a duty may be phrased as an option.
const DUTY_VERBS: &[&str] = &[
    "provide",
    "report",
    "review",
    "ensure",
    "maintain",
    "complete",
    "notify",
    "train",
    "update",
    "deliver",
    "investigate",
    "acknowledge",
];

/// Consequence cues: evidence that a section states what happens on
/// violation. Exposed for the version-diff weakening detector.
#[must_use]
pub fn has_consequence_cue(lower: &str) -> bool {
    any_phrase(&lower.to_ascii_lowercase(), CONSEQUENCE_CUES)
}
const CONSEQUENCE_CUES: &[&str] = &[
    "terminat",
    "suspend",
    "disciplinary",
    "revoke",
    "violation",
    "breach",
    "sanction",
    "dismiss",
    "penalt",
    "damages",
    "liabilit",
    "corrective",
    "action may be taken",
];

/// Population words whose absence makes "applies to all employees" a
/// carve-out signal.
const POPULATION_WORDS: &[&str] = &[
    "contractor",
    "consultant",
    "subsidiary",
    "affiliate",
    "vendor",
    "intern",
];

/// Load-bearing terms that decide outcomes; undefined, they are pure
/// judgment calls (class 9).
const LOAD_BEARING_TERMS: &[&str] = &[
    "serious misconduct",
    "gross misconduct",
    "business days",
    "business day",
    "written notice",
    "reasonable notice",
    "confidential information",
    "conflict of interest",
];

/// Split text into sentences at `.`, `!`, `?` followed by whitespace.
/// Heuristic on purpose: abbreviations like `e.g.` split too, which is
/// acceptable noise for signal passes. Returned slices are verbatim
/// (trimmed) substrings of the input, preserving the ADR-0003
/// substring invariant.
#[must_use]
pub fn split_sentences(text: &str) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    let mut start: usize = 0;
    let mut prev_punct: bool = false;
    for (idx, ch) in text.char_indices() {
        if ch.is_whitespace() && prev_punct {
            if let Some(seg) = text.get(start..idx) {
                let trimmed = seg.trim();
                if !trimmed.is_empty() {
                    out.push(trimmed);
                }
            }
            start = idx;
            prev_punct = false;
            continue;
        }
        prev_punct = matches!(ch, '.' | '!' | '?');
    }
    if let Some(seg) = text.get(start..) {
        let trimmed = seg.trim();
        if !trimmed.is_empty() {
            out.push(trimmed);
        }
    }
    out
}

/// True when `word` appears as a standalone word in `lower`.
fn any_word(lower: &str, words: &[&str]) -> bool {
    words.iter().any(|w| {
        lower
            .split(|c: char| !c.is_ascii_alphabetic())
            .any(|tok| tok == *w)
    })
}

/// True when `phrase` appears anywhere in `lower`.
fn any_phrase(lower: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| lower.contains(*p))
}

/// Tag the deontic modality of one sentence. Heuristic, documented:
/// obligation cues outrank recommendation cues, which outrank
/// permission cues. Prohibitions (`must not`, `may not`) tag as their
/// surface modality; refining negation handling is pass-family-2 work.
#[must_use]
pub fn tag_modality(sentence: &str) -> Modality {
    let lower = sentence.to_ascii_lowercase();
    let obligation: &[&str] = &[
        "must",
        "shall",
        "required",
        "obligated",
        "obliged",
        "mandatory",
        "prohibited",
    ];
    let recommendation: &[&str] = &["should", "encouraged", "recommended", "ought"];
    let permission: &[&str] = &[
        "may",
        "can",
        "might",
        "permitted",
        "discretion",
        "optional",
        "entitled",
    ];
    let obligation_phrases: &[&str] = &["is required to", "are required to", "it is mandatory"];
    let recommendation_phrases: &[&str] = &["is expected to", "is encouraged to"];
    let permission_phrases: &[&str] = &["at its discretion", "is permitted to", "is entitled to"];

    if any_word(&lower, obligation) || any_phrase(&lower, obligation_phrases) {
        Modality::Obligation
    } else if any_word(&lower, recommendation) || any_phrase(&lower, recommendation_phrases) {
        Modality::Recommendation
    } else if any_word(&lower, permission) || any_phrase(&lower, permission_phrases) {
        Modality::Permission
    } else {
        Modality::Declarative
    }
}

/// Build a grounded finding: the quote is the verbatim sentence, which
/// is by construction a substring of the cited section.
fn signal(
    class: DefectClass,
    severity: Severity,
    section_id: &str,
    sentence: &str,
    scenario: &str,
    redline: &str,
) -> Finding {
    Finding {
        class,
        quote: String::from(sentence),
        anchor: String::from(section_id),
        severity,
        counter_scenario: String::from(scenario),
        redline_suggestion: String::from(redline),
    }
}

/// Duty-adjacent and meta-commitment cues that boost vague-trigger
/// severity: a vague qualifier attached to an obligation, a
/// first-person commitment, or a statement about the policy document
/// itself is the confirmed finding pattern (golden set, 2026-12-19).
const META_COMMITMENT_CUES: &[&str] = &[
    "this policy",
    "privacy policy",
    "these terms",
    "this notice",
    "we will endeavor",
    "endeavor to",
    "take steps to",
    "regulatory authorities",
];

/// Class 2: vague qualifiers on or near enforcement-relevant text. One
/// finding per sentence, naming every vague term found in it. Severity
/// is calibrated by the confirmed golden pattern: a vague qualifier on
/// an obligation or a policy-meta commitment ranks Medium; on
/// permissions or descriptions it stays Low.
fn vague_pass(section: &Section, sentences: &[&str]) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    for sentence in sentences {
        let lower = sentence.to_ascii_lowercase();
        let found: Vec<&str> = VAGUE_TERMS
            .iter()
            .copied()
            .filter(|term| {
                if term.contains(' ') {
                    lower.contains(term)
                } else {
                    any_word(&lower, core::slice::from_ref(term))
                }
            })
            .collect();
        if found.is_empty() {
            continue;
        }
        let terms = found.join(", ");
        let severity = if tag_modality(sentence) == Modality::Obligation
            || any_phrase(&lower, META_COMMITMENT_CUES)
        {
            Severity::Medium
        } else {
            Severity::Low
        };
        out.push(signal(
            DefectClass::VagueTrigger,
            severity,
            &section.id,
            sentence,
            &format!(
                "Enforcement depends on undefined judgment: the phrasing uses the vague qualifier(s) \
                 `{terms}`, so no breach is measurable and enforcement becomes discretionary in \
                 practice."
            ),
            "Replace each vague qualifier with an objective, measurable definition, or move the \
             judgment into a defined term with stated criteria.",
        ));
    }
    out
}

/// Class 5: quantified thresholds and convention-dependent calendars.
fn threshold_pass(section: &Section, sentences: &[&str]) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    for sentence in sentences {
        let lower = sentence.to_ascii_lowercase();
        let has_digit = sentence.chars().any(|c| c.is_ascii_digit());
        let has_unit = DURATION_UNITS.iter().any(|u| lower.contains(u));
        let has_calendar = any_phrase(&lower, CALENDAR_PHRASES);
        if (!has_digit || !has_unit) && !has_calendar {
            continue;
        }
        out.push(signal(
            DefectClass::ThresholdGaming,
            Severity::Low,
            &section.id,
            sentence,
            "Boundary-condition exposure: a numeric threshold invites sitting exactly on the \
             boundary, and calendar-dependent wording (business days, written notice) depends on \
             an unstated timezone, holiday calendar, or medium.",
            "State thresholds inclusively with the counting convention, and define the calendar \
             (timezone, holidays, acceptable notice medium) or reference a defined term.",
        ));
    }
    out
}

/// Classes 4 and 7: untested escape hatches, and waiver power held by
/// the interested party. Class 7 fires when an exception phrase
/// co-occurs with a role cue in the same sentence; it is the one static
/// finding that starts at High severity.
fn exception_pass(section: &Section, sentences: &[&str]) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    for sentence in sentences {
        let lower = sentence.to_ascii_lowercase();
        if !any_phrase(&lower, EXCEPTION_PHRASES) {
            continue;
        }
        out.push(signal(
            DefectClass::ExceptionWithoutCriteria,
            Severity::Medium,
            &section.id,
            sentence,
            "Escape hatch without a test: the exception or waiver is decided by someone's \
             discretion with no stated criteria, so the rule can be quietly suspended for any \
             case the enforcer chooses.",
            "State the objective criteria under which the exception applies, who decides, and \
             require the decision to be recorded with reasons.",
        ));
        if any_phrase(&lower, ROLE_CUES) {
            out.push(signal(
                DefectClass::CircularEnforcement,
                Severity::High,
                &section.id,
                sentence,
                "Circular enforcement: the waiver power sits with a role that is also an \
                 interested party in enforcement, so the enforcer can exempt itself or its \
                 allies from the rule.",
                "Move waiver authority to a party without enforcement interests in the case, \
                 with recorded reasons and an appeal path.",
            ));
        }
    }
    out
}

/// Class 1: duty phrased as permission. Heuristic signal only: rights
/// phrased as permission (e.g. `employees may report concerns`) also
/// fire here, which is why the severity is Low and the LLM passes
/// confirm intent.
fn discretionary_duty_pass(section: &Section, sentences: &[&str]) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    for sentence in sentences {
        if tag_modality(sentence) != Modality::Permission {
            continue;
        }
        let lower = sentence.to_ascii_lowercase();
        if !any_word(&lower, DUTY_VERBS) {
            continue;
        }
        out.push(signal(
            DefectClass::DiscretionaryObligation,
            Severity::Low,
            &section.id,
            sentence,
            "Possible duty phrased as an option: `may` wording converts an expected action into \
             a permission, so non-performance is not a breach.",
            "If this is a duty, replace `may` with `must`; if it is a right, keep `may` but \
             confirm intent in review.",
        ));
    }
    out
}

/// Class 3: obligations whose section states no consequence. Only the
/// consequence leg of the quadruple is mechanically checked here; the
/// owner and SLA legs use internal metadata at the report stage
/// (ADR-0002).
fn quadruple_pass(section: &Section, sentences: &[&str]) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let section_lower = section.text.to_ascii_lowercase();
    let has_consequence = any_phrase(&section_lower, CONSEQUENCE_CUES);
    if has_consequence {
        return out;
    }
    for sentence in sentences {
        if tag_modality(sentence) != Modality::Obligation {
            continue;
        }
        out.push(signal(
            DefectClass::MissingQuadruple,
            Severity::Low,
            &section.id,
            sentence,
            "Obligation without consequence: nothing in this section states what happens when \
             the obligation is breached, and no owner, SLA, or audit mechanism is recorded, so \
             nothing operationalizes enforcement.",
            "State the consequence of breach, the accountable owner, the response deadline, and \
             the audit mechanism that detects breaches.",
        ));
    }
    out
}

/// Class 6: "applies to all employees" with no wider-population words
/// anywhere in the document.
fn scope_pass(section: &Section, sentences: &[&str], doc: &PolicyDoc) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let doc_lower = doc.normalized_text().to_ascii_lowercase();
    let covers_population = POPULATION_WORDS.iter().any(|w| doc_lower.contains(w));
    if covers_population {
        return out;
    }
    for sentence in sentences {
        let lower = sentence.to_ascii_lowercase();
        let scoped = lower.contains("applies to")
            && (lower.contains("all employees") || lower.contains("every employee"));
        if !scoped {
            continue;
        }
        out.push(signal(
            DefectClass::ScopeCarveOut,
            Severity::Low,
            &section.id,
            sentence,
            "Scope evaporation: the policy names employees only and never mentions contractors, \
             consultants, subsidiaries, or affiliates, so the covered population may be far \
             narrower than the document implies.",
            "Name the covered population explicitly (employees, contractors, subsidiaries, \
             agents) or define it by reference.",
        ));
    }
    out
}

/// Class 9: load-bearing terms used in the document but absent from the
/// defined-term index. Anchored to the first section using the term.
fn undefined_term_pass(doc: &PolicyDoc) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let full = doc.normalized_text().to_ascii_lowercase();
    for term in LOAD_BEARING_TERMS {
        if !full.contains(term) {
            continue;
        }
        let defined = doc
            .defined_terms
            .keys()
            .any(|k| k.to_ascii_lowercase() == *term);
        if defined {
            continue;
        }
        let anchored: Option<(&Section, &str)> = doc.sections.iter().find_map(|section| {
            let sentences = split_sentences(&section.text);
            let hit = sentences
                .iter()
                .find(|s| s.to_ascii_lowercase().contains(term))
                .copied();
            hit.map(|s| (section, s))
        });
        if let Some((section, sentence)) = anchored {
            out.push(signal(
                DefectClass::UndefinedTerm,
                Severity::Medium,
                &section.id,
                sentence,
                &format!(
                    "The term `{term}` carries an enforcement decision but is never defined in \
                     the document, so the outcome becomes a pure judgment call."
                ),
                &format!(
                    "Define `{term}` in the definitions section with objective criteria, or \
                     reference the governing definition."
                ),
            ));
        }
    }
    out
}

/// Run every single-document static pass over `doc`. Cross-document
/// conflict detection (class 8) needs a corpus and lives in the LLM
/// passes, not here.
#[must_use]
pub fn run_static_passes(doc: &PolicyDoc) -> Vec<Finding> {
    let mut findings: Vec<Finding> = Vec::new();
    for section in &doc.sections {
        let sentences = split_sentences(&section.text);
        findings.extend(vague_pass(section, &sentences));
        findings.extend(threshold_pass(section, &sentences));
        findings.extend(exception_pass(section, &sentences));
        findings.extend(discretionary_duty_pass(section, &sentences));
        findings.extend(quadruple_pass(section, &sentences));
        findings.extend(scope_pass(section, &sentences, doc));
    }
    findings.extend(undefined_term_pass(doc));
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_on_punctuation_followed_by_whitespace() {
        let s = split_sentences("Alpha is required. Beta must wait! Gamma?");
        assert_eq!(s.len(), 3);
        assert_eq!(s.first().copied(), Some("Alpha is required."));
        assert_eq!(s.get(2).copied(), Some("Gamma?"));
    }

    #[test]
    fn keeps_final_sentence_without_trailing_punctuation() {
        let s = split_sentences("One. Two");
        assert_eq!(s.len(), 2);
        assert_eq!(s.get(1).copied(), Some("Two"));
    }

    #[test]
    fn tags_modality_by_priority() {
        assert_eq!(
            tag_modality("The company must respond."),
            Modality::Obligation
        );
        assert_eq!(
            tag_modality("Managers should review."),
            Modality::Recommendation
        );
        assert_eq!(
            tag_modality("Staff may request leave."),
            Modality::Permission
        );
        assert_eq!(
            tag_modality("The policy was adopted."),
            Modality::Declarative
        );
        // obligation outranks permission when both appear
        assert_eq!(
            tag_modality("You may be required to report."),
            Modality::Obligation
        );
    }

    #[test]
    fn static_findings_are_grounded_on_synthetic_section() {
        let doc = PolicyDoc {
            source: crate::policydoc::Source::Public,
            doc_type: crate::policydoc::DocType::HrPolicy,
            version_history: Vec::new(),
            sections: vec![Section {
                id: String::from("s1"),
                heading: String::from("Scope"),
                text: String::from(
                    "This policy applies to all employees. Managers must act promptly.",
                ),
                normative_sentences: Vec::new(),
            }],
            defined_terms: alloc::collections::BTreeMap::new(),
            cross_refs: Vec::new(),
            metadata: crate::policydoc::PolicyMetadata::default(),
            outbound_links: Vec::new(),
        };
        let findings = run_static_passes(&doc);
        assert!(
            !findings.is_empty(),
            "synthetic section must produce findings"
        );
        let report = crate::finding::gate(&doc, findings);
        assert!(
            report.rejected.is_empty(),
            "static findings must be grounded by construction"
        );
    }
}
