//! Corpus runner: fetch the seed list politely (robots honored, 1.2 s
//! throttle, declared user-agent), build canonical `PolicyDoc`s, and
//! write each as an estate.data v1 envelope into the corpus directory.
//! Failures print loudly and never abort the run: partial corpora are
//! valid corpora (ADR-0008).

use policylens_ingest::envelope::write_policydoc;
use policylens_ingest::fetch::Fetcher;
use policylens_ingest::{ingest_url, slugify};

fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::macros::format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second]Z"
        ))
        .unwrap_or_else(|_| String::from("1970-01-01T00:00:00Z"))
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seeds_path = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| String::from("seeds/seed-list.json"));
    let out_dir = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| String::from("corpus"));
    let seeds_raw = std::fs::read_to_string(&seeds_path).unwrap_or_else(|e| {
        eprintln!("cannot read seed list {seeds_path}: {e}");
        std::process::exit(2);
    });
    let seeds: serde_json::Value = serde_json::from_str(&seeds_raw).unwrap_or_else(|e| {
        eprintln!("seed list {seeds_path} is not valid JSON: {e}");
        std::process::exit(2);
    });
    let Some(entries) = seeds.as_array() else {
        eprintln!("seed list must be a JSON array");
        std::process::exit(2);
    };
    std::fs::create_dir_all(&out_dir).unwrap_or_else(|e| {
        eprintln!("cannot create {out_dir}: {e}");
        std::process::exit(2);
    });

    let fetcher = Fetcher::new();
    let now = now_rfc3339();
    let mut ok: usize = 0;
    let mut failed: usize = 0;
    for (idx, seed) in entries.iter().enumerate() {
        let Some(url) = seed.get("url").and_then(serde_json::Value::as_str) else {
            eprintln!("seed {idx} has no url");
            failed += 1;
            continue;
        };
        if idx > 0 {
            std::thread::sleep(std::time::Duration::from_millis(1200));
        }
        match ingest_url(&fetcher, url, &now).await {
            Ok(doc) => {
                let slug = slugify(url);
                let path = format!("{out_dir}/{slug}.json");
                match write_policydoc(&path, &now, &doc) {
                    Ok(()) => {
                        println!(
                            "OK   {slug}: doc_type={:?} sections={} history={}",
                            doc.doc_type,
                            doc.sections.len(),
                            doc.version_history.len()
                        );
                        ok += 1;
                    }
                    Err(e) => {
                        println!("FAIL {url}: envelope write: {e}");
                        failed += 1;
                    }
                }
            }
            Err(e) => {
                println!("FAIL {url}: {e}");
                failed += 1;
            }
        }
    }
    println!("done: {ok} ingested, {failed} failed");
    if ok == 0 {
        std::process::exit(1);
    }
}
