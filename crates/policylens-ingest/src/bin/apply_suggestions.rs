//! Apply suggested verdicts from `golden/suggested.json` to the golden
//! envelopes. Requires `--confirm`: the operator reads the suggestions
//! (llm-seed provenance) first, then bulk-confirms. Every applied
//! verdict records its provenance in the finding note (ADR-0010:
//! precision counts operator-confirmed verdicts only).

use policylens_core::Verdict;
use policylens_ingest::envelope::{corpus_files, load_golden, write_golden};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct SuggestionFile {
    suggestions: Vec<Suggestion>,
}

#[derive(Debug, Deserialize)]
struct Suggestion {
    doc: String,
    index: usize,
    verdict: String,
    rationale: String,
}

fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::macros::format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second]Z"
        ))
        .unwrap_or_else(|_| String::from("1970-01-01T00:00:00Z"))
}

fn parse_verdict(raw: &str) -> Option<Verdict> {
    match raw {
        "confirmed" => Some(Verdict::Confirmed),
        "false_positive" => Some(Verdict::FalsePositive),
        _ => None,
    }
}

fn main() {
    let confirmed = std::env::args().any(|a| a == "--confirm");
    let sidecar_path = std::env::args()
        .nth(1)
        .filter(|a| a != "--confirm")
        .unwrap_or_else(|| String::from("golden/suggested.json"));
    if !confirmed {
        eprintln!("review {sidecar_path} first, then rerun with --confirm (ADR-0010: operator-confirmed verdicts only)");
        std::process::exit(2);
    }
    let raw = std::fs::read_to_string(&sidecar_path).unwrap_or_else(|e| {
        eprintln!("cannot read {sidecar_path}: {e}");
        std::process::exit(2);
    });
    let sidecar: SuggestionFile = serde_json::from_str(&raw).unwrap_or_else(|e| {
        eprintln!("suggestions file invalid: {e}");
        std::process::exit(2);
    });

    let mut files = corpus_files("golden");
    files.retain(|f| f.ends_with(".golden.json"));
    files.sort();
    if files.is_empty() {
        eprintln!("no golden envelopes in golden/");
        std::process::exit(2);
    }
    let now = now_rfc3339();
    let mut applied: usize = 0;
    for file in &files {
        let Ok(body) = std::fs::read_to_string(file) else {
            continue;
        };
        let name = file
            .rsplit('/')
            .next()
            .and_then(|s| s.strip_suffix(".golden.json"))
            .unwrap_or_default()
            .to_string();
        let mut record = match load_golden(&body) {
            Ok(r) => r,
            Err(e) => {
                println!("SKIP {name}: envelope rejected: {e}");
                continue;
            }
        };
        let mut changed = false;
        for (idx, finding) in record.findings.iter_mut().enumerate() {
            let Some(s) = sidecar
                .suggestions
                .iter()
                .find(|s| s.doc == name && s.index == idx)
            else {
                continue;
            };
            let Some(verdict) = parse_verdict(&s.verdict) else {
                continue;
            };
            finding.verdict = verdict;
            finding.note = format!(
                "[llm-seed suggestion; operator-confirmed {now}] {}",
                s.rationale
            );
            changed = true;
            applied += 1;
        }
        if changed {
            write_golden(file, &now, &record).unwrap_or_else(|e| {
                eprintln!("cannot write {file}: {e}");
                std::process::exit(2);
            });
        }
    }
    println!("applied {applied} verdicts");
}
