//! REQ-D-001: the canonical schema round-trips through JSON, and
//! serialization is deterministic (equal state, equal bytes).
#![allow(clippy::expect_used)]

use policylens_core::PolicyDoc;

const FIXTURE: &str = include_str!("fixtures/fixture_conduct.json");

#[test]
fn fixture_parses_and_round_trips() {
    let doc: PolicyDoc = serde_json::from_str(FIXTURE).expect("fixture must parse; REQ-D-001");
    let first = serde_json::to_string(&doc).expect("serialization must succeed");
    let second: PolicyDoc = serde_json::from_str(&first).expect("re-parse must succeed");
    assert_eq!(doc, second);
}

#[test]
fn serialization_is_deterministic() {
    let doc: PolicyDoc = serde_json::from_str(FIXTURE).expect("fixture must parse");
    let a = serde_json::to_string(&doc).expect("serialization must succeed");
    let b = serde_json::to_string(&doc).expect("serialization must succeed");
    assert_eq!(
        a, b,
        "maps are BTreeMap-ordered: equal state equals equal bytes"
    );
}
