//! estate.data v1 envelope persistence (ADR-0005).
//!
//! The estate data standard mandates the envelope for every JSON file
//! written as durable runtime state: `fmt`, `ver`, `kind`,
//! `updated_at`, `data`; atomic writes (tmp plus rename); loaders
//! validate kind and version and fail loudly on corrupt or unknown
//! payloads. `clawdius-core` `datafmt` is the estate reference
//! implementation but is not published to crates.io, so the envelope
//! format is implemented here per spec (ADR-0007 records the
//! deviation); files are format-identical.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use policylens_core::{GoldenRecord, PolicyDoc};

/// Envelope format tag, fixed by the estate data standard.
pub const ENVELOPE_FMT: &str = "estate.data";
/// Envelope payload kind for canonical policy documents.
pub const POLICYDOC_KIND: &str = "policylens.policydoc";
/// Envelope payload kind for golden-set records (ADR-0010, ADR-0011).
pub const GOLDEN_KIND: &str = "policylens.golden";
/// Payload schema version. Bump on breaking `PolicyDoc` changes.
pub const POLICYDOC_VER: u32 = 1;
/// Payload schema version for golden records.
pub const GOLDEN_VER: u32 = 1;

/// The estate.data v1 envelope wrapping a payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envelope<T> {
    /// Fixed format tag: `estate.data`.
    pub fmt: String,
    /// Payload schema version.
    pub ver: u32,
    /// Namespaced kind identifier; loaders validate it.
    pub kind: String,
    /// RFC-3339 write timestamp.
    pub updated_at: String,
    /// The wrapped payload.
    pub data: T,
}

/// Why a stored envelope was rejected. All variants are loud: state
/// loss is never silent (ADR-0005).
#[derive(Debug, Clone, PartialEq, Error)]
pub enum EnvelopeError {
    /// The file is not valid JSON at all.
    #[error("corrupt envelope: not valid JSON")]
    Corrupt,
    /// The `fmt` tag is missing or wrong; this file must never be
    /// loaded as an envelope.
    #[error("wrong format tag: expected `estate.data`, got `{found}`")]
    WrongFormat {
        /// The `fmt` value that was found.
        found: String,
    },
    /// The kind belongs to another consumer.
    #[error("wrong kind: expected `{expected}`, got `{found}`")]
    WrongKind {
        /// The kind this loader expects.
        expected: String,
        /// The kind that was found.
        found: String,
    },
    /// The payload version is newer than this loader knows.
    #[error("payload version {found} is newer than supported version {supported}")]
    NewerVersion {
        /// The version found in the file.
        found: u32,
        /// The highest version this loader supports.
        supported: u32,
    },
    /// The version is missing or malformed.
    #[error("missing or malformed payload version")]
    BadVersion,
    /// The envelope parsed but the payload does not deserialize into
    /// the expected shape.
    #[error("payload does not deserialize into the expected shape")]
    BadPayload,
}

/// Wrap a payload into a validated envelope.
#[must_use]
pub fn wrap(kind: &str, ver: u32, updated_at: &str, data: &PolicyDoc) -> Envelope<PolicyDoc> {
    Envelope {
        fmt: String::from(ENVELOPE_FMT),
        ver,
        kind: String::from(kind),
        updated_at: String::from(updated_at),
        data: data.clone(),
    }
}

/// Atomically write a `PolicyDoc` envelope (tmp file plus rename, per
/// the estate data standard).
///
/// # Errors
///
/// Returns `std::io::Error` on write or rename failure.
pub fn write_policydoc(path: &str, updated_at: &str, doc: &PolicyDoc) -> std::io::Result<()> {
    let envelope = wrap(POLICYDOC_KIND, POLICYDOC_VER, updated_at, doc);
    let body = serde_json::to_string_pretty(&envelope).map_err(std::io::Error::other)?;
    let tmp = format!("{path}.tmp");
    std::fs::write(&tmp, body.as_bytes())?;
    std::fs::rename(&tmp, path)
}

/// Load and fully validate a `PolicyDoc` envelope: format tag, kind,
/// version (reject newer), then payload shape. Every failure is loud.
///
/// # Errors
///
/// Returns `EnvelopeError` per variant on any validation failure.
pub fn load_policydoc(raw: &str) -> Result<PolicyDoc, EnvelopeError> {
    load_typed(raw, POLICYDOC_KIND, POLICYDOC_VER)
}

/// Load and fully validate a golden-record envelope (ADR-0010).
///
/// # Errors
///
/// Returns `EnvelopeError` per variant on any validation failure.
pub fn load_golden(raw: &str) -> Result<GoldenRecord, EnvelopeError> {
    load_typed(raw, GOLDEN_KIND, GOLDEN_VER)
}

/// Atomically write a golden-record envelope.
///
/// # Errors
///
/// Returns `std::io::Error` on write or rename failure.
pub fn write_golden(path: &str, updated_at: &str, record: &GoldenRecord) -> std::io::Result<()> {
    let envelope = Envelope {
        fmt: String::from(ENVELOPE_FMT),
        ver: GOLDEN_VER,
        kind: String::from(GOLDEN_KIND),
        updated_at: String::from(updated_at),
        data: record.clone(),
    };
    let body = serde_json::to_string_pretty(&envelope).map_err(std::io::Error::other)?;
    let tmp = format!("{path}.tmp");
    std::fs::write(&tmp, body.as_bytes())?;
    std::fs::rename(&tmp, path)
}

