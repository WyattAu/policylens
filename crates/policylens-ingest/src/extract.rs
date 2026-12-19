//! Text extraction: HTML to sections, PDF to text. Extraction preserves
//! the ADR-0003 substring invariant: every section `text` value is
//! normalized source text, and the grounding gate normalizes the same
//! way before matching.
//!
//! HTML handling is deliberately dependency-free (scan, strip, decode);
//! the approach follows the estate `mcp-fetch-kit` extraction pattern
//! (script and nav stripping plus entity decoding, ADR-0007). PDF text
//! uses `pdf-extract`, the crate `clawdius`/ironclaw already consumes.

use policylens_core::Section;

/// Block-level tags that imply a line break in extracted text.
const BLOCK_MARKERS: &[&str] = &[
    "<p>",
    "<p ",
    "</p>",
    "<br",
    "<li",
    "</li>",
    "<div",
    "</div>",
    "<tr",
    "</tr>",
    "<td",
    "</td>",
    "<table",
    "</table>",
    "<h1",
    "</h1>",
    "<h2",
    "</h2>",
    "<h3",
    "</h3>",
    "<h4",
    "</h4>",
    "<blockquote",
    "</blockquote>",
    "<ul",
    "</ul>",
    "<ol",
    "</ol>",
];

/// Case-insensitive search for `needle` in `hay` starting at `from`;
/// byte positions are valid in both because ASCII lowercasing preserves
/// length.
fn find_ci_from(hay: &str, needle: &str, from: usize) -> Option<usize> {
    hay.get(from..)
        .and_then(|tail| tail.to_ascii_lowercase().find(&needle.to_ascii_lowercase()))
        .map(|p| p + from)
}

/// Byte position just past the `'>'` closing the tag that opens at
/// `open_start`.
fn tag_end(html: &str, open_start: usize) -> Option<usize> {
    html.get(open_start..)
        .and_then(|tail| tail.find('>'))
        .map(|p| open_start + p + 1)
}

/// True when the byte span at `at` opens a tag of exactly `tag` name
/// (so `<div` does not match `<divx`).
fn opens_tag(lower: &str, at: usize, tag: &str) -> bool {
    let open_len = tag.len() + 1;
    let head = lower.get(at..at + open_len).unwrap_or_default();
    let starts = head
        .strip_prefix('<')
        .and_then(|rest| rest.strip_prefix(tag));
    starts.is_some_and(|rest| {
        rest.chars()
            .next()
            .is_none_or(|c| c.is_whitespace() || c == '>')
    })
}

/// Remove every `<tag ...>...</tag>` span (case-insensitive), tags
/// included. An unclosed noise tag removes the remainder: an
/// unterminated script block cannot be fenced, so the rest of the
/// document is junk.
fn remove_tag_blocks(html: &str, tag: &str) -> String {
    // Container tags nest (MkDocs md-nav trees, theme headers wrapping
    // content); their removal must count nesting or the span eats
    // everything between mismatched closers.
    const CONTAINERS: &[&str] = &["nav", "header", "footer", "aside"];
    if CONTAINERS.contains(&tag) {
        return remove_block_tags(html, tag, false);
    }
    remove_spans_capped(
        html,
        &format!("<{tag}"),
        &format!("</{tag}>"),
        Some(tag),
        None,
    )
}

/// Remove comment spans `<!-- ... -->`.
///
/// A comment whose closer is more than 8 KB away is treated as
/// malformed (archived pages embed far-apart comment pairs around
/// injected toolbars that would otherwise swallow the document body):
/// only the opener is dropped and the content survives.
fn remove_comments(html: &str) -> String {
    remove_spans_capped(html, "<!--", "-->", None, Some(8_192))
}

