//! Shared record types for version stamps. `policylens_core::VersionRecord`
//! is the canonical shape; `VersionStamp` is the assembled candidate
//! before it lands in a `PolicyDoc`.

/// Candidate version record (same fields as
/// `policylens_core::VersionRecord`, constructed by the fetch stage).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionStamp {
    /// RFC-3339 retrieval timestamp of this revision.
    pub retrieved_at: String,
    /// Content hash (sha256 of the fetched bytes, or a `wayback:`-tagged
    /// archive digest for historical rows).
    pub content_hash: String,
    /// Origin the revision was fetched from.
    pub origin_url: String,
}
