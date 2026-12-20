//! Canonical intermediate representation for policy documents.
//!
//! This is the single seam of the pipeline (ADR-0002): every ingestion
//! adapter emits a `PolicyDoc`, every downstream stage consumes one.
//! The shape mirrors the schema block in ADR-0002; breaking changes bump
//! the schema version recorded in the estate.data envelope at the
//! persistence layer.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

/// Where the document came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Published policy fetched from a public website (ADR-0008).
    Public,
    /// Authorized internal export (Confluence, `SharePoint`; ADR-0008).
    Internal,
}

/// Stage-0 document-type classification (ADR-0008): defect priors differ
/// per type, so classification runs before analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocType {
    /// Privacy notice / data-protection statement.
    PrivacyNotice,
    /// Employee or partner code of conduct.
    CodeOfConduct,
    /// Board or corporate governance charter.
    GovernanceCharter,
    /// Acceptable use / IT usage policy.
    AcceptableUse,
    /// HR policy: leave, grievance, disciplinary, and similar.
    HrPolicy,
    /// Reference material about rules (gov.uk statutory pages, guidance
    /// portals): describes rights and duties but binds no party. Routed
    /// to informational analysis per ADR-0016.
    ReferenceMaterial,
    /// Anything the classifier cannot place yet.
    Other,
}

/// Deontic modality of a sentence: the normative force of its phrasing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modality {
    /// Duty phrasing (must, shall, is required to).
    Obligation,
    /// Recommendation phrasing (should, is encouraged to).
    Recommendation,
    /// Permission or discretion phrasing (may, at its discretion).
    Permission,
    /// Background or declarative text.
    Declarative,
}

/// One historical revision of the document. History is gathered at
/// ingest time or not at all (ADR-0008); the content hash enables
/// quiet-weakening diffs across revisions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionRecord {
    /// RFC-3339 retrieval timestamp of this revision.
    pub retrieved_at: String,
    /// Content hash of the document text for this revision.
    pub content_hash: String,
    /// Origin the revision was fetched from.
    pub origin_url: String,
}

/// A sentence extracted from a section, with its tagged modality.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormativeSentence {
    /// Verbatim sentence text (an exact substring of the section text).
    pub text: String,
    /// Tagged deontic modality.
    pub modality: Modality,
}

/// One numbered section of the policy document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    /// Stable section identifier used as the finding anchor (e.g. `s4.2`).
    pub id: String,
    /// Section heading as written.
    pub heading: String,
    /// Verbatim section body text.
    pub text: String,
    /// Modality-tagged sentences; filled by the normalize stage.
    pub normative_sentences: Vec<NormativeSentence>,
}

/// Operator-side metadata. Present for internal documents only (ADR-0002):
/// this is what turns the missing-quadruple check from a guess into a
/// mechanical check.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PolicyMetadata {
    /// Named accountable owner, if the source records one.
    pub owner: Option<String>,
    /// Approval date, if the source records one.
    pub approved_at: Option<String>,
    /// Review cycle, if the source records one.
    pub review_cycle: Option<String>,
}

/// The canonical document representation (ADR-0002). Maps serialize as
/// `BTreeMap` so equal state produces equal bytes (estate data standard).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyDoc {
    /// Public or internal provenance.
    pub source: Source,
    /// Stage-0 classification.
    pub doc_type: DocType,
    /// All known revisions, oldest to newest.
    pub version_history: Vec<VersionRecord>,
    /// Ordered sections.
    pub sections: Vec<Section>,
    /// Defined terms: term to defining-section anchor. Serialized as a
    /// `BTreeMap` for deterministic output.
    #[serde(with = "btree_serde")]
    pub defined_terms: BTreeMap<String, String>,
    /// Resolved cross-references to other section anchors.
    pub cross_refs: Vec<String>,
    /// Internal-only operator metadata.
    pub metadata: PolicyMetadata,
    /// Outbound http(s) links captured from the source document, used by
    /// the diff runner to resolve content reorganization (moved to a
    /// linked sibling page). Additive field: old envelopes load with an
    /// empty default (no version bump per ADR-0002).
    #[serde(default)]
    pub outbound_links: Vec<String>,
}

impl PolicyDoc {
    /// Whitespace-normalized full text, in section order. Used for
    /// whole-document lookups (defined-term presence, corpus joins);
    /// quote verification always uses the cited section instead.
    #[must_use]
    pub fn normalized_text(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for section in &self.sections {
            parts.push(crate::finding::normalize_ws(&section.text));
        }
        parts.join(" ")
    }
}

/// Serde helper: accept any JSON map shape, serialize deterministically
/// as an ordered map so equal state equals equal bytes.
mod btree_serde {
    use alloc::collections::BTreeMap;
    use alloc::string::String;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// Serialize an ordered map as a JSON object.
    pub fn serialize<S: Serializer>(
        map: &BTreeMap<String, String>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        map.serialize(serializer)
    }

    /// Deserialize a JSON object into an ordered map (`BTreeMap` by
    /// construction, so key order is normalized on load).
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<String, String>, D::Error> {
        BTreeMap::deserialize(deserializer)
    }
}
