//! Internal ingestion path (ADR-0008): validate authorized internal
//! exports dropped as `PolicyDoc` JSON files into an inbox directory,
//! force `source = internal`, and file them into the corpus-local
//! overlay (ADR-0012: internal documents are copyrighted by
//! definition). Every failure is loud; nothing is silently skipped.

use policylens_core::Source;
use policylens_ingest::envelope::write_policydoc;
use policylens_ingest::{parse_policydoc_json, slugify};

fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::macros::format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second]Z"
        ))
        .unwrap_or_else(|_| String::from("1970-01-01T00:00:00Z"))
}

fn main() {
    let inbox = std::env::args()
        .nth(1)
        .unwrap_or_else(|| String::from("inbox"));
    let entries = match std::fs::read_dir(&inbox) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("cannot read inbox {inbox}: {e}");
            std::process::exit(2);
        }
    };
    std::fs::create_dir_all("corpus-local").unwrap_or_else(|e| {
        eprintln!("cannot create corpus-local: {e}");
        std::process::exit(2);
    });
    let now = now_rfc3339();
    let mut imported: usize = 0;
    let mut failed: usize = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let raw = match std::fs::read_to_string(&path) {
            Ok(r) => r,
            Err(e) => {
                println!("FAIL {stem}: unreadable: {e}");
                failed += 1;
                continue;
            }
        };
        let mut doc = match parse_policydoc_json(&raw) {
            Ok(d) => d,
            Err(e) => {
                println!("FAIL {stem}: not a valid PolicyDoc export: {e}");
                failed += 1;
                continue;
            }
        };
        if doc.source != Source::Internal {
            doc.source = Source::Internal;
        }
        let out_path = format!("corpus-local/{}.json", slugify(stem));
        match write_policydoc(&out_path, &now, &doc) {
            Ok(()) => {
                println!(
                    "OK   {stem} -> {out_path} ({} sections)",
                    doc.sections.len()
                );
                imported += 1;
            }
            Err(e) => {
                println!("FAIL {stem}: envelope write: {e}");
                failed += 1;
            }
        }
    }
    println!("done: {imported} imported, {failed} failed");
    if failed > 0 {
        std::process::exit(1);
    }
}