/// Generic span removal: from `open_pat` to the next `close_pat`
/// (case-insensitive). When `tag` is `Some`, the opening match must
/// actually open that tag name (so `<div` does not match `<divx`).
/// `max_span` bounds the removal span; when the closer is missing or
/// farther than the cap, only the opener is dropped (comments) or the
/// remainder is dropped (tag blocks, no cap).
fn remove_spans_capped(
    html: &str,
    open_pat: &str,
    close_pat: &str,
    tag: Option<&str>,
    max_span: Option<usize>,
) -> String {
    let mut out = String::with_capacity(html.len());
    let mut cursor = 0;
    while let Some(start) = find_ci_from(html, open_pat, cursor) {
        if let Some(tag) = tag {
            if !opens_tag(&html.to_ascii_lowercase(), start, tag) {
                out.push_str(html.get(cursor..start + 1).unwrap_or_default());
                cursor = start + 1;
                continue;
            }
        }
        out.push_str(html.get(cursor..start).unwrap_or_default());
        let Some(after_open) = tag_end(html, start) else {
            cursor = html.len();
            break;
        };
        match find_ci_from(html, close_pat, after_open) {
            Some(close) => {
                let span = (close + close_pat.len()).saturating_sub(start);
                if max_span.is_some_and(|cap| span > cap) {
                    // malformed far pair: drop the opener, keep scanning
                    cursor = start + open_pat.len();
                } else {
                    cursor = close + close_pat.len();
                }
            }
            None if max_span.is_some() => {
                // comments: drop the opener, keep the rest
                cursor = start + open_pat.len();
            }
            None => {
                cursor = html.len();
            }
        }
    }
    if cursor < html.len() {
        out.push_str(html.get(cursor..).unwrap_or_default());
    }
    out
}

/// True when the attribute blob of an opening tag marks navigation or
/// furniture (nav, footer, menu, sidebar, breadcrumb, cookie, banner,
/// share, social, skip, pagination).
fn is_noise_attrs(attrs: &str) -> bool {
    let lower = attrs.to_ascii_lowercase();
    [
        "nav",
        "footer",
        "menu",
        "sidebar",
        "breadcrumb",
        "cookie",
        "banner",
        "share",
        "social",
        "skip",
        "pagination",
    ]
    .iter()
    .any(|w| lower.contains(w))
}

/// Remove nest-aware blocks (`div`, `section`, `ul`, `table`) whose
/// opening tag carries noise attributes, so nav menus and cookie
/// banners do not pollute extracted text. Self-closing variants are
/// counted as opens; acceptable noise-tolerance for policy pages.
fn remove_block_tags(html: &str, tag: &str, noise_only: bool) -> String {
    let lower = html.to_ascii_lowercase();
    let close_pat = format!("</{tag}>");
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let mut cursor = 0;
    while let Some(start) = find_ci_from(html, &format!("<{tag}"), cursor) {
        if !opens_tag(&lower, start, tag) {
            cursor = start + 1;
            continue;
        }
        let Some(tag_close) = tag_end(html, start) else {
            break;
        };
        let attrs = html
            .get(start..tag_close.saturating_sub(1))
            .unwrap_or_default();
        if noise_only && !is_noise_attrs(attrs) {
            cursor = tag_close;
            continue;
        }
        let mut depth: usize = 1;
        let mut scan = tag_close;
        let mut block_end: Option<usize> = None;
        while scan < html.len() {
            let Some(lt_rel) = lower.get(scan..).and_then(|s| s.find('<')) else {
                break;
            };
            let lt = scan + lt_rel;
            if opens_tag(&lower, lt, tag) {
                depth += 1;
                scan = tag_end(html, lt).unwrap_or(lt + 1);
            } else if lower.get(lt..).is_some_and(|s| {
                s.get(0..close_pat.len())
                    .is_some_and(|h| h.eq_ignore_ascii_case(&close_pat))
            }) {
                depth = depth.saturating_sub(1);
                scan = lt + close_pat.len();
                if depth == 0 {
                    block_end = Some(scan);
                    break;
                }
            } else {
                scan = lt + 1;
            }
        }
        match block_end {
            Some(end) => {
                cuts.push((start, end));
                cursor = end;
            }
            None => {
                cursor = tag_close;
            }
        }
    }
    apply_cuts(html, &cuts)
}

