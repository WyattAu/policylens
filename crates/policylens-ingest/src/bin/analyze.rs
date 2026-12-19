//! Validate the static passes over the real corpus: load every
//! estate.data envelope, run the deterministic passes (ADR-0004 family
//! 1), apply the quote-or-reject gate (ADR-0003), and print a
//! per-document scorecard. This is the REQ-D-003 real-text validation
//! harness.

use policylens_core::{gate, run_static_passes, DefectClass};
use policylens_ingest::envelope::{corpus_files, load_policydoc};
use policylens_ingest::quality_signal;

fn main() {
    let mut files = corpus_files("corpus");
    files.extend(corpus_files("corpus-local"));
    files.sort();
    files.dedup();
    if files.is_empty() {
        eprintln!("no corpus envelopes in corpus/ or corpus-local/");
        std::process::exit(2);
    }
    let mut total: usize = 0;
    let mut rejected_total: usize = 0;
    for file in &files {
        let Ok(raw) = std::fs::read_to_string(file) else {
            eprintln!("unreadable: {file}");
            std::process::exit(2);
        };
        let name = file.rsplit('/').next().unwrap_or(file);
        let doc = match load_policydoc(&raw) {
            Ok(d) => d,
            Err(e) => {
                println!("SKIP {name}: envelope rejected: {e}");
                continue;
            }
        };
        let findings = run_static_passes(&doc);
        let report = gate(&doc, findings);
        total += report.accepted.len();
        rejected_total += report.rejected.len();
        let mut class_counts: Vec<(DefectClass, usize)> = Vec::new();
        for f in &report.accepted {
            match class_counts.iter_mut().find(|(c, _)| *c == f.class) {
                Some((_, n)) => *n += 1,
                None => class_counts.push((f.class, 1)),
            }
        }
        let max_sev = report.accepted.iter().map(|f| f.severity).max();
        let q = quality_signal(&doc);
        let counts: String = class_counts
            .iter()
            .map(|(c, n)| format!("{}={n}", c.slug()))
            .collect::<Vec<String>>()
            .join(" ");
        println!(
            "{name}: type={:?} sections={} findings={} max_sev={:?} quality(text_len={}, avg_sent={}) {}",
            doc.doc_type,
            doc.sections.len(),
            report.accepted.len(),
            max_sev,
            q.text_len,
            q.avg_sentence_chars,
            counts
        );
        if !report.rejected.is_empty() {
            println!(
                "  !! {} findings rejected by the gate (should be impossible for static passes)",
                report.rejected.len()
            );
        }
    }
    println!("corpus: {total} findings accepted, {rejected_total} rejected");
}
