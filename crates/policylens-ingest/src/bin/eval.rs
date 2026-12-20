//! Eval runner (ADR-0010, ADR-0011): compute precision@topN per defect
//! class from the golden envelopes against current findings. The
//! operator flips verdicts in the golden envelopes
//! (`apply_suggestions --confirm`); this command then reports the
//! measured precision per document and across the corpus.

use policylens_core::{eval_precision_at_topn, gate, run_static_passes};

use policylens_ingest::envelope::{corpus_files, load_golden, load_policydoc};
use std::fmt::Write as _;

const TOPN: usize = 5;

fn main() {
    let mut golden_files = corpus_files("golden");
    golden_files.retain(|f| f.ends_with(".golden.json"));
    golden_files.sort();
    if golden_files.is_empty() {
        eprintln!("no golden envelopes in golden/");
        std::process::exit(2);
    }

    let mut corpus: std::collections::BTreeMap<String, policylens_core::PolicyDoc> =
        std::collections::BTreeMap::new();
    for dir in ["corpus", "corpus-local"] {
        for file in corpus_files(dir) {
            if let Ok(raw) = std::fs::read_to_string(&file) {
                if let Some(name) = file
                    .rsplit('/')
                    .next()
                    .and_then(|s| s.strip_suffix(".json"))
                {
                    if let Ok(doc) = load_policydoc(&raw) {
                        corpus.insert(String::from(name), doc);
                    }
                }
            }
        }
    }

    let mut total_confirmed: usize = 0;
    let mut total_reviewed: usize = 0;
    let mut measured_docs: usize = 0;
    let mut no_findings_docs: usize = 0;
    let mut unreviewed_pending: usize = 0;
    let mut reference_docs: usize = 0;
    for gfile in &golden_files {
        let Ok(raw) = std::fs::read_to_string(gfile) else {
            continue;
        };
        let name = gfile
            .rsplit('/')
            .next()
            .and_then(|s| s.strip_suffix(".golden.json"))
            .unwrap_or_default()
            .to_string();
        let golden = match load_golden(&raw) {
            Ok(g) => g,
            Err(e) => {
                println!("SKIP {name}: envelope rejected: {e}");
                continue;
            }
        };
        let Some(doc) = corpus.get(&name) else {
            println!("SKIP {name}: no corpus document");
            continue;
        };
        let findings = run_static_passes(doc);
        let report = gate(doc, findings);
        if doc.doc_type == policylens_core::DocType::ReferenceMaterial {
            // ADR-0016: reference material is informational; its findings
            // stay golden-recorded but exit the precision denominator.
            reference_docs += 1;
            println!(
                "{name}: REFERENCE (informational only) - {} findings, excluded from precision",
                report.accepted.len()
            );
            continue;
        }
        let eval = eval_precision_at_topn(&report.accepted, &golden, TOPN);
        let doc_confirmed: usize = eval.classes.iter().map(|c| c.confirmed).sum();
        let doc_reviewed: usize = eval.classes.iter().map(|c| c.reviewed).sum();
        if doc_reviewed == 0 {
            if report.accepted.is_empty() {
                no_findings_docs += 1;
                println!("{name}: no findings (nothing to review)");
            } else {
                unreviewed_pending += 1;
                println!(
                    "{name}: {} findings, 0 verdicts cast (review in golden/{name}.golden.json)",
                    report.accepted.len()
                );
            }
            continue;
        }
        measured_docs += 1;
        total_confirmed += doc_confirmed;
        total_reviewed += doc_reviewed;
        let mut line = format!("{name}: precision@{TOPN} overall {doc_confirmed}/{doc_reviewed}");
        for cp in &eval.classes {
            if cp.reviewed > 0 {
                let _ = write!(
                    line,
                    " [{} {}/{}]",
                    cp.class.slug(),
                    cp.confirmed,
                    cp.reviewed
                );
            }
        }
        println!("{line}");
    }
    if total_reviewed > 0 {
        let p = f64::from(u32::try_from(total_confirmed).unwrap_or(0))
            / f64::from(u32::try_from(total_reviewed).unwrap_or(1));
        println!(
            "corpus precision: {total_confirmed}/{total_reviewed} = {p:.2} across {measured_docs} measured docs ({no_findings_docs} without findings, {reference_docs} reference)"
        );
    } else {
        println!(
            "no verdicts cast yet across {unreviewed_pending} docs; run apply_suggestions --confirm after review"
        );
    }
}
