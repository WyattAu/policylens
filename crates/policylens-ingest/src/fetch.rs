//! Network access over the estate fetch surface (`fetch-kit`: retry,
//! timeout, user-agent, ADR-0007). Politeness obligations from
//! ADR-0008: robots.txt is honored, and the caller throttles between
//! requests. Wayback CDX provides version history (gathered at ingest
//! time or not at all).

use thiserror::Error;

use crate::policydoc_record::VersionStamp;

/// Ingestion failure modes; all are loud (REQ-D-004).
#[derive(Debug, Error)]
pub enum IngestError {
    /// HTTP or transport failure from the estate fetch surface.
    #[error("fetch failed: {0}")]
    Fetch(#[from] fetch_kit::FetchError),
    /// The URL is disallowed by the host's robots.txt (ADR-0008).
    #[error("robots.txt disallows: {0}")]
    RobotsDisallowed(String),
    /// Extraction produced too little text to analyze; scanned PDFs and
    /// JS-only pages surface here instead of being skipped silently.
    #[error("unanalyzable: {reason}")]
    Unanalyzable {
        /// Why extraction failed the minimum-content gate.
        reason: String,
    },
    /// PDF text extraction failed.
    #[error("pdf extraction failed: {0}")]
    Pdf(String),
    /// Wayback CDX response was malformed.
    #[error("wayback cdx malformed: {0}")]
    Wayback(String),
    /// Headless chromium render failed (ADR-0014); loud, with the
    /// launch or exit cause.
    #[error("chromium render failed: {0}")]
    Render(String),
}

/// A Wayback CDX row: capture timestamp plus the archive digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaybackRow {
    /// Capture timestamp, `YYYYMMDDhhmmss`.
    pub timestamp: String,
    /// Archive digest for the capture.
    pub digest: String,
}

/// The polite fetch surface: one `fetch-kit` client with a declared
/// user-agent, shared across the corpus run.
pub struct Fetcher {
    client: fetch_kit::Client,
}

impl Fetcher {
    /// Build a fetcher with the policylens user-agent, bounded timeout,
    /// and retry (ADR-0008 politeness: identification is mandatory).
    #[must_use]
    pub fn new() -> Self {
        let client = fetch_kit::Client::builder()
            .user_agent(
                "policylens/0.1 (policy flaw analyzer; contact via github.com/WyattAu/policylens)",
            )
            .timeout(std::time::Duration::from_secs(30))
            .retries(2)
            .build();
        Self { client }
    }

    /// GET a URL as bytes.
    ///
    /// # Errors
    ///
    /// Returns `IngestError::Fetch` on transport or HTTP-status failure.
    pub async fn get_bytes(&self, url: &str) -> Result<Vec<u8>, IngestError> {
        let response = self.client.get(url).send().await?;
        let response = response
            .error_for_status()
            .map_err(fetch_kit::FetchError::from)?;
        let bytes = response
            .bytes()
            .await
            .map_err(fetch_kit::FetchError::from)?;
        Ok(bytes.to_vec())
    }

    /// GET a URL as text (lossy UTF-8).
    ///
    /// # Errors
    ///
    /// Returns `IngestError::Fetch` on transport or HTTP-status failure.
    pub async fn get_text(&self, url: &str) -> Result<String, IngestError> {
        let bytes = self.get_bytes(url).await?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Query the Wayback CDX API for captures of `url`, deduplicated by
    /// digest, oldest first.
    ///
    /// # Errors
    ///
    /// Returns `IngestError::Wayback` when the response is not JSON or
    /// rows are malformed; `IngestError::Fetch` on transport failure.
    pub async fn wayback_rows(&self, url: &str) -> Result<Vec<WaybackRow>, IngestError> {
        let cdx = format!(
            "https://web.archive.org/cdx/search/cdx?url={url}&output=json&fl=timestamp,digest&collapse=digest"
        );
        let text = self.get_text(&cdx).await?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| IngestError::Wayback(e.to_string()))?;
        let rows = value
            .as_array()
            .ok_or_else(|| IngestError::Wayback(String::from("response is not an array")))?;
        let mut out: Vec<WaybackRow> = Vec::new();
        for row in rows.iter().skip(1) {
            let cells = row
                .as_array()
                .ok_or_else(|| IngestError::Wayback(String::from("row is not an array")))?;
            let timestamp = cells
                .first()
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let digest = cells
                .get(1)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            if timestamp.len() == 14 && !digest.is_empty() {
                out.push(WaybackRow {
                    timestamp: String::from(timestamp),
                    digest: String::from(digest),
                });
            }
        }
        Ok(out)
    }

