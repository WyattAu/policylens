//! REQ-D-002: the quote-or-reject gate accepts exact matches modulo
//! whitespace and rejects everything else, never correcting.
#![allow(clippy::expect_used)]

use policylens_core::{
    gate, verify_quote, DefectClass, DocType, Finding, GateReport, GroundingError, PolicyDoc,
    PolicyMetadata, Section, Severity,
};

fn doc_with(text: &str) -> PolicyDoc {
    PolicyDoc {
        source: policylens_core::Source::Public,
        doc_type: DocType::CodeOfConduct,
        version_history: Vec::new(),
        sections: vec![Section {
            id: String::from("s1"),
            heading: String::from("Scope"),
            text: String::from(text),
            normative_sentences: Vec::new(),
        }],
        defined_terms: std::collections::BTreeMap::new(),
        cross_refs: Vec::new(),
        metadata: PolicyMetadata::default(),
        outbound_links: Vec::new(),
    }
}

fn finding_with(quote: &str, anchor: &str) -> Finding {
    Finding {
        class: DefectClass::VagueTrigger,
        quote: String::from(quote),
        anchor: String::from(anchor),
        severity: Severity::Low,
        counter_scenario: String::from("scenario"),
        redline_suggestion: String::from("redline"),
    }
}

#[test]
fn exact_quote_verifies() {
    let doc = doc_with("Reports must be handled promptly by the owner.");
    assert!(verify_quote(&doc, "Reports must be handled promptly", "s1").is_ok());
}

#[test]
fn whitespace_differences_still_verify() {
    let doc = doc_with("Reports   must\nbe handled\tpromptly.");
    assert!(verify_quote(&doc, "Reports must be handled promptly", "s1").is_ok());
    // and the reverse direction: quote spaced, text plain
    assert!(verify_quote(&doc, "Reports  must be handled  promptly", "s1").is_ok());
}

#[test]
fn paraphrase_is_rejected_not_corrected() {
    let doc = doc_with("Reports must be handled promptly.");
    let err = verify_quote(&doc, "Reports must be handled quickly", "s1")
        .expect_err("changed word must reject");
    assert_eq!(
        err,
        GroundingError::QuoteNotInAnchor {
            anchor: String::from("s1")
        }
    );
}

#[test]
fn unknown_anchor_is_rejected() {
    let doc = doc_with("Some text.");
    let err = verify_quote(&doc, "Some text", "s9").expect_err("unknown anchor must reject");
    assert!(matches!(err, GroundingError::SectionNotFound { .. }));
}

#[test]
fn gate_partitions_accepted_and_rejected() {
    let doc = doc_with("Reports must be handled promptly.");
    let findings = vec![
        finding_with("Reports must be handled promptly", "s1"),
        finding_with("Reports are handled swiftly", "s1"),
        finding_with("Anything", "s99"),
    ];
    let report: GateReport = gate(&doc, findings);
    assert_eq!(report.accepted.len(), 1);
    assert_eq!(report.rejected.len(), 2);
}

proptest::proptest! {
    #[test]
    fn whitespace_variant_never_rejects_verbatim(sentence in r"[a-z ]{5,80}") {
        let doc = doc_with(&sentence);
        let spaced = sentence.replace(' ', "\n");
        assert!(
            matches!(verify_quote(&doc, &spaced, "s1"), Ok(())),
            "whitespace-only variation of a verbatim quote must verify"
        );
    }
}