/// Apply ordered non-overlapping `(start, end)` cuts.
fn apply_cuts(html: &str, cuts: &[(usize, usize)]) -> String {
    let mut out = String::with_capacity(html.len());
    let mut cursor = 0;
    for (start, end) in cuts {
        if *start >= cursor && *end > *start && *end <= html.len() {
            out.push_str(html.get(cursor..*start).unwrap_or_default());
            cursor = *end;
        }
    }
    if cursor < html.len() {
        out.push_str(html.get(cursor..).unwrap_or_default());
    }
    out
}

/// Decode the HTML entities that appear in policy text: the common
/// named set plus numeric decimal and hex forms (strict `;`
/// terminator). Unknown entities pass through unchanged.
fn decode_entities(text: &str) -> String {
    let named: &[(&str, &str)] = &[
        ("&amp;", "&"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&apos;", "'"),
        ("&nbsp;", " "),
        ("&copy;", "(c)"),
        ("&reg;", "(r)"),
        ("&mdash;", "--"),
        ("&ndash;", "-"),
        ("&rsquo;", "'"),
        ("&lsquo;", "'"),
        ("&ldquo;", "\""),
        ("&rdquo;", "\""),
        ("&hellip;", "..."),
        ("&bull;", "*"),
        ("&sect;", "#"),
    ];
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let Some(rest) = text.get(i..) else {
            break;
        };
        let Some(amp_rel) = rest.find('&') else {
            out.push_str(rest);
            break;
        };
        let amp = i + amp_rel;
        out.push_str(text.get(i..amp).unwrap_or_default());
        let entity = text.get(amp..).unwrap_or_default();
        let mut consumed: Option<usize> = None;
        for (ent, rep) in named {
            if entity.starts_with(ent) {
                out.push_str(rep);
                consumed = Some(ent.len());
                break;
            }
        }
        if consumed.is_none() {
            consumed = decode_numeric(entity, &mut out);
        }
        if let Some(n) = consumed {
            i = amp + n;
        } else {
            out.push('&');
            i = amp + 1;
        }
    }
    out
}

/// Decode `&#NNN;` / `&#xHH;` into `out`; returns the consumed length.
fn decode_numeric(entity: &str, out: &mut String) -> Option<usize> {
    let hex = entity
        .strip_prefix("&#x")
        .or_else(|| entity.strip_prefix("&#X"));
    let (digits, base, head_len) = if let Some(hex) = hex {
        let end = terminated_digits(hex, 16)?;
        (hex.get(0..end)?, 16, 3 + end)
    } else {
        let dec = entity.strip_prefix("&#")?;
        let end = terminated_digits(dec, 10)?;
        (dec.get(0..end)?, 10, 2 + end)
    };
    let n = u32::from_str_radix(digits, base).ok()?;
    let ch = char::from_u32(n).filter(|c| !c.is_control())?;
    out.push(ch);
    Some(head_len + 1)
}

/// Length of the digit run terminated by `;` in base `base`.
fn terminated_digits(s: &str, base: u32) -> Option<usize> {
    let is_digit = |c: char| {
        if base == 16 {
            c.is_ascii_hexdigit()
        } else {
            c.is_ascii_digit()
        }
    };
    let end = s.find(|c: char| !is_digit(c))?;
    let terminated = s.as_bytes().get(end) == Some(&b';');
    terminated.then_some(end)
}

/// Collapse whitespace runs within lines, trim, drop blank runs beyond
/// one, and trim trailing blanks.
fn normalize_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let mut line = String::with_capacity(raw.len());
        let mut prev_space = false;
        for ch in raw.chars() {
            if ch == '\n' || ch == '\r' {
                continue;
            }
            if ch.is_whitespace() {
                if !prev_space {
                    line.push(' ');
                }
                prev_space = true;
            } else {
                line.push(ch);
                prev_space = false;
            }
        }
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            lines.push(String::from(trimmed));
        } else if lines.last().is_some_and(|l| !l.is_empty()) {
            lines.push(String::new());
        }
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// Strip all remaining tags.
fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