/// Generic envelope load: format tag, kind, version, then payload shape.
fn load_typed<T: serde::de::DeserializeOwned>(
    raw: &str,
    expected_kind: &str,
    supported_ver: u32,
) -> Result<T, EnvelopeError> {
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|_| EnvelopeError::Corrupt)?;
    let fmt = value
        .get("fmt")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if fmt != ENVELOPE_FMT {
        return Err(EnvelopeError::WrongFormat {
            found: String::from(fmt),
        });
    }
    let kind = value
        .get("kind")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if kind != expected_kind {
        return Err(EnvelopeError::WrongKind {
            expected: String::from(expected_kind),
            found: String::from(kind),
        });
    }
    let ver = value
        .get("ver")
        .and_then(serde_json::Value::as_u64)
        .ok_or(EnvelopeError::BadVersion)?;
    let ver = u32::try_from(ver).map_err(|_| EnvelopeError::BadVersion)?;
    if ver > supported_ver {
        return Err(EnvelopeError::NewerVersion {
            found: ver,
            supported: supported_ver,
        });
    }
    let payload = value.get("data").ok_or(EnvelopeError::BadPayload)?;
    serde_json::from_value(payload.clone()).map_err(|_| EnvelopeError::BadPayload)
}

/// List envelope files in a directory (`.json` suffix), sorted, for
/// corpus scans. Non-JSON files are ignored.
#[must_use]
pub fn corpus_files(dir: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().is_some_and(|e| e == "json") {
                if let Some(s) = p.to_str() {
                    out.push(String::from(s));
                }
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use std::collections::BTreeMap;
    use std::vec;

    fn sample() -> PolicyDoc {
        serde_json::from_str(
            r#"{
            "source": "public",
            "doc_type": "hr_policy",
            "version_history": [],
            "sections": [{"id": "s1", "heading": "H", "text": "Text.", "normative_sentences": []}],
            "defined_terms": {},
            "cross_refs": [],
            "metadata": {"owner": null, "approved_at": null, "review_cycle": null}
        }"#,
        )
        .expect("sample must parse")
    }

    #[test]
    fn write_then_load_round_trips() {
        let dir = std::env::temp_dir().join("policylens-envelope-test");
        std::fs::create_dir_all(&dir).expect("temp dir must create");
        let path = dir.join("doc.json");
        let path_str = path.to_string_lossy().to_string();
        write_policydoc(&path_str, "2026-12-18T00:00:00Z", &sample()).expect("write must succeed");
        let body = std::fs::read_to_string(&path).expect("file must read");
        let doc = load_policydoc(&body).expect("load must validate");
        assert_eq!(doc, sample());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn corrupt_file_is_loud() {
        assert_eq!(
            load_policydoc("not json at all"),
            Err(EnvelopeError::Corrupt)
        );
    }

    #[test]
    fn wrong_kind_is_loud() {
        let env = serde_json::json!({
            "fmt": "estate.data", "ver": 1, "kind": "other.crate.kind",
            "updated_at": "2026-12-18T00:00:00Z", "data": {}
        });
        assert!(matches!(
            load_policydoc(&env.to_string()),
            Err(EnvelopeError::WrongKind { .. })
        ));
    }

    #[test]
    fn newer_version_is_rejected() {
        let env = serde_json::json!({
            "fmt": "estate.data", "ver": 99, "kind": "policylens.policydoc",
            "updated_at": "2026-12-18T00:00:00Z", "data": {}
        });
        assert_eq!(
            load_policydoc(&env.to_string()),
            Err(EnvelopeError::NewerVersion {
                found: 99,
                supported: POLICYDOC_VER
            })
        );
    }

    #[test]
    fn bare_payload_is_wrong_format() {
        let bare = serde_json::json!({"source": "public"});
        assert!(matches!(
            load_policydoc(&bare.to_string()),
            Err(EnvelopeError::WrongFormat { .. })
        ));
    }

    #[test]
    fn golden_envelope_round_trips() {
        use policylens_core::{DefectClass, Finding, GoldenFinding, GoldenRecord, Severity};
        let record = GoldenRecord {
            doc: String::from("doc"),
            doc_type: policylens_core::DocType::HrPolicy,
            findings: vec![GoldenFinding {
                class: DefectClass::VagueTrigger,
                quote: String::from("promptly"),
                anchor: String::from("s1"),
                severity: Severity::Low,
                verdict: policylens_core::Verdict::Unverified,
                note: String::from("seeded"),
            }],
        };
        let dir = std::env::temp_dir().join("policylens-golden-test");
        std::fs::create_dir_all(&dir).expect("temp dir must create");
        let path = dir.join("doc.golden.json");
        let path_str = path.to_string_lossy().to_string();
        write_golden(&path_str, "2026-12-19T00:00:00Z", &record)
            .expect("golden write must succeed");
        let body = std::fs::read_to_string(&path).expect("file must read");
        assert!(
            load_policydoc(&body).is_err(),
            "golden envelope is not a policydoc"
        );
        let back = load_golden(&body).expect("golden load must validate");
        assert_eq!(back, record);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn corpus_files_lists_json_sorted() {
        let dir = std::env::temp_dir().join("policylens-corpus-list-test");
        std::fs::create_dir_all(&dir).expect("temp dir must create");
        for name in ["b.json", "a.json", "notes.txt"] {
            std::fs::write(dir.join(name), b"{}").expect("write must succeed");
        }
        let files = corpus_files(dir.to_string_lossy().as_ref());
        assert_eq!(
            files,
            vec![
                dir.join("a.json").to_string_lossy().to_string(),
                dir.join("b.json").to_string_lossy().to_string()
            ]
        );
        for name in ["b.json", "a.json", "notes.txt"] {
            std::fs::remove_file(dir.join(name)).ok();
        }
        let _ = BTreeMap::<String, String>::new();
    }
}
