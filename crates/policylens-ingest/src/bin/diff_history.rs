//! Version-diff runner (ADR-0008, ADR-0011 Phase 2): for each corpus
//! document, fetch the oldest Wayback capture (history was gathered at
//! ingest time or not at all), extract it, and diff against the current
//! revision. Weakening signals land in `reports/diffs/<slug>.md`.

use policylens_core::{diff_versions, split_sentences};
use policylens_ingest::envelope::{corpus_files, load_policydoc};
use policylens_ingest::fetch::Fetcher;
use policylens_ingest::{extract, slugify};
use policylens_report::render_diff;

use std::fmt::Write as _;

/// Wayback RFC-3339 timestamp back to the compact `YYYYMMDDhhmmss`
/// form the snapshot URL needs.
fn compact_timestamp(rfc3339: &str) -> Option<String> {
    let core = rfc3339.strip_suffix('Z').unwrap_or(rfc3339);
    let compact: String = core.chars().filter(char::is_ascii_digit).collect();
    (compact.len() >= 14).then(|| compact.chars().take(14).collect())
}

/// Fetch and extract the *previous* Wayback revision for `doc` (the
/// most recent capture before the fresh fetch — consecutive-revision
/// semantics; oldest-vs-current would compare across site redesigns).
///
/// # Errors
///
/// Returns a reason string when history is absent, the snapshot is
/// below the analysis floor, or the fetch fails; the caller reports it
/// loudly and continues (ADR-0008).
async fn snapshot_old_doc(
    fetcher: &Fetcher,
    doc: &policylens_core::PolicyDoc,
) -> Result<policylens_core::PolicyDoc, String> {
    // Last entry is the fresh fetch; diff against the one before it.
    if doc.version_history.len() < 2 {
        return Err(String::from("only one revision on record"));
    }
    let previous = doc
        .version_history
        .get(doc.version_history.len() - 2)
        .ok_or_else(|| String::from("only one revision on record"))?;
    let live_url = doc
        .version_history
        .last()
        .map(|r| r.origin_url.clone())
        .ok_or_else(|| String::from("no live origin recorded"))?;
    let compact = compact_timestamp(&previous.retrieved_at)
        .ok_or_else(|| format!("timestamp {} not compactible", previous.retrieved_at))?;
    let snapshot = format!("https://web.archive.org/web/{compact}/{live_url}");
    let html = fetcher
        .get_text(&snapshot)
        .await
        .map_err(|e| format!("snapshot fetch failed: {e}"))?;
    let extracted = extract::extract_html(&html, &live_url);
    // Same floor as ingestion: a stub or redesign shell is not a
    // comparable revision (REQ-D-004, loud).
    if extracted.text_len < 200 {
        return Err(format!(
            "historical snapshot extracted {} chars; below the analysis floor",
            extracted.text_len
        ));
    }
    Ok(policylens_core::PolicyDoc {
        source: policylens_core::Source::Public,
        doc_type: doc.doc_type,
        version_history: Vec::new(),
        sections: extracted.sections,
        defined_terms: std::collections::BTreeMap::new(),
        cross_refs: Vec::new(),
        metadata: policylens_core::PolicyMetadata::default(),
        outbound_links: Vec::new(),
    })
}

#[tokio::main]
async fn main() {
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
        .unwrap_or_else(|| String::from("reports/diffs"));
    std::fs::create_dir_all(&out_dir).unwrap_or_else(|e| {
        eprintln!("cannot create {out_dir}: {e}");
        std::process::exit(2);
    });

    let fetcher = Fetcher::new();
    let mut diffed: usize = 0;
    let mut signals: usize = 0;
    let mut skipped: usize = 0;
    for (idx, file) in files.iter().enumerate() {
        if idx > 0 {
            std::thread::sleep(std::time::Duration::from_millis(1200));
        }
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
                skipped += 1;
                continue;
            }
        };
        let old = match snapshot_old_doc(&fetcher, &doc).await {
            Ok(old) => old,
            Err(reason) => {
                println!("SKIP {name}: {reason}");
                skipped += 1;
                continue;
            }
        };
        let diff = diff_versions(&old, &doc);
        signals += diff.weakening.len();
        let md = render_diff(&name, &diff);
        let slug = slugify(&live_url_for(&doc));
        let path = format!("{out_dir}/{slug}.md");
        let mut md_with_links = md;
        if !doc.outbound_links.is_empty() {
            md_with_links.push_str("\n## Outbound links on the current page\n\n");
            for link in &doc.outbound_links {
                let _ = writeln!(md_with_links, "- {link}");
            }
            md_with_links.push_str(&String::from(
                "\nTriage aid: reorganized content usually lives on one of these sibling pages.\n",
            ));
        }
        std::fs::write(&path, &md_with_links).unwrap_or_else(|e| {
            eprintln!("cannot write {path}: {e}");
            std::process::exit(2);
        });
        println!(
            "diff: {name} (old {} sentences, {} removed, {} added, {} weakening) -> {path}",
            old_sentences(&old),
            diff.removed.len(),
            diff.added.len(),
            diff.weakening.len()
        );
        diffed += 1;
    }
    println!("done: {diffed} diffed, {signals} weakening signals, {skipped} skipped");
}

/// Sentence count of a document, for the diff summary line.
fn old_sentences(doc: &policylens_core::PolicyDoc) -> usize {
    doc.sections
        .iter()
        .map(|s| split_sentences(&s.text).len())
        .sum()
}

/// The live origin URL: the last version record's origin.
fn live_url_for(doc: &policylens_core::PolicyDoc) -> String {
    doc.version_history
        .last()
        .map(|r| r.origin_url.clone())
        .unwrap_or_default()
}
