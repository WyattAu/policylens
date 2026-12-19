//! Golden-set labeling workflow (ADR-0010, ADR-0011 Phase 0 item 2):
//! seed golden envelopes from gate-accepted findings with every verdict
//! `unverified`, then emit a review worksheet. The operator flips
//! verdicts to `confirmed` / `false_positive` in the envelopes; the
//! next run reports precision per document and per class.

use policylens_core::{gate, run_static_passes, GoldenFinding, GoldenRecord, Verdict};
use policylens_ingest::envelope::{corpus_files, load_policydoc, write_golden};

use std::fmt::Write as _;

fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::macros::format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second]Z"
        ))
        .unwrap_or_else(|_| String::from("1970-01-01T00:00:00Z"))
}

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
        .unwrap_or_else(|| String::from("golden"));
    std::fs::create_dir_all(&out_dir).unwrap_or_else(|e| {
        eprintln!("cannot create {out_dir}: {e}");
        std::process::exit(2);
    });
    let now = now_rfc3339();

    let mut worksheet = String::from("# Golden-set review worksheet\n\n");
    worksheet.push_str("Flip `verdict` to `confirmed` or `false_positive` in each envelope;\n");
    worksheet.push_str("unverified findings do not count toward precision (ADR-0010).\n\n");
    let mut docs: usize = 0;
    let mut findings_total: usize = 0;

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
        let record = GoldenRecord {
            doc: name.clone(),
            doc_type: doc.doc_type,
            findings: report
                .accepted
                .iter()
                .map(|f| GoldenFinding {
                    class: f.class,
                    quote: f.quote.clone(),
                    anchor: f.anchor.clone(),
                    severity: f.severity,
                    verdict: Verdict::Unverified,
                    note: f.counter_scenario.clone(),
                })
                .collect(),
        };
        let path = format!("{out_dir}/{name}.golden.json");
        write_golden(&path, &now, &record).unwrap_or_else(|e| {
            eprintln!("cannot write {path}: {e}");
            std::process::exit(2);
        });
        findings_total += record.findings.len();
        let _ = writeln!(
            worksheet,
            "- `{name}golden.json` - {} findings to review",
            record.findings.len()
        );
        println!("golden: {path} ({} findings)", record.findings.len());
        docs += 1;
    }
    let worksheet_path = format!("{out_dir}/REVIEW.md");
    std::fs::write(&worksheet_path, &worksheet).unwrap_or_else(|e| {
        eprintln!("cannot write {worksheet_path}: {e}");
        std::process::exit(2);
    });
    println!("done: {docs} golden envelopes, {findings_total} findings awaiting review");
}
