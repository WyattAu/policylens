//! Ingestion adapters: public scrape path and internal export path
//! (ADR-0008). Both paths emit canonical `PolicyDoc` values and nothing
//! else; adapters implement no analysis logic (ADR-0001).
//!
//! The public path composes the estate fetch surface (`fetch-kit`: HTTP
//! with retry and declared user-agent), the `mcp-fetch-kit` extraction
//! pattern (HTML-to-text), `pdf-extract` (PDF text layers; estate
//! precedent in clawdius/ironclad), and the Wayback CDX API (version
//! history, gathered at ingest time or not at all). The internal path
//! normalizes authorized exports: the strict JSON entry point is the
//! adapter boundary every export must pass through.
//!
//! Known gaps stay loud (ADR-0008): scanned PDFs surface as
//! `IngestError::Unanalyzable`, never silently skipped (REQ-D-004).

pub mod classify;
pub mod envelope;
pub mod extract;
pub mod fetch;
pub mod policydoc_record;
pub mod terms;

use fetch::{Fetcher, IngestError};
use policydoc_record::VersionStamp;

use policylens_core::{PolicyDoc, VersionRecord};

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

/// Hex-encode a SHA-256 digest (no hex crate; 64 chars).
fn hex_digest(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// SHA-256 of the fetched bytes, labeled for the version record.
fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("sha256:{}", hex_digest(&hasher.finalize()))
}

/// True when the fetched bytes look like a PDF.
#[must_use]
pub fn is_probable_pdf(url: &str, bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF") || url.to_ascii_lowercase().ends_with(".pdf")
}

/// Derive a corpus-file slug from the URL: host without `www.` plus
/// path segments, lowercased, `-`-separated, capped at 80 chars.
#[must_use]
pub fn slugify(url: &str) -> String {
    let without_scheme = url
        .find("://")
        .and_then(|p| url.get(p + 3..))
        .unwrap_or(url);
    let (host, path) = match without_scheme.find('/') {
        Some(p) => (
            without_scheme.get(0..p).unwrap_or_default(),
            without_scheme.get(p..).unwrap_or_default(),
        ),
        None => (without_scheme, "/"),
    };
    let host = host.strip_prefix("www.").unwrap_or(host);
    let mut slug = format!("{host}{path}")
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        String::from("unnamed")
    } else {
        slug.chars().take(80).collect()
    }
}

/// Ingest one public policy URL into a canonical `PolicyDoc`
/// (ADR-0008): robots check, fetch, extract (HTML or PDF), loud
/// minimum-content gate, stage-0 classification, version history
/// (Wayback first and latest captures plus this fetch).
///
/// # Errors
///
/// Returns `IngestError::RobotsDisallowed` when robots.txt disallows
/// the URL, `IngestError::Unanalyzable` when extraction yields too
/// little text, `IngestError::Pdf` on PDF parse failure, and
/// `IngestError::Fetch` on transport failure. Wayback failures are
/// non-fatal: version history degrades to the fresh capture.
pub async fn ingest_url(
    fetcher: &Fetcher,
    url: &str,
    now_rfc3339: &str,
) -> Result<PolicyDoc, IngestError> {
    if fetcher.robots_disallows(url).await? {
        return Err(IngestError::RobotsDisallowed(String::from(url)));
    }
    let bytes = fetcher.get_bytes(url).await?;
    let extracted = if is_probable_pdf(url, &bytes) {
        crate::extract::extract_pdf(&bytes).map_err(IngestError::Pdf)?
    } else {
        let html = String::from_utf8_lossy(&bytes).into_owned();
        let first = crate::extract::extract_html(&html, url);
        if first.text_len >= 200 {
            first
        } else {
            // ADR-0014 fallback leg: JS-rendered pages trip the floor on
            // the plain fetch; render in headless chromium and
            // re-extract. Every fallback failure is a loud,
            // cause-carrying error, never a silent skip.
            let floor = |what: &str| IngestError::Unanalyzable {
                reason: format!(
                    "plain extraction {} chars from {url}, below the 200-char floor, and {what}",
                    first.text_len
                ),
            };
            let bin = fetch::resolve_chromium()
                .ok_or_else(|| floor("no chromium resolved for the render leg"))?;
            let dom = fetch::render_dom(&bin, url)
                .map_err(|e| floor(&format!("the chromium render failed: {e}")))?;
            let rendered = crate::extract::extract_html(&dom, url);
            if rendered.text_len < 200 {
                return Err(floor(&format!(
                    "the rendered extraction ({} chars) is also below the floor",
                    rendered.text_len
                )));
            }
            rendered
        }
    };
    if extracted.text_len < 200 {
        return Err(IngestError::Unanalyzable {
            reason: format!(
                "extracted {} chars from {url}; below the 200-char analysis floor",
                extracted.text_len
            ),
        });
    }
    let body_text: String = extracted
        .sections
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<&str>>()
        .join(" ");
    let doc_type = crate::classify::classify(&extracted.title, &body_text, url);
    let defined_terms = crate::terms::extract_defined_terms(&extracted.sections);
    let mut version_history: Vec<VersionRecord> = Vec::new();
    if let Ok(rows) = fetcher.wayback_rows(url).await {
        if let Some(first) = rows.first() {
            if let Some(stamp) = fetch::stamp_from_row(first) {
                version_history.push(stamp.into_record());
            }
        }
        if let Some(last) = rows.last() {
            let stamp = fetch::stamp_from_row(last);
            if let Some(rec) = stamp.map(policydoc_record::VersionStamp::into_record) {
                let last_hash = version_history
                    .last()
                    .map(|r| r.content_hash.clone())
                    .unwrap_or_default();
                if last_hash != rec.content_hash {
                    version_history.push(rec);
                }
            }
        }
    }
    version_history.push(
        VersionStamp {
            retrieved_at: String::from(now_rfc3339),
            content_hash: sha256_hex(&bytes),
            origin_url: String::from(url),
        }
        .into_record(),
    );
    Ok(PolicyDoc {
        source: policylens_core::Source::Public,
        doc_type,
        version_history,
        sections: extracted.sections,
        defined_terms,
        cross_refs: Vec::new(),
        metadata: policylens_core::PolicyMetadata::default(),
        outbound_links: extracted.links,
    })
}