/// Insert newlines at block-level tags (tags themselves are stripped by
/// the caller afterwards).
fn block_newlines(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut i = 0;
    while i < html.len() {
        let Some(lt_rel) = lower.get(i..).and_then(|s| s.find('<')) else {
            out.push_str(html.get(i..).unwrap_or_default());
            break;
        };
        let lt = i + lt_rel;
        out.push_str(html.get(i..lt).unwrap_or_default());
        let Some(gt) = lower.get(lt..).and_then(|s| s.find('>')).map(|p| lt + p) else {
            out.push_str(html.get(lt..).unwrap_or_default());
            break;
        };
        let tag = lower.get(lt..=gt).unwrap_or_default();
        if BLOCK_MARKERS.iter().any(|b| tag.starts_with(b)) {
            out.push('\n');
        }
        i = gt + 1;
    }
    out
}

/// A heading span: `(open_start, close_end, heading_text)`, sorted by
/// position.
fn find_headings(html: &str) -> Vec<(usize, usize, String)> {
    let mut out: Vec<(usize, usize, String)> = Vec::new();
    for level in ["h1", "h2", "h3"] {
        let open = format!("<{level}");
        let close = format!("</{level}>");
        let mut cursor = 0;
        while let Some(start) = find_ci_from(html, &open, cursor) {
            if !opens_tag(&html.to_ascii_lowercase(), start, level) {
                cursor = start + 1;
                continue;
            }
            let Some(gt) = tag_end(html, start) else {
                break;
            };
            let Some(close_start) = find_ci_from(html, &close, gt) else {
                break;
            };
            let inner = html.get(gt..close_start).unwrap_or_default();
            let heading = normalize_lines(&decode_entities(&strip_tags(inner))).join(" ");
            if !heading.is_empty() {
                out.push((start, close_start + close.len(), heading));
            }
            cursor = close_start + close.len();
        }
    }
    out.sort_by_key(|(s, _, _)| *s);
    out
}

/// Segment cleaned HTML into `(heading, body)` pairs; leading content
/// before the first heading carries the `__preamble__` marker.
fn segments(html: &str) -> Vec<(String, String)> {
    let headings = find_headings(html);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut cursor = 0;
    let mut it = headings.into_iter().peekable();
    while let Some((start, end, heading)) = it.next() {
        if start > cursor {
            if let Some(body) = html.get(cursor..start) {
                out.push((String::from("__preamble__"), String::from(body)));
            }
        }
        let next_start = it.peek().map_or(html.len(), |(s, _, _)| *s);
        let body = html
            .get(end.max(cursor)..next_start.max(end.max(cursor)))
            .unwrap_or_default();
        out.push((heading, String::from(body)));
        cursor = next_start;
    }
    if cursor < html.len() {
        if let Some(rest) = html.get(cursor..) {
            out.push((String::from("__preamble__"), String::from(rest)));
        }
    }
    if out.is_empty() {
        out.push((String::from("__preamble__"), String::from(html)));
    }
    out
}

/// Extract the `<title>` text, if present and non-empty.
fn extract_title(cleaned: &str) -> Option<String> {
    let start = find_ci_from(cleaned, "<title", 0)?;
    let gt = tag_end(cleaned, start)?;
    let close = find_ci_from(cleaned, "</title>", gt)?;
    let inner = cleaned.get(gt..close)?;
    let t = normalize_lines(&decode_entities(&strip_tags(inner))).join(" ");
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

/// Extraction result before classification and envelope assembly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedDoc {
    /// Document title (from `<title>`, or the fallback).
    pub title: String,
    /// Ordered sections with normalized text.
    pub sections: Vec<Section>,
    /// Total extracted text length; callers gate on this (REQ-D-004:
    /// unanalyzable inputs surface loudly).
    pub text_len: usize,
    /// Outbound http(s) links, deduplicated, Wayback-prefixed URLs
    /// unwrapped to their original targets (diff-runner reorganization
    /// resolution, ADR-0008 triage).
    pub links: Vec<String>,
}