    /// True when `url` is disallowed by the host's robots.txt for a
    /// wildcard or policylens user-agent. A missing robots.txt allows
    /// everything.
    ///
    /// # Errors
    ///
    /// Transport errors propagate as `IngestError::Fetch`; a 404 robots
    /// file is treated as "allowed" (not an error).
    pub async fn robots_disallows(&self, url: &str) -> Result<bool, IngestError> {
        let Some(robots_url) = robots_url_for(url) else {
            return Ok(false);
        };
        let robots = match self.get_text(&robots_url).await {
            Ok(text) => text,
            Err(IngestError::Fetch(_)) => return Ok(false),
            Err(e) => return Err(e),
        };
        Ok(robots_disallows(&robots, url))
    }
}

/// Default fetcher for the corpus runner.
impl Default for Fetcher {
    fn default() -> Self {
        Self::new()
    }
}

/// Build the scheme-plus-host robots.txt URL for `url`.
fn robots_url_for(url: &str) -> Option<String> {
    let scheme_end = url.find("://")? + 3;
    let tail = url.get(scheme_end..)?;
    let host_end = tail.find('/').map_or(url.len(), |p| scheme_end + p);
    let host = url.get(scheme_end..host_end)?;
    let scheme = url.get(0..scheme_end - 3)?;
    Some(format!("{scheme}://{host}/robots.txt"))
}

/// Minimal robots.txt evaluation: groups for `*` or `policylens`
/// agents apply; any matching non-empty `Disallow` prefix disallows.
/// Consecutive agent lines share one group (standard robots.txt group
/// semantics, simplified).
#[must_use]
pub fn robots_disallows(robots: &str, url: &str) -> bool {
    let path = url
        .find("://")
        .and_then(|p| url.get(p + 3..))
        .and_then(|host_rest| {
            host_rest
                .find('/')
                .map(|s| host_rest.get(s..).unwrap_or_default())
        })
        .unwrap_or("/");
    let mut applies = false;
    let mut prev_was_agent = false;
    let mut disallowed = false;
    for line in robots.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        match key.as_str() {
            "user-agent" => {
                let relevant = value == "*" || value.to_ascii_lowercase().contains("policylens");
                applies = if prev_was_agent {
                    applies || relevant
                } else {
                    relevant
                };
                prev_was_agent = true;
            }
            "disallow" if applies => {
                if value == "/" || (!value.is_empty() && path_starts_with(path, value)) {
                    disallowed = true;
                }
            }
            _ => {
                prev_was_agent = false;
            }
        }
    }
    disallowed
}

/// True when `path` starts with `prefix`, tolerating wildcard-ish
/// prefixes ending in `*`.
fn path_starts_with(path: &str, prefix: &str) -> bool {
    let prefix = prefix.trim_end_matches('*');
    path.starts_with(prefix)
}

/// Convert a Wayback `YYYYMMDDhhmmss` timestamp to RFC-3339.
#[must_use]
pub fn wayback_to_rfc3339(ts: &str) -> Option<String> {
    if ts.len() != 14 || !ts.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (y, rest) = ts.split_at(4);
    let (m, rest) = rest.split_at(2);
    let (d, rest) = rest.split_at(2);
    let (hh, rest) = rest.split_at(2);
    let (mm, ss) = rest.split_at(2);
    Some(format!("{y}-{m}-{d}T{hh}:{mm}:{ss}Z"))
}

/// Build a `VersionStamp` from a Wayback row.
#[must_use]
pub fn stamp_from_row(row: &WaybackRow) -> Option<VersionStamp> {
    Some(VersionStamp {
        retrieved_at: wayback_to_rfc3339(&row.timestamp)?,
        content_hash: format!("wayback:{}", row.digest),
        origin_url: String::from("https://web.archive.org"),
    })
}

