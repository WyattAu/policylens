//! Eval runner (ADR-0010, ADR-0011): compute precision@topN per defect
//! class from the golden envelopes against current findings. The
//! operator flips verdicts in the golden envelopes
//! (`apply_suggestions --confirm`); this command then reports the
//! measured precision per document and across the corpus.

use policylens_core::{eval_precision_at_topn, gate, run_static_passes};

use policylens_ingest::envelope::{corpus_files, load_golden, load_policydoc};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const TOPN: usize = 5;

/// One golden document paired with its corpus document, plus the name.
struct Paired {
    name: String,
    golden: policylens_core::GoldenRecord,
    doc: policylens_core::PolicyDoc,
}

fn main() {
    let files = golden_files();
    if files.is_empty() {
        eprintln!("no golden envelopes in golden/");
        std::process::exit(2);
    }
    let corpus = load_corpus();
    let mut totals = Totals::default();
    for Paired { name, golden, doc } in pairs(&files, &corpus) {
        match measure_doc(&doc, &golden, TOPN) {
            Measurement::Reference { findings } => {
                // ADR-0016: reference material is informational; its
                // findings stay golden-recorded but exit the
                // denominator.
                totals.reference_docs += 1;
                println!(
                    "{name}: REFERENCE (informational only) - {findings} findings, excluded from precision"
                );
            }
            Measurement::NoFindings => {
                totals.no_findings_docs += 1;
                println!("{name}: no findings (nothing to review)");
            }
            Measurement::Unreviewed { findings } => {
                totals.unreviewed_pending += 1;
                println!(
                    "{name}: {findings} findings, 0 verdicts cast (review in golden/{name}.golden.json)"
                );
            }
            Measurement::Measured {
                confirmed,
                reviewed,
                text,
            } => {
                totals.measured_docs += 1;
                totals.confirmed += confirmed;
                totals.reviewed += reviewed;
                println!("{name}: {text}");
            }
        }
    }
    totals.print();

    // Flywheel memory (ADR-0018): append this run as an eval-history
    // envelope so precision and confirmed-yield trend over corpus and
    // label growth.
    let history_dir = "eval-history";
    std::fs::create_dir_all(history_dir).unwrap_or_else(|e| {
        eprintln!("cannot create {history_dir}: {e}");
        std::process::exit(2);
    });
    let stamp = time::OffsetDateTime::now_utc()
        .format(&time::macros::format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second]Z"
        ))
        .unwrap_or_else(|_| String::from("1970-01-01T00:00:00Z"));
    let run = serde_json::json!({
        "fmt": "estate.data",
        "ver": 1,
        "kind": "policylens.eval-history",
        "updated_at": stamp,
        "data": {
            "measured_at": stamp,
            "topn": TOPN,
            "confirmed": totals.confirmed,
            "reviewed": totals.reviewed,
            "measured_docs": totals.measured_docs,
            "no_findings_docs": totals.no_findings_docs,
            "unreviewed_pending": totals.unreviewed_pending,
            "reference_docs": totals.reference_docs,
        }
    });
    let stamp_slug = stamp.replace(['-', ':'], "");
    let history_path = format!("{history_dir}/run-{stamp_slug}.json");
    std::fs::write(
        &history_path,
        serde_json::to_string_pretty(&run).map_or(Vec::new(), std::string::String::into_bytes),
    )
    .unwrap_or_else(|e| {
        eprintln!("cannot write {history_path}: {e}");
        std::process::exit(2);
    });
    println!("history: {history_path}");
}

/// Collect golden envelope paths, sorted.
fn golden_files() -> Vec<String> {
    let mut files = corpus_files("golden");
    files.retain(|f| f.ends_with(".golden.json"));
    files.sort();
    files
}