/// Capture outbound http(s) links from cleaned HTML: deduplicated,
/// order-preserving, capped at 100. Wayback-prefixed captures unwrap to
/// the original target; anchors, relative URLs, mailto, and javascript
/// are skipped.
#[must_use]
pub fn extract_links(cleaned: &str) -> Vec<String> {
    let lower = cleaned.to_ascii_lowercase();
    let mut out: Vec<String> = Vec::new();
    let mut cursor = 0;
    while out.len() < 100 {
        let Some(start) = find_ci_from(cleaned, "<a ", cursor) else {
            break;
        };
        let Some(tag_close) = tag_end(cleaned, start) else {
            break;
        };
        let attrs = cleaned.get(start..tag_close).unwrap_or_default();
        cursor = tag_close;
        let lower_attrs = lower.get(start..tag_close).unwrap_or_default();
        let Some(href_rel) = lower_attrs.find("href=") else {
            continue;
        };
        let after_eq = &lower_attrs[href_rel + 5..];
        let quote = after_eq.chars().next();
        let (open_q, body_start) = match quote {
            Some(q) if q == '"' || q == '\'' => (q, href_rel + 6),
            _ => continue,
        };
        let raw = &attrs[body_start..];
        let Some(end_rel) = raw.find(open_q) else {
            continue;
        };
        let url = raw.get(0..end_rel).unwrap_or_default().trim();
        if let Some(link) = normalize_link(url) {
            if !out.contains(&link) {
                out.push(link);
            }
        }
    }
    out
}

/// Normalize one href into an outbound link, or reject it.
fn normalize_link(url: &str) -> Option<String> {
    let url = url.trim();
    if url.starts_with('#') || url.starts_with("mailto:") || url.starts_with("javascript:") {
        return None;
    }
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("https://web.archive.org/web/") {
        // unwrap the Wayback prefix: /web/<digits>/<original>
        let after = url.get("https://web.archive.org/web/".len()..)?;
        let original = after
            .find('/')
            .and_then(|p| after.get(p + 1..))
            .unwrap_or(after);
        return normalize_link(original);
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(String::from(url));
    }
    None // relative URLs cannot be resolved without the page origin
}

/// Clean raw HTML: comments, script/style/noscript, semantic noise
/// tags, and attribute-marked furniture blocks.
fn clean_html(html: &str) -> String {
    let s1 = remove_tag_blocks(html, "script");
    let s2 = remove_tag_blocks(&s1, "style");
    let s3 = remove_tag_blocks(&s2, "noscript");
    let s4 = remove_comments(&s3);
    let s5 = remove_tag_blocks(&s4, "nav");
    let s6 = remove_tag_blocks(&s5, "aside");
    let s7 = remove_tag_blocks(&s6, "footer");
    let s8 = remove_tag_blocks(&s7, "header");
    let s9 = remove_block_tags(&s8, "div", true);
    let s10 = remove_block_tags(&s9, "section", true);
    let s11 = remove_block_tags(&s10, "ul", true);
    remove_block_tags(&s11, "table", true)
}

/// Line-level archive chrome that survives tag stripping (Wayback's
/// rewrite wrapper markers leak as visible text when comment openers
/// are dropped by the malformed-pair cap).
const CHROME_MARKERS: &[&str] = &["Wayback Rewrite", "Skip to main content"];

/// Drop archive-chrome lines from extracted text.
fn scrub_chrome(text: &str) -> String {
    text.split('\n')
        .filter(|line| !CHROME_MARKERS.iter().any(|m| line.contains(m)))
        .collect::<Vec<&str>>()
        .join("\n")
}

