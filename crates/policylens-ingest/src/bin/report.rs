//! Render redline reports for the corpus: one markdown report per
//! document plus a cross-corpus summary (ADR-0001 deliverable, ADR-0011
//! Phase 0 item 1). Reads both corpus directories (ADR-0012 split).

use policylens_core::{gate, run_static_passes};
use policylens_ingest::envelope::{corpus_files, load_policydoc};
use policylens_report::{render_report, render_summary, SummaryRow};

fn main() {
    let mut files = corpus_files("corpus");
    files.extend(corpus_files("corpus-local"));
    files.sort();
    files.dedup();
    if files.is_empty() {
        eprintln!("no corpus envelopes in corpus/ or corpus-local/");
        std::process::exit(2);
    }
    let out_dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| String::from("reports"));
    std::fs::create_dir_all(&out_dir).unwrap_or_else(|e| {
        eprintln!("cannot create {out_dir}: {e}");
        std::process::exit(2);
    });

    let mut rows: Vec<SummaryRow> = Vec::new();
    let mut total: usize = 0;
    for file in &files {
        let Ok(raw) = std::fs::read_to_string(file) else {
            eprintln!("unreadable: {file}");
            std::process::exit(2);
        };
        let name = file
            .rsplit('/')
            .next()
            .and_then(|s| s.strip_suffix(".json"))
            .unwrap_or(file)
            .to_string();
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
        let max_severity = report.accepted.iter().map(|f| f.severity).max();
        rows.push(SummaryRow {
            name: name.clone(),
            doc_type: doc.doc_type,
            sections: doc.sections.len(),
            findings: report.accepted.len(),
            max_severity,
        });
        let md = render_report(&doc, &name, &report.accepted);
        let path = format!("{out_dir}/{name}.md");
        std::fs::write(&path, md).unwrap_or_else(|e| {
            eprintln!("cannot write {path}: {e}");
            std::process::exit(2);
        });
        println!("report: {path} ({} findings)", report.accepted.len());
    }
    let summary = render_summary(&rows);
    let summary_path = format!("{out_dir}/summary.md");
    std::fs::write(&summary_path, &summary).unwrap_or_else(|e| {
        eprintln!("cannot write {summary_path}: {e}");
        std::process::exit(2);
    });
    println!(
        "summary: {summary_path}; {total} findings across {} docs",
        rows.len()
    );
}