/// Load every corpus document (both directories, ADR-0012) keyed by
/// envelope stem.
fn load_corpus() -> BTreeMap<String, policylens_core::PolicyDoc> {
    let mut corpus: BTreeMap<String, policylens_core::PolicyDoc> = BTreeMap::new();
    for dir in ["corpus", "corpus-local"] {
        for file in corpus_files(dir) {
            let Some(name) = file
                .rsplit('/')
                .next()
                .and_then(|s| s.strip_suffix(".json"))
            else {
                continue;
            };
            if let Ok(raw) = std::fs::read_to_string(&file) {
                if let Ok(doc) = load_policydoc(&raw) {
                    corpus.insert(String::from(name), doc);
                }
            }
        }
    }
    corpus
}

/// Pair each golden record with its corpus document; goldens without a
/// corpus document are reported as skipped.
fn pairs(files: &[String], corpus: &BTreeMap<String, policylens_core::PolicyDoc>) -> Vec<Paired> {
    let mut out: Vec<Paired> = Vec::new();
    for file in files {
        let Ok(raw) = std::fs::read_to_string(file) else {
            continue;
        };
        let Some(name) = file
            .rsplit('/')
            .next()
            .and_then(|s| s.strip_suffix(".golden.json"))
        else {
            continue;
        };
        let Ok(golden) = load_golden(&raw) else {
            println!("SKIP {name}: envelope rejected");
            continue;
        };
        let Some(doc) = corpus.get(name) else {
            println!("SKIP {name}: no corpus document");
            continue;
        };
        out.push(Paired {
            name: String::from(name),
            golden,
            doc: doc.clone(),
        });
    }
    out
}

/// Aggregate counters for the corpus-wide summary.
#[derive(Default)]
struct Totals {
    confirmed: usize,
    reviewed: usize,
    measured_docs: usize,
    no_findings_docs: usize,
    unreviewed_pending: usize,
    reference_docs: usize,
}

impl Totals {
    /// Print the corpus-wide summary line.
    fn print(&self) {
        if self.reviewed == 0 {
            println!(
                "no verdicts cast yet across {} docs; run apply_suggestions --confirm after review",
                self.unreviewed_pending
            );
            return;
        }
        let p = f64::from(u32::try_from(self.confirmed).unwrap_or(0))
            / f64::from(u32::try_from(self.reviewed).unwrap_or(1));
        println!(
            "corpus precision: {}/{} = {p:.2} across {} measured docs ({} without findings, {} reference)",
            self.confirmed,
            self.reviewed,
            self.measured_docs,
            self.no_findings_docs,
            self.reference_docs
        );
    }
}

/// Per-document measurement outcome.
enum Measurement {
    /// Reference material: informational, excluded from the denominator
    /// (ADR-0016).
    Reference { findings: usize },
    /// No findings at all; nothing to review.
    NoFindings,
    /// Findings exist but no verdicts are cast.
    Unreviewed { findings: usize },
    /// Measured: counts plus the rendered summary text.
    Measured {
        confirmed: usize,
        reviewed: usize,
        text: String,
    },
}

/// Measure one document against its golden record (ADR-0010, ADR-0016).
fn measure_doc(
    doc: &policylens_core::PolicyDoc,
    golden: &policylens_core::GoldenRecord,
    topn: usize,
) -> Measurement {
    let findings = run_static_passes(doc);
    let report = gate(doc, findings);
    if doc.doc_type == policylens_core::DocType::ReferenceMaterial {
        return Measurement::Reference {
            findings: report.accepted.len(),
        };
    }
    if report.accepted.is_empty() {
        return Measurement::NoFindings;
    }
    let eval = eval_precision_at_topn(&report.accepted, golden, topn);
    let confirmed: usize = eval.classes.iter().map(|c| c.confirmed).sum();
    let reviewed: usize = eval.classes.iter().map(|c| c.reviewed).sum();
    if reviewed == 0 {
        return Measurement::Unreviewed {
            findings: report.accepted.len(),
        };
    }
    let mut text = format!("precision@{topn} overall {confirmed}/{reviewed}");
    for cp in &eval.classes {
        if cp.reviewed > 0 {
            let _ = write!(
                text,
                " [{} {}/{}]",
                cp.class.slug(),
                cp.confirmed,
                cp.reviewed
            );
        }
    }
    Measurement::Measured {
        confirmed,
        reviewed,
        text,
    }
}