/// Extract sections from HTML: the preamble becomes section 1 with the
/// document title as heading (when non-trivial); each `h1`/`h2`/`h3`
/// opens a new section. Body text is block-split, tag-stripped,
/// entity-decoded, whitespace-normalized (REQ-D-003 substring
/// invariant).
#[must_use]
pub fn extract_html(html: &str, title_fallback: &str) -> ExtractedDoc {
    let cleaned = clean_html(html);
    let title = extract_title(&cleaned).unwrap_or_else(|| String::from(title_fallback));
    let mut sections: Vec<Section> = Vec::new();
    for (heading, body) in segments(&cleaned) {
        let plain = scrub_chrome(&decode_entities(&strip_tags(&block_newlines(&body))));
        let text = normalize_lines(&plain).join("\n").trim().to_string();
        if text.len() < 20 {
            continue;
        }
        let resolved = if heading == "__preamble__" {
            if sections.is_empty() {
                title.clone()
            } else {
                continue;
            }
        } else {
            heading
        };
        sections.push(Section {
            id: format!("s{}", sections.len() + 1),
            heading: resolved,
            text,
            normative_sentences: Vec::new(),
        });
    }
    if sections.is_empty() {
        let plain = scrub_chrome(&decode_entities(&strip_tags(&cleaned)));
        let text = normalize_lines(&plain).join("\n").trim().to_string();
        sections.push(Section {
            id: String::from("s1"),
            heading: title.clone(),
            text,
            normative_sentences: Vec::new(),
        });
    }
    let text_len: usize = sections.iter().map(|s| s.text.len()).sum();
    let links = extract_links(&cleaned);
    ExtractedDoc {
        title,
        sections,
        text_len,
        links,
    }
}

