//! Stage-0 document-type classification (ADR-0008): defect priors differ
//! per type, so classification runs before analysis. Reference-material
//! signals are checked FIRST (ADR-0016): a gov.uk page mentioning "code
//! of conduct" is guidance about the law, not a conduct code.

use policylens_core::DocType;

/// Known reference-portal URL fragments: pages on these portals
/// describe rules for a general audience and bind no party.
const REFERENCE_URL_MARKERS: &[&str] =
    &["gov.uk", "acas.org.uk", "hse.gov.uk", "legislation.gov.uk"];

/// Text markers of open-government publication (the OGL statement).
const REFERENCE_TEXT_MARKERS: &[&str] = &[
    "open government licence",
    "© crown copyright",
    "office for public sector information",
];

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

/// Classify a document from its URL, title, and full text. Reference
/// signals (ADR-0016) outrank genre priors.
#[must_use]
pub fn classify(title: &str, body: &str, url: &str) -> DocType {
    let url_lower = url.to_ascii_lowercase();
    let mut is_reference = REFERENCE_URL_MARKERS.iter().any(|m| url_lower.contains(m));
    if !is_reference {
        let combined = format!("{title} {body}").to_ascii_lowercase();
        is_reference = REFERENCE_TEXT_MARKERS.iter().any(|m| combined.contains(m));
    }
    if is_reference {
        return DocType::ReferenceMaterial;
    }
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
                "We process personal data and use cookies.",
                "https://x.com/privacy"
            ),
            DocType::PrivacyNotice
        );
        assert_eq!(
            classify(
                "Code of Conduct",
                "Ethics and integrity are expected of every employee.",
                "https://x.com/conduct"
            ),
            DocType::CodeOfConduct
        );
        assert_eq!(
            classify(
                "Audit Committee Charter",
                "The board of directors delegates to the committee.",
                "https://x.com/charter"
            ),
            DocType::GovernanceCharter
        );
        assert_eq!(
            classify(
                "Leave Policy",
                "Holiday entitlement and sick pay rules apply.",
                "https://x.com/leave"
            ),
            DocType::HrPolicy
        );
        assert_eq!(
            classify(
                "Acceptable Use",
                "This acceptable use policy governs computer use.",
                "https://x.com/aup"
            ),
            DocType::AcceptableUse
        );
    }

    #[test]
    fn no_evidence_is_other() {
        assert_eq!(
            classify("", "plain text only", "https://x.com/doc"),
            DocType::Other
        );
    }

    #[test]
    fn reference_portals_outrank_genre_keywords() {
        // a gov.uk page about codes of conduct is still reference material
        assert_eq!(
            classify(
                "Discipline and grievances at work",
                "The Acas code of practice sets out how employers should handle conduct.",
                "https://www.gov.uk/acas-code-of-practice"
            ),
            DocType::ReferenceMaterial
        );
        assert_eq!(
            classify("Any title", "any body", "https://www.gov.uk/anything"),
            DocType::ReferenceMaterial
        );
    }

    #[test]
    fn ogl_statement_marks_reference_even_off_portal() {
        assert_eq!(
            classify(
                "Some guidance",
                "This publication is licensed under the Open Government Licence.",
                "https://mirror.example.org/copy"
            ),
            DocType::ReferenceMaterial
        );
    }
}
