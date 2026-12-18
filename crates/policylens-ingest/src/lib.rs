//! Ingestion adapters: public scrape path and internal export path
//! (ADR-0008). Both paths emit canonical `PolicyDoc` values and nothing
//! else; adapters implement no analysis logic (ADR-0001).
//!
//! Build order step 3 per ARCHITECTURE.md: public path composes
//! `fetchkit` (HTTP), the `mcp-fetch-kit` extraction pattern
//! (HTML-to-text), `suture-driver-pdf` (PDF text), and the Wayback CDX
//! API (version history); internal path normalizes authorized exports
//! from an inbox directory. The strict JSON entry point below is the
//! adapter boundary every export must pass through; the fetch and
//! PDF legs are not implemented yet.

use policylens_core::PolicyDoc;

/// Parse one raw `PolicyDoc` JSON document (an internal export or a
/// stored fixture). This is the strict boundary for all export input:
/// unknown fields fail, maps normalize to `BTreeMap` order, and no
/// best-effort recovery happens (REQ-D-001).
///
/// # Errors
///
/// Returns the `serde_json::Error` when the payload is not a valid
/// `PolicyDoc`; callers surface it loudly (ADR-0005: state loss is
/// never silent).
pub fn parse_policydoc_json(raw: &str) -> Result<PolicyDoc, serde_json::Error> {
    serde_json::from_str(raw)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    #[test]
    fn valid_export_parses() {
        let raw = r#"{
            "source": "internal",
            "doc_type": "hr_policy",
            "version_history": [],
            "sections": [
                {"id": "s1", "heading": "Leave", "text": "Leave must be requested in writing.", "normative_sentences": []}
            ],
            "defined_terms": {"Leave": "s1"},
            "cross_refs": [],
            "metadata": {"owner": "hr-team", "approved_at": "2026-01-01", "review_cycle": "annual"}
        }"#;
        let doc = parse_policydoc_json(raw).expect("valid export must parse");
        assert_eq!(doc.sections.len(), 1);
        assert_eq!(doc.metadata.owner.as_deref(), Some("hr-team"));
    }

    #[test]
    fn invalid_export_fails_loudly() {
        let err =
            parse_policydoc_json("{\"not\": \"a policydoc\"}").expect_err("wrong shape must fail");
        assert!(
            err.to_string().contains("missing field"),
            "serde must name the missing field loudly: {err}"
        );
    }
}