/// Extract PDF bytes to a single section (PDF text layers carry no
/// reliable heading structure at this stage; ADR-0008 records the
/// limitation).
///
/// # Errors
///
/// Returns the `pdf_extract` error message when parsing fails; short
/// text layers surface as `Err("empty text layer; ...")` so scanned
/// PDFs are loud, never silently skipped (REQ-D-004).
pub fn extract_pdf(bytes: &[u8]) -> Result<ExtractedDoc, String> {
    let text = pdf_extract::extract_text_from_mem(bytes).map_err(|e| e.to_string())?;
    let body = normalize_lines(&decode_entities(&text))
        .join("\n")
        .trim()
        .to_string();
    let body_len = body.len();
    if body_len < 200 {
        return Err(String::from(
            "empty text layer; scanned PDFs are unanalyzable",
        ));
    }
    Ok(ExtractedDoc {
        title: String::from("PDF document"),
        sections: vec![Section {
            id: String::from("s1"),
            heading: String::from("PDF document"),
            text: body,
            normative_sentences: Vec::new(),
        }],
        text_len: body_len,
        links: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    #[test]
    fn extracts_sections_from_structured_html() {
        let html = "<html><head><title>Leave Policy</title><script>var x=1;</script></head>\
            <body><nav class=\"mainnav\"><ul><li>Home</li><li>Menu</li></ul></nav>\
            <h1>Scope</h1><p>This policy applies to all employees.</p>\
            <h2>Reporting</h2><p>Reports must be handled promptly. &amp; carefully</p>\
            <footer>copyright footer</footer></body></html>";
        let doc = extract_html(html, "fallback");
        assert_eq!(doc.title, "Leave Policy");
        assert_eq!(doc.sections.len(), 2);
        let first = doc.sections.first().expect("section 1 must exist");
        let second = doc.sections.get(1).expect("section 2 must exist");
        assert_eq!(first.heading, "Scope");
        assert!(first.text.contains("applies to all employees"));
        assert!(second.text.contains("handled promptly. & carefully"));
        let joined: String = doc
            .sections
            .iter()
            .map(|s| s.text.clone())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!joined.contains("copyright"));
        assert!(!joined.contains("Home"));
        assert!(!joined.contains("Menu"));
    }

    #[test]
    fn noise_divs_with_class_are_removed() {
        let html = "<body><div class=\"cookie-banner\"><p>Accept cookies now</p></div>\
            <p>Real content lives here and is long enough for the gate.</p></body>";
        let doc = extract_html(html, "t");
        let joined: String = doc
            .sections
            .iter()
            .map(|s| s.text.clone())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!joined.contains("Accept cookies"));
        assert!(joined.contains("Real content"));
    }

    #[test]
    fn numeric_entities_decode() {
        assert_eq!(decode_entities("&#39;"), "'");
        assert_eq!(decode_entities("&#x27;"), "'");
        assert_eq!(decode_entities("&#x1F600;"), "\u{1F600}");
        assert_eq!(decode_entities("&unknown;"), "&unknown;");
        assert_eq!(decode_entities("&#999999999999999;"), "&#999999999999999;");
    }

    #[test]
    fn unterminated_script_drops_remainder() {
        let html = "<p>Before <script>evil(</p>";
        let doc = extract_html(html, "t");
        let joined: String = doc
            .sections
            .iter()
            .map(|s| s.text.clone())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("Before"));
        assert!(!joined.contains("evil"));
    }

    #[test]
    fn short_documents_are_detectable() {
        let doc = extract_html("<p>tiny</p>", "t");
        assert!(doc.text_len < 200, "caller gates on text_len (REQ-D-004)");
    }

    #[test]
    fn extract_links_filters_and_unwraps_wayback() {
        let html = "<a href=\"https://example.com/rules\">Rules</a>\
            <a href=\"/relative\">rel</a>\
            <a href=\"mailto:x@y\">mail</a>\
            <a href=\"#top\">top</a>\
            <a href=\"https://web.archive.org/web/20260101/https://www.gov.uk/sibling\">sibling</a>\
            <a href=\"https://example.com/rules\">dup</a>";
        let links = extract_links(html);
        assert_eq!(
            links,
            vec![
                String::from("https://example.com/rules"),
                String::from("https://www.gov.uk/sibling")
            ]
        );
    }

    #[test]
    fn archive_chrome_lines_are_scrubbed() {
        let html = "<h1>Rules</h1><p>Real content about dismissal rules lives here.</p>\
            <p>End Wayback Rewrite JS Include -- Dismissal: your rights: Overview - GOV.UK \" Skip to main content</p>";
        let doc = extract_html(html, "t");
        let joined: String = doc
            .sections
            .iter()
            .map(|s| s.text.clone())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !joined.contains("Wayback Rewrite"),
            "chrome must be scrubbed"
        );
        assert!(!joined.contains("Skip to main content"));
        assert!(joined.contains("Real content"));
    }

    #[test]
    #[ignore = "manual probe against a saved Wayback capture"]
    fn probe_wayback_page() {
        let html =
            std::fs::read_to_string("/tmp/opencode/py-dom.html").expect("saved capture must exist");
        println!("probe: raw len={}", html.len());
        let s1 = remove_tag_blocks(&html, "script");
        println!("probe: after script: {}", s1.len());
        let s2 = remove_tag_blocks(&s1, "style");
        println!("probe: after style: {}", s2.len());
        let s3 = remove_tag_blocks(&s2, "noscript");
        println!("probe: after noscript: {}", s3.len());
        let s4 = remove_comments(&s3);
        println!("probe: after comments: {}", s4.len());
        let s5 = remove_tag_blocks(&s4, "nav");
        println!("probe: after nav: {}", s5.len());
        let s6 = remove_tag_blocks(&s5, "aside");
        println!("probe: after aside: {}", s6.len());
        let s7 = remove_tag_blocks(&s6, "footer");
        println!("probe: after footer: {}", s7.len());
        let s8 = remove_tag_blocks(&s7, "header");
        println!("probe: after header: {}", s8.len());
        let s9 = remove_block_tags(&s8, "div", true);
        println!("probe: after div: {}", s9.len());
        let s10 = remove_block_tags(&s9, "section", true);
        println!("probe: after section: {}", s10.len());
        let s11 = remove_block_tags(&s10, "ul", true);
        println!("probe: after ul: {}", s11.len());
        let s12 = remove_block_tags(&s11, "table", true);
        println!("probe: after table: {}", s12.len());
        let doc = extract_html(&html, "probe");
        println!(
            "probe: text_len={} sections={}",
            doc.text_len,
            doc.sections.len()
        );
    }
}
