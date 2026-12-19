//! Defined-term extraction: builds the `defined_terms` index from
//! glossary patterns in extracted text. The index feeds class 9
//! (undefined load-bearing terms); an empty index makes every
//! load-bearing term fire, which is why this extractor exists
//! (ADR-0011 Phase 0 item 4). Conservative by design: only clean
//! `"Term" means ...` / `Term means ...` / `Term is defined as` /
//! `Term shall mean` patterns with plausible term shapes are accepted.

use std::collections::BTreeMap;
use std::string::ToString;
use std::vec::Vec;

use policylens_core::{split_sentences, Section};

/// Words that never form a defined term.
const STOP_WORDS: &[&str] = &[
    "the",
    "this",
    "that",
    "these",
    "those",
    "a",
    "an",
    "and",
    "or",
    "of",
    "for",
    "to",
    "in",
    "we",
    "you",
    "it",
    "its",
    "company",
    "policy",
    "terms",
    "term",
    "definition",
    "definitions",
    "handbook",
    "employee",
    "employees",
    "is",
    "are",
    "was",
    "were",
    "mean",
    "means",
    "well",
];

const MARKERS: &[&str] = &[" means ", " is defined as ", " refers to ", " shall mean "];

/// Extract defined terms from section text: term (lowercased) to the
/// first section id that defines it. Duplicate terms keep their first
/// definition site.
#[must_use]
pub fn extract_defined_terms(sections: &[Section]) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for section in sections {
        for sentence in split_sentences(&section.text) {
            if let Some(term) = defined_term_in(sentence) {
                let key = term.to_ascii_lowercase();
                out.entry(key).or_insert_with(|| section.id.clone());
            }
        }
    }
    out
}

/// Extract the term from one sentence, if it matches a definition
/// pattern.
fn defined_term_in(sentence: &str) -> Option<String> {
    let marker_pos = MARKERS.iter().filter_map(|m| sentence.find(m)).min()?;
    let before = sentence.get(0..marker_pos)?.trim();
    // strip an opening quote if the term was quoted
    let before = before
        .strip_prefix('"')
        .or_else(|| before.strip_prefix('\u{201c}'))
        .unwrap_or(before);
    let words: Vec<&str> = before.split_whitespace().collect();
    if words.is_empty() || words.len() > 4 {
        return None;
    }
    let cleaned: Vec<&str> = words
        .iter()
        .map(|w| w.trim_matches(|c: char| !c.is_ascii_alphabetic()))
        .collect();
    for word in &cleaned {
        if word.is_empty() {
            return None;
        }
        if STOP_WORDS.contains(&word.to_ascii_lowercase().as_str()) {
            return None;
        }
        if !word.chars().all(|c| c.is_ascii_alphabetic() || c == '-') {
            return None;
        }
    }
    let term = cleaned.join(" ");
    if term.len() < 2 || term.len() > 48 {
        return None;
    }
    Some(term)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;
    use std::vec;

    fn section(id: &str, text: &str) -> Section {
        Section {
            id: String::from(id),
            heading: String::from("H"),
            text: String::from(text),
            normative_sentences: Vec::new(),
        }
    }

    #[test]
    fn quoted_and_unquoted_terms() {
        let sections = vec![
            section(
                "s3",
                "\"Annual leave\" means paid leave accrued per year of service. \
                 Business days means Monday to Friday, excluding public holidays.",
            ),
            section(
                "s4",
                "\"Chief Compliance Officer\" is defined as the individual appointed by the board.",
            ),
        ];
        let terms = extract_defined_terms(&sections);
        assert!(
            terms.contains_key("annual leave"),
            "terms extracted: {terms:?}"
        );
        assert_eq!(terms.get("annual leave").map(String::as_str), Some("s3"));
        assert!(terms.contains_key("business days"));
        assert!(terms.contains_key("chief compliance officer"));
        assert_eq!(terms.len(), 3);
    }

    #[test]
    fn stop_words_and_poor_shapes_rejected() {
        let sections = vec![section(
            "s1",
            "The company means well. We means the employer. \
             A means of transport is provided.",
        )];
        assert!(extract_defined_terms(&sections).is_empty());
    }

    #[test]
    fn first_definition_site_wins() {
        let sections = vec![
            section("s1", "\"Leave\" means absence from work."),
            section("s2", "\"Leave\" means any approved absence."),
        ];
        let terms = extract_defined_terms(&sections);
        assert_eq!(terms.get("leave").map(String::as_str), Some("s1"));
    }
}
