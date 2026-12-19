//! REQ-D-002 and REQ-D-003: static passes run deterministically and
//! every static finding survives the grounding gate; the fixture
//! exercises eight of the nine defect classes (class 8 is corpus-level).
#![allow(clippy::expect_used)]

use std::collections::BTreeMap;

use policylens_core::{
    gate, run_static_passes, DefectClass, DocType, PolicyDoc, PolicyMetadata, Section, Source,
    VersionRecord,
};

const FIXTURE: &str = include_str!("fixtures/fixture_conduct.json");

fn fixture_doc() -> PolicyDoc {
    serde_json::from_str(FIXTURE).expect("fixture must parse")
}

fn synthetic_doc() -> PolicyDoc {
    let mut defined_terms = BTreeMap::new();
    defined_terms.insert(String::from("Harassment"), String::from("s3"));
    PolicyDoc {
        source: Source::Public,
        doc_type: DocType::CodeOfConduct,
        version_history: vec![VersionRecord {
            retrieved_at: String::from("2026-12-18T00:00:00Z"),
            content_hash: String::from("sha256:fixture-conduct-v1"),
            origin_url: String::from("https://example.com/conduct"),
        }],
        sections: vec![
            Section {
                id: String::from("s1"),
                heading: String::from("Scope and Reporting"),
                text: String::from(
                    "This policy applies to all employees. Managers may provide annual \
                     training. Reports must be handled promptly.",
                ),
                normative_sentences: Vec::new(),
            },
            Section {
                id: String::from("s2"),
                heading: String::from("Violations"),
                text: String::from(
                    "The Chief Compliance Officer may waive violations at their sole \
                     discretion. Exceptions may be granted in exceptional circumstances. \
                     Failure to comply within 3 business days may result in review.",
                ),
                normative_sentences: Vec::new(),
            },
            Section {
                id: String::from("s3"),
                heading: String::from("Definitions"),
                text: String::from(
                    "For the purposes of this policy, terms have the meanings given in the \
                     employee handbook.",
                ),
                normative_sentences: Vec::new(),
            },
        ],
        defined_terms,
        cross_refs: vec![String::from("s1")],
        metadata: PolicyMetadata::default(),
        outbound_links: Vec::new(),
    }
}

#[test]
fn fixture_exercises_expected_classes() {
    let doc = fixture_doc();
    let findings = run_static_passes(&doc);
    let classes: Vec<DefectClass> = findings.iter().map(|f| f.class).collect();
    for expected in [
        DefectClass::ScopeCarveOut,
        DefectClass::DiscretionaryObligation,
        DefectClass::VagueTrigger,
        DefectClass::CircularEnforcement,
        DefectClass::ExceptionWithoutCriteria,
        DefectClass::ThresholdGaming,
        DefectClass::UndefinedTerm,
    ] {
        assert!(
            classes.contains(&expected),
            "expected class {} in findings",
            expected.slug()
        );
    }
    assert!(
        !classes.contains(&DefectClass::CrossDocConflict),
        "class 8 is corpus-level and never emitted by single-document passes"
    );
}

#[test]
fn every_static_finding_survives_the_gate() {
    let doc = fixture_doc();
    let findings = run_static_passes(&doc);
    assert!(findings.len() >= 7, "fixture must produce a real workload");
    let report = gate(&doc, findings);
    assert!(
        report.rejected.is_empty(),
        "static findings are grounded by construction; rejected: {:?}",
        report.rejected
    );
}

#[test]
fn circular_enforcement_outranks_other_static_findings() {
    let doc = fixture_doc();
    let findings = run_static_passes(&doc);
    let circular = findings
        .iter()
        .filter(|f| f.class == DefectClass::CircularEnforcement)
        .count();
    assert_eq!(
        circular, 1,
        "the waiver sentence yields exactly one circular finding"
    );
    let max_severity = findings.iter().map(|f| f.severity).max();
    assert_eq!(
        Some(policylens_core::Severity::High),
        max_severity,
        "circular enforcement is the only High signal in the fixture"
    );
}

#[test]
fn passes_are_deterministic() {
    let doc = fixture_doc();
    let a = run_static_passes(&doc);
    let b = run_static_passes(&doc);
    assert_eq!(a, b, "static passes must be reproducible (REQ-D-003)");
}

#[test]
fn synthetic_doc_matches_fixture_semantics() {
    // The inline builder and the JSON fixture must agree, so fixture
    // drift cannot hide semantic changes.
    let inline = synthetic_doc();
    let from_json = fixture_doc();
    assert_eq!(inline, from_json, "inline builder must equal the fixture");
}
