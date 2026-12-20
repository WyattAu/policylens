//! Redline report rendering (ADR-0001): ranked findings per policy, each
//! with quoted evidence, severity, counter-scenario, and suggested
//! redline; per-policy scorecard across the nine defect classes;
//! cross-corpus summary.
//!
//! Rendering is pure: callers supply a `PolicyDoc` and its gate-accepted
//! findings, and receive markdown. The corpus-reading CLI lives in
//! `policylens-ingest`'s bins (io-lanes: this crate stays lane 4).

use std::fmt::Write as _;

use policylens_core::{DefectClass, DocType, Finding, PolicyDoc, Severity};

/// Aggregate findings into a per-class scorecard in canonical class
/// order (ARCHITECTURE.md order, which is the derived `Ord` of
/// `DefectClass`). Classes with zero findings are omitted.
#[must_use]
pub fn scorecard(findings: &[Finding]) -> Vec<(DefectClass, usize)> {
    const ALL: [DefectClass; 9] = [
        DefectClass::DiscretionaryObligation,
        DefectClass::VagueTrigger,
        DefectClass::MissingQuadruple,
        DefectClass::ExceptionWithoutCriteria,
        DefectClass::ThresholdGaming,
        DefectClass::ScopeCarveOut,
        DefectClass::CircularEnforcement,
        DefectClass::CrossDocConflict,
        DefectClass::UndefinedTerm,
    ];
    let mut out: Vec<(DefectClass, usize)> = Vec::new();
    for class in ALL {
        let count = findings.iter().filter(|f| f.class == class).count();
        if count > 0 {
            out.push((class, count));
        }
    }
    out
}

/// One cross-corpus summary row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryRow {
    /// Corpus slug of the document.
    pub name: String,
    /// Stage-0 classification.
    pub doc_type: DocType,
    /// Section count.
    pub sections: usize,
    /// Accepted finding count.
    pub findings: usize,
    /// Highest severity present, if any findings exist.
    pub max_severity: Option<Severity>,
}

/// Render the cross-corpus summary table.
#[must_use]
pub fn render_summary(rows: &[SummaryRow]) -> String {
    let mut out = String::new();
    out.push_str("# policylens corpus summary\n\n");
    out.push_str("| Document | Type | Sections | Findings | Max severity |\n");
    out.push_str("|---|---|---|---|---|\n");
    for row in rows {
        let sev = row
            .max_severity
            .map_or_else(|| String::from("-"), |s| severity_label(s).to_string());
        let _ = writeln!(
            out,
            "| {} | {:?} | {} | {} | {} |",
            row.name, row.doc_type, row.sections, row.findings, sev
        );
    }
    let total: usize = rows.iter().map(|r| r.findings).sum();
    let _ = write!(out, "\n{total} findings across {} documents.\n", rows.len());
    out
}

/// Render one document's redline report: scorecard, then findings
/// ranked by severity descending (stable by anchor within a severity).
#[must_use]
pub fn render_report(doc: &PolicyDoc, doc_name: &str, findings: &[Finding]) -> String {
    let mut ranked: Vec<&Finding> = findings.iter().collect();
    ranked.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.anchor.cmp(&b.anchor))
    });

    let mut out = String::new();
    let title = doc
        .sections
        .first()
        .map_or_else(|| doc_name.to_string(), |s| s.heading.clone());
    let _ = write!(out, "# Redline report: {title}\n\n");
    let mode_note = if doc.doc_type == DocType::ReferenceMaterial {
        "reference (informational only; findings are not enforcement defects)"
    } else {
        "binding instrument"
    };
    let _ = write!(
        out,
        "- Document: `{doc_name}` ({:?})\n- Mode: {mode_note}\n- Sections: {}\n- Revisions on record: {}\n- Findings: {}\n\n",
        doc.doc_type,
        doc.sections.len(),
        doc.version_history.len(),
        findings.len()
    );

    let card = scorecard(findings);
    out.push_str("## Scorecard\n\n");
    if card.is_empty() {
        out.push_str("No defect-class evidence found by the deterministic passes.\n");
    } else {
        out.push_str("| Class | Count |\n|---|---|\n");
        for (class, count) in card {
            let _ = writeln!(out, "| {} ({}) | {count} |", class.title(), class.slug());
        }
    }

    out.push_str("\n## Findings (ranked by severity)\n\n");
    if ranked.is_empty() {
        out.push_str(
            "No findings. Statutory-style precision is expected for short reference pages.\n",
        );
        return out;
    }
    for finding in &ranked {
        let _ = write!(
            out,
            "### [{}] {} - `{}`\n\n",
            severity_label(finding.severity),
            finding.class.title(),
            finding.anchor
        );
        let _ = write!(out, "> {}\n\n", finding.quote.replace('\n', "\n> "));
        let _ = write!(
            out,
            "**Counter-scenario**: {}\n\n**Suggested redline**: {}\n\n",
            finding.counter_scenario, finding.redline_suggestion
        );
    }
    out
}

/// Short severity label for reports.
#[must_use]
pub fn severity_label(severity: Severity) -> &'static str {
    match severity {
        Severity::Low => "LOW",
        Severity::Medium => "MEDIUM",
        Severity::High => "HIGH",
        Severity::Critical => "CRITICAL",
    }
}

