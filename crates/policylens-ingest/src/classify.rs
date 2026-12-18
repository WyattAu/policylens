//! Stage-0 document-type classification (ADR-0008): defect priors
//! differ per type, so classification runs before analysis. Keyword
//! priors over the extracted title and body text; ties resolve in
//! enum order; no evidence resolves to `Other` loudly.

use policylens_core::DocType;

/// Keyword priors per document type, evaluated over lowercased text.
const PRIVACY: &[&str] = &[
    "privacy",
    "personal data",
    "data protection",
    "cookie",
    "gdpr",
];
const CONDUCT: &[&str] = &[
    "code of conduct",
    "conduct",
    "ethics",
    "ethical",
    "integrity",
];
const GOVERNANCE: &[&str] = &[
    "governance",
    "charter",
    "board of directors",
    "board resolution",
    "committee charter",
];
const AUP: &[&str] = &[
    "acceptable use",
    "usage policy",
    "acceptable-use",
    "computer use",
];
const HR: &[&str] = &[
    "leave",
    "grievance",
    "disciplinary",
    "employee handbook",
    "employment",
    "working hours",
    "holiday entitlement",
    "sick pay",
];

fn score(text: &str, keywords: &[&str]) -> usize {
    keywords.iter().filter(|k| text.contains(*k)).count()
}

/// Classify a document from its title plus full text.
#[must_use]
pub fn classify(title: &str, body: &str) -> DocType {
    let combined = format!("{title} {body}").to_ascii_lowercase();
    let scores: [(DocType, usize); 5] = [
        (DocType::PrivacyNotice, score(&combined, PRIVACY)),
        (DocType::CodeOfConduct, score(&combined, CONDUCT)),
        (DocType::GovernanceCharter, score(&combined, GOVERNANCE)),
        (DocType::AcceptableUse, score(&combined, AUP)),
        (DocType::HrPolicy, score(&combined, HR)),
    ];
    let best = scores
        .iter()
        .max_by_key(|(_, s)| *s)
        .copied()
        .unwrap_or((DocType::Other, 0));
    if best.1 == 0 {
        DocType::Other
    } else {
        best.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_by_dominant_evidence() {
        assert_eq!(
            classify(
                "Privacy Policy",
                "We process personal data and use cookies."
            ),
            DocType::PrivacyNotice
        );
        assert_eq!(
            classify(
                "Code of Conduct",
                "Ethics and integrity are expected of every employee."
            ),
            DocType::CodeOfConduct
        );
        assert_eq!(
            classify(
                "Audit Committee Charter",
                "The board of directors delegates to the committee."
            ),
            DocType::GovernanceCharter
        );
        assert_eq!(
            classify(
                "Leave Policy",
                "Holiday entitlement and sick pay rules apply."
            ),
            DocType::HrPolicy
        );
        assert_eq!(
            classify(
                "Acceptable Use",
                "This acceptable use policy governs computer use."
            ),
            DocType::AcceptableUse
        );
    }

    #[test]
    fn no_evidence_is_other() {
        assert_eq!(classify("", "plain text only"), DocType::Other);
    }
}