/// Extraction-quality signal (ADR-0011 Phase 0 item 3): cheap heuristics
/// that separate healthy extractions from garbage ones without changing
/// the `PolicyDoc` schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QualitySignal {
    /// Total extracted text length.
    pub text_len: usize,
    /// Section count (heading structure survived extraction).
    pub sections: usize,
    /// Mean sentence length in chars, rounded; very short or very long
    /// means the text layer is broken or unstructured.
    pub avg_sentence_chars: usize,
}

/// Compute the quality signal for an ingested document.
#[must_use]
pub fn quality_signal(doc: &PolicyDoc) -> QualitySignal {
    let text_len: usize = doc.sections.iter().map(|s| s.text.len()).sum();
    let mut sentence_count: usize = 0;
    let mut sentence_chars: usize = 0;
    for section in &doc.sections {
        for sentence in policylens_core::split_sentences(&section.text) {
            sentence_count += 1;
            sentence_chars += sentence.len();
        }
    }
    let avg = sentence_chars.checked_div(sentence_count).unwrap_or(0);
    QualitySignal {
        text_len,
        sections: doc.sections.len(),
        avg_sentence_chars: avg,
    }
}

impl VersionStamp {
    /// Convert to the canonical record shape.
    #[must_use]
    pub fn into_record(self) -> VersionRecord {
        VersionRecord {
            retrieved_at: self.retrieved_at,
            content_hash: self.content_hash,
            origin_url: self.origin_url,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    #[test]
    fn pdf_detection() {
        assert!(is_probable_pdf("https://x.com/p.pdf", b"%PDF-1.4 junk"));
        assert!(is_probable_pdf("https://x.com/policy.PDF", b"whatever"));
        assert!(!is_probable_pdf("https://x.com/policy", b"<html>"));
    }

    #[test]
    fn slug_is_stable_and_clean() {
        assert_eq!(
            slugify("https://www.gov.uk/holiday-entitlement-rights"),
            String::from("gov.uk-holiday-entitlement-rights")
        );
        assert_eq!(
            slugify("https://example.com/a/b?x=1"),
            String::from("example.com-a-b-x-1")
        );
        assert_eq!(slugify("https://example.com/"), String::from("example.com"));
    }

    #[test]
    fn digest_is_hex_sha256() {
        let d = sha256_hex(b"abc");
        assert_eq!(d.len(), 71); // "sha256:" + 64 hex
        assert!(d.starts_with("sha256:"));
        assert!(d.chars().skip(7).all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn parse_policydoc_json_strict_boundary() {
        let valid = r#"{
            "source": "internal",
            "doc_type": "hr_policy",
            "version_history": [],
            "sections": [{"id": "s1", "heading": "H", "text": "T.", "normative_sentences": []}],
            "defined_terms": {},
            "cross_refs": [],
            "metadata": {"owner": "hr", "approved_at": null, "review_cycle": null}
        }"#;
        let doc = parse_policydoc_json(valid).expect("valid export must parse");
        assert_eq!(doc.metadata.owner.as_deref(), Some("hr"));
        assert!(
            parse_policydoc_json("nope").is_err(),
            "junk must fail loudly"
        );
    }

    #[test]
    fn old_envelopes_load_with_default_links() {
        // Pre-outbound_links envelopes (ver 1 without the field) must
        // load via the serde default (ADR-0002: additive fields need no
        // version bump).
        let old = r#"{
            "source": "public",
            "doc_type": "hr_policy",
            "version_history": [],
            "sections": [{"id": "s1", "heading": "H", "text": "T.", "normative_sentences": []}],
            "defined_terms": {},
            "cross_refs": [],
            "metadata": {"owner": null, "approved_at": null, "review_cycle": null}
        }"#;
        let doc = parse_policydoc_json(old).expect("old envelope must parse");
        assert!(
            doc.outbound_links.is_empty(),
            "additive field must default to empty"
        );
    }

    #[test]
    fn quality_signal_measures_documents() {
        let doc = PolicyDoc {
            source: policylens_core::Source::Public,
            doc_type: policylens_core::DocType::HrPolicy,
            version_history: Vec::new(),
            sections: vec![policylens_core::Section {
                id: String::from("s1"),
                heading: String::from("H"),
                text: String::from("One sentence here. Another sentence follows it promptly."),
                normative_sentences: Vec::new(),
            }],
            defined_terms: std::collections::BTreeMap::new(),
            cross_refs: Vec::new(),
            metadata: policylens_core::PolicyMetadata::default(),
            outbound_links: Vec::new(),
        };
        let q = quality_signal(&doc);
        let expected_len = doc.sections.first().map_or(0, |s| s.text.len());
        assert_eq!(q.sections, 1);
        assert_eq!(q.text_len, expected_len);
        assert!(q.avg_sentence_chars > 0);
    }
}