/// Render a cross-revision diff report (ADR-0008 quiet-weakening
/// detection): weakening signals first, then the full removed/added
/// sentence lists.
#[must_use]
pub fn render_diff(doc_name: &str, diff: &policylens_core::VersionDiff) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(out, "# Version diff: {doc_name}\n");
    let _ = writeln!(
        out,
        "- Removed sentences: {}\n- Added sentences: {}\n- Weakening signals: {}\n",
        diff.removed.len(),
        diff.added.len(),
        diff.weakening.len()
    );
    if diff.weakening.is_empty() {
        out.push_str("No weakening signals: no obligations or consequence language disappeared.\n");
        return out;
    }
    out.push_str("## Weakening signals\n\n");
    for finding in &diff.weakening {
        let _ = writeln!(
            out,
            "### [{}] {} - `{}`\n\n> {}\n\n**Counter-scenario**: {}\n\n**Suggested redline**: {}\n",
            severity_label(finding.severity),
            finding.class.title(),
            finding.anchor,
            finding.quote,
            finding.counter_scenario,
            finding.redline_suggestion
        );
    }
    let _ = writeln!(out, "## Removed sentences\n");
    for s in &diff.removed {
        let _ = writeln!(out, "> {s}\n");
    }
    let _ = writeln!(out, "## Added sentences\n");
    for s in &diff.added {
        let _ = writeln!(out, "> {s}\n");
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use std::collections::BTreeMap;

    fn finding(class: DefectClass, severity: Severity, anchor: &str, quote: &str) -> Finding {
        Finding {
            class,
            quote: String::from(quote),
            anchor: String::from(anchor),
            severity,
            counter_scenario: String::from("an employee games it"),
            redline_suggestion: String::from("define the term"),
        }
    }

    fn doc() -> PolicyDoc {
        PolicyDoc {
            source: policylens_core::Source::Public,
            doc_type: DocType::HrPolicy,
            version_history: Vec::new(),
            sections: vec![policylens_core::Section {
                id: String::from("s1"),
                heading: String::from("Scope"),
                text: String::from("Applies to all employees. Reports must be handled promptly."),
                normative_sentences: Vec::new(),
            }],
            defined_terms: BTreeMap::new(),
            cross_refs: Vec::new(),
            metadata: policylens_core::PolicyMetadata::default(),
            outbound_links: Vec::new(),
        }
    }

    #[test]
    fn scorecard_counts_in_canonical_order() {
        let findings = vec![
            finding(DefectClass::VagueTrigger, Severity::Low, "s1", "q"),
            finding(DefectClass::VagueTrigger, Severity::Low, "s1", "q"),
            finding(DefectClass::CircularEnforcement, Severity::High, "s1", "q"),
        ];
        let card = scorecard(&findings);
        assert_eq!(
            card,
            vec![
                (DefectClass::VagueTrigger, 2),
                (DefectClass::CircularEnforcement, 1)
            ]
        );
    }

    #[test]
    fn empty_findings_yield_empty_scorecard() {
        assert!(
            scorecard(&[]).is_empty(),
            "no findings must yield no scorecard rows"
        );
    }

    #[test]
    fn report_ranks_by_severity_and_carries_evidence() {
        let findings = vec![
            finding(DefectClass::VagueTrigger, Severity::Low, "s1", "promptly"),
            finding(
                DefectClass::CircularEnforcement,
                Severity::High,
                "s1",
                "sole discretion",
            ),
        ];
        let md = render_report(&doc(), "test-doc", &findings);
        let high_pos = md.find("HIGH").expect("high severity present");
        let low_pos = md.find("LOW").expect("low severity present");
        assert!(high_pos < low_pos, "HIGH ranks before LOW");
        assert!(
            md.contains("> sole discretion"),
            "quote is verbatim in a blockquote"
        );
        assert!(md.contains("`s1`"), "anchor is cited");
        assert!(md.contains("define the term"), "redline suggestion present");
    }

    #[test]
    fn summary_table_lists_rows_and_totals() {
        let rows = vec![SummaryRow {
            name: String::from("gov.uk-dismissal"),
            doc_type: DocType::HrPolicy,
            sections: 6,
            findings: 1,
            max_severity: Some(Severity::Low),
        }];
        let md = render_summary(&rows);
        assert!(md.contains("gov.uk-dismissal"));
        assert!(md.contains("1 findings across 1 documents."));
    }

    #[test]
    fn diff_report_leads_with_weakening_signals() {
        use policylens_core::{diff_versions, VersionDiff};
        let old = doc();
        let mut new = doc();
        if let Some(first) = new.sections.first_mut() {
            first.text = String::from("Applies to all employees.");
        }
        let diff: VersionDiff = diff_versions(&old, &new);
        assert_eq!(
            diff.weakening.len(),
            1,
            "the obligation removal must signal"
        );
        let md = render_diff("test-doc", &diff);
        assert!(md.contains("Weakening signals"));
        assert!(
            md.contains("must be handled promptly"),
            "removed sentence quoted"
        );
    }
}