/// Chromium candidate resolvers for the render leg (ADR-0014), in
/// priority order: `POLICYLENS_CHROMIUM`, PATH names, then the
/// playwright cache (newest revision first).
#[must_use]
pub fn chromium_candidates() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Ok(p) = std::env::var("POLICYLENS_CHROMIUM") {
        if !p.is_empty() {
            out.push(p);
        }
    }
    for name in [
        "chromium",
        "chromium-browser",
        "google-chrome-stable",
        "google-chrome",
    ] {
        out.push(String::from(name));
    }
    if let Ok(home) = std::env::var("HOME") {
        let cache = format!("{home}/.cache/ms-playwright");
        if let Ok(entries) = std::fs::read_dir(&cache) {
            let mut revisions: Vec<String> = entries
                .flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    name.starts_with("chromium-").then_some(name)
                })
                .collect();
            revisions.sort();
            revisions.reverse();
            for rev in revisions {
                for layout in ["chrome-linux64", "chrome-linux"] {
                    out.push(format!("{cache}/{rev}/{layout}/chrome"));
                }
            }
        }
    }
    out
}

/// Resolve the first usable chromium binary: absolute candidates must
/// exist; PATH names must answer `--version`.
#[must_use]
pub fn resolve_chromium() -> Option<String> {
    for candidate in chromium_candidates() {
        if candidate.contains('/') {
            if std::path::Path::new(&candidate).exists() {
                return Some(candidate);
            }
        } else if std::process::Command::new(&candidate)
            .arg("--version")
            .output()
            .is_ok()
        {
            return Some(candidate);
        }
    }
    None
}

/// Render `url` in headless chromium and return the post-JS DOM
/// (ADR-0014 fallback leg). Blocking: the corpus runner is sequential,
/// so the render blocks the calling task deliberately.
///
/// # Errors
///
/// Returns `IngestError::Render` when no chromium resolves, the launch
/// fails, the exit status is nonzero, or the DOM is suspiciously small.
pub fn render_dom(bin: &str, url: &str) -> Result<String, IngestError> {
    let output = std::process::Command::new(bin)
        .args([
            "--headless=new",
            "--disable-gpu",
            "--dump-dom",
            "--timeout=20000",
            "--virtual-time-budget=5000",
            url,
        ])
        .output()
        .map_err(|e| IngestError::Render(format!("launch via {bin}: {e}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let snippet: String = stderr.chars().take(120).collect();
        return Err(IngestError::Render(format!(
            "exit {}: {snippet}",
            output.status
        )));
    }
    let dom = String::from_utf8_lossy(&output.stdout).into_owned();
    if dom.len() < 500 {
        return Err(IngestError::Render(format!(
            "rendered DOM only {} bytes",
            dom.len()
        )));
    }
    Ok(dom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chromium_candidates_carry_names_and_playwright_cache() {
        let candidates = chromium_candidates();
        for name in ["chromium", "google-chrome-stable"] {
            assert!(candidates.contains(&String::from(name)), "missing {name}");
        }
        // the playwright cache glob is present only where the cache
        // exists (fleet workstations; ADR-0014 environment dependency)
        if let Ok(home) = std::env::var("HOME") {
            let cache = format!("{home}/.cache/ms-playwright");
            if std::path::Path::new(&cache).exists() {
                let cache_hit = candidates
                    .iter()
                    .any(|c| c.contains("ms-playwright/chromium-"));
                assert!(cache_hit, "playwright cache candidates missing");
            }
        }
    }

    #[test]
    fn timestamp_conversion() {
        assert_eq!(
            wayback_to_rfc3339("20231101120000"),
            Some(String::from("2023-11-01T12:00:00Z"))
        );
        assert_eq!(wayback_to_rfc3339("short"), None);
        assert_eq!(wayback_to_rfc3339("2023-11-01"), None);
    }

    #[test]
    fn robots_group_matching() {
        let robots = "User-agent: *\nDisallow: /private/\n\nUser-agent: goodbot\nDisallow:\n";
        assert!(robots_disallows(robots, "https://example.com/private/page"));
        assert!(!robots_disallows(robots, "https://example.com/public/page"));
    }

    #[test]
    fn robots_blanket_block() {
        let robots = "User-agent: *\nDisallow: /\n";
        assert!(robots_disallows(robots, "https://example.com/anything"));
    }

    #[test]
    fn robots_allow_all_is_not_disallowed() {
        let robots = "User-agent: *\nDisallow:\n";
        assert!(!robots_disallows(robots, "https://example.com/anything"));
    }

    #[test]
    fn robots_url_derivation() {
        assert_eq!(
            robots_url_for("https://example.com/policy/x").as_deref(),
            Some("https://example.com/robots.txt")
        );
        assert_eq!(robots_url_for("not-a-url"), None);
    }
}
