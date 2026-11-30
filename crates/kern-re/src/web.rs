//! Clean-room safe website & web-app study: SSRF-hardened HTTP fetch, HTML + same-origin JS
//! bundle AST analysis, visual palette/font extraction, optional headless Chromium screenshot, and
//! Study -> Build -> Check expectation seeding.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use base64::Engine as _;
use craft_anything_analysis::js_app::{
    analyze_application, AppFile, AppGraph, AppInput, AppOptions,
};
use craft_anything_analysis::js_ledger::candidate_expectations;
use craft_anything_js::html::scan_html;
use serde_json::{json, Value};
use tokio::process::Command;
use url::Url;

use crate::engines::detect_engines;
use crate::error::{ReError, ReResult};
use crate::types::{ReMode, StudyReport};

const MAX_HTML_BYTES: usize = 3 * 1024 * 1024;
const MAX_SCRIPT_COUNT: usize = 8;
const MAX_SCRIPT_BYTES: usize = 2 * 1024 * 1024;

fn is_disallowed_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_disallowed_v4(v4),
        IpAddr::V6(v6) => is_disallowed_v6(v6),
    }
}

fn is_disallowed_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_broadcast()
        || (o[0] == 100 && (64..=127).contains(&o[1]))
        || o[0] == 0
}

fn is_disallowed_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_disallowed_v4(v4);
    }
    let seg0 = ip.segments()[0];
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (seg0 & 0xfe00) == 0xfc00
        || (seg0 & 0xffc0) == 0xfe80
}

/// Validate that a URL is `http`/`https`, has no embedded credentials, and does not resolve to
/// loopback, private, link-local, or multicast addresses.
pub async fn validate_public_url(raw: &str) -> ReResult<Url> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err(ReError::InvalidInput(
            "URL cannot be empty or contain control characters".into(),
        ));
    }
    let parsed =
        Url::parse(trimmed).map_err(|e| ReError::InvalidInput(format!("invalid URL: {e}")))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(ReError::Security(
            "only http and https URLs are allowed".into(),
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(ReError::Security(
            "URLs with embedded credentials are not allowed".into(),
        ));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| ReError::InvalidInput("URL must have a host".into()))?;
    if host.eq_ignore_ascii_case("localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return Err(ReError::Security(format!(
            "refusing local hostname '{host}'"
        )));
    }
    let port = parsed.port_or_known_default().unwrap_or(443);
    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_disallowed_ip(ip) {
            return Err(ReError::Security(format!(
                "refusing private or loopback IP {ip}"
            )));
        }
        return Ok(parsed);
    }

    let addrs = tokio::net::lookup_host((host, port))
        .await
        .map_err(|e| ReError::InvalidInput(format!("DNS lookup failed for {host}: {e}")))?;
    let mut count = 0usize;
    for addr in addrs {
        count += 1;
        if is_disallowed_ip(addr.ip()) {
            return Err(ReError::Security(format!(
                "resolved address {} is private, loopback, or reserved",
                addr.ip()
            )));
        }
    }
    if count == 0 {
        return Err(ReError::InvalidInput(format!(
            "no addresses resolved for {host}"
        )));
    }
    Ok(parsed)
}

#[allow(clippy::too_many_arguments)]
/// Analyse already-fetched HTML & optional fetched JS scripts offline (pure Rust, zero network).
pub fn analyze_web_snapshot(
    study_id: &str,
    url: &str,
    final_url: &str,
    status: u16,
    html: &str,
    extra_scripts: Vec<(String, String)>,
    mode: ReMode,
    screenshot_path: Option<String>,
    screenshot_base64: Option<String>,
) -> StudyReport {
    let html_facts = scan_html(html);
    let title = extract_title(html).unwrap_or_else(|| final_url.to_string());
    let description =
        extract_meta(html, "description").or_else(|| extract_meta(html, "og:description"));
    let stylesheets = extract_links_rel(html, "stylesheet");
    let dom_headings = extract_headings(html, 16);
    let colors_detected = extract_hex_colors(html, 16);
    let fonts_detected = extract_fonts(html);

    let mut files = vec![AppFile {
        path: "index.html".into(),
        bytes: html.as_bytes().to_vec(),
    }];
    let mut listing = vec![("index.html".to_string(), html.len() as u64)];
    for (idx, (path, content)) in extra_scripts.into_iter().enumerate() {
        let rel = if path.trim().is_empty() {
            format!("scripts/bundle_{idx}.js")
        } else {
            path
        };
        listing.push((rel.clone(), content.len() as u64));
        files.push(AppFile {
            path: rel,
            bytes: content.into_bytes(),
        });
    }

    let input = AppInput {
        label: final_url.to_string(),
        format: "website".to_string(),
        files,
        listing,
        notes: Vec::new(),
    };
    let graph: AppGraph =
        analyze_application(&input, &AppOptions::default(), &|| false).unwrap_or_default();

    let mut frameworks = BTreeSet::new();
    for b in &graph.bundlers {
        frameworks.insert(b.clone());
    }
    for v in &graph.vendors {
        if let Some(name) = v.get("name").and_then(Value::as_str) {
            frameworks.insert(name.to_string());
        }
    }
    detect_html_frameworks(html, &mut frameworks);

    let expectations: Vec<Value> = candidate_expectations(&graph)
        .into_iter()
        .take(32)
        .filter_map(|e| serde_json::to_value(e).ok())
        .collect();

    let script_urls: Vec<String> = html_facts
        .scripts
        .iter()
        .filter_map(|s| s.src.clone())
        .collect();
    let mut notes = Vec::new();
    if html_facts.scripts.len() > MAX_SCRIPT_COUNT {
        notes.push(format!(
            "Page references {} external scripts; analyzed index + first {} same-origin scripts.",
            html_facts.scripts.len(),
            MAX_SCRIPT_COUNT
        ));
    }
    if graph.app_kind != "unknown" {
        notes.push(format!(
            "Detected JS application profile: {}",
            graph.app_kind
        ));
    }

    let created_at = chrono::Utc::now().timestamp_millis();
    StudyReport {
        id: study_id.to_string(),
        url: url.to_string(),
        final_url: final_url.to_string(),
        status,
        title,
        description,
        mode,
        frameworks: frameworks.into_iter().collect(),
        stylesheets,
        script_urls,
        endpoints: graph.endpoints.into_iter().take(64).collect(),
        routes: graph.routes.into_iter().take(64).collect(),
        api_operations: graph.api_operations.into_iter().take(64).collect(),
        dom_headings,
        colors_detected,
        fonts_detected,
        screenshot_path,
        screenshot_base64,
        expectations,
        notes,
        target_id: None,
        created_at,
    }
}

/// Fetch a public webpage cleanly, analyze HTML + same-origin scripts, and optionally capture a
/// viewport screenshot via local headless Chromium if installed.
pub async fn study_website(
    raw_url: &str,
    study_dir: &Path,
    mode: ReMode,
    capture_screenshot: bool,
) -> ReResult<StudyReport> {
    let parsed = validate_public_url(raw_url).await?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Kern-CleanRoom-Study/1.0")
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| ReError::InvalidInput(format!("http client init failed: {e}")))?;

    let mut current = parsed.clone();
    let mut hops = 0usize;
    let resp = loop {
        let r = client
            .get(current.clone())
            .send()
            .await
            .map_err(|e| ReError::InvalidInput(format!("failed to fetch {}: {e}", current)))?;
        if r.status().is_redirection() && hops < 4 {
            if let Some(loc) = r
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
            {
                let next = current
                    .join(loc)
                    .map_err(|e| ReError::InvalidInput(format!("bad redirect location: {e}")))?;
                current = validate_public_url(next.as_str()).await?;
                hops += 1;
                continue;
            }
        }
        break r;
    };

    let status = resp.status().as_u16();
    let final_url = resp.url().clone();
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| ReError::InvalidInput(format!("failed reading response body: {e}")))?;
    let clipped = &bytes[..bytes.len().min(MAX_HTML_BYTES)];
    let html = String::from_utf8_lossy(clipped).into_owned();

    let html_facts = scan_html(&html);
    let mut extra_scripts = Vec::new();
    let origin = final_url.origin();
    for (idx, script) in html_facts.scripts.iter().take(MAX_SCRIPT_COUNT).enumerate() {
        let Some(src) = script.src.as_deref() else {
            continue;
        };
        let Ok(resolved) = final_url.join(src) else {
            continue;
        };
        if resolved.origin() != origin {
            continue;
        }
        if validate_public_url(resolved.as_str()).await.is_err() {
            continue;
        }
        if let Ok(sr) = client.get(resolved.clone()).send().await {
            if sr.status().is_success() {
                if let Ok(sb) = sr.bytes().await {
                    let s_slice = &sb[..sb.len().min(MAX_SCRIPT_BYTES)];
                    let rel_path = resolved.path().trim_start_matches('/');
                    let name = if rel_path.is_empty() {
                        format!("script_{idx}.js")
                    } else {
                        format!("web/{rel_path}")
                    };
                    extra_scripts.push((name, String::from_utf8_lossy(s_slice).into_owned()));
                }
            }
        }
    }

    let study_id = format!("st_{}", ulid::Ulid::new());
    let mut screenshot_path = None;
    let mut screenshot_base64 = None;
    if capture_screenshot {
        if let Some((saved_path, b64)) =
            try_chromium_screenshot(&final_url, study_dir, &study_id).await
        {
            screenshot_path = Some(saved_path);
            screenshot_base64 = Some(b64);
        }
    }

    Ok(analyze_web_snapshot(
        &study_id,
        raw_url,
        final_url.as_str(),
        status,
        &html,
        extra_scripts,
        mode,
        screenshot_path,
        screenshot_base64,
    ))
}

async fn try_chromium_screenshot(
    url: &Url,
    study_dir: &Path,
    study_id: &str,
) -> Option<(String, String)> {
    let engines = tokio::task::spawn_blocking(detect_engines).await.ok()?;
    let browser = engines
        .into_iter()
        .find(|e| e.id == "chromium" && e.available)?
        .path?;
    let _ = std::fs::create_dir_all(study_dir);
    let out_file = study_dir.join(format!("{study_id}.png"));
    let screenshot_arg = format!("--screenshot={}", out_file.display());

    let output = tokio::time::timeout(
        Duration::from_secs(12),
        Command::new(browser)
            .args([
                "--headless=new",
                "--disable-gpu",
                "--hide-scrollbars",
                "--window-size=1280,800",
                "--virtual-time-budget=3000",
                &screenshot_arg,
                url.as_str(),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;

    if !output.status.success() || !out_file.is_file() {
        return None;
    }
    let png = std::fs::read(&out_file).ok()?;
    if png.len() > 4 * 1024 * 1024 {
        return Some((out_file.to_string_lossy().into_owned(), String::new()));
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    Some((out_file.to_string_lossy().into_owned(), b64))
}

fn extract_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<title")?;
    let gt = lower[start..].find('>')? + start + 1;
    let end = lower[gt..].find("</title>")? + gt;
    let title = html[gt..end].trim();
    (!title.is_empty()).then(|| title.chars().take(180).collect())
}

fn extract_meta(html: &str, name: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let needle_a = format!("name=\"{}\"", name.to_ascii_lowercase());
    let needle_b = format!("property=\"{}\"", name.to_ascii_lowercase());
    let mut pos = 0usize;
    while let Some(meta_rel) = lower[pos..].find("<meta") {
        let abs = pos + meta_rel;
        let Some(tag_end_rel) = lower[abs..].find('>') else {
            break;
        };
        let tag = &html[abs..abs + tag_end_rel + 1];
        let tag_l = tag.to_ascii_lowercase();
        if tag_l.contains(&needle_a) || tag_l.contains(&needle_b) {
            if let Some(c) = extract_attr(tag, "content") {
                return Some(c.chars().take(240).collect());
            }
        }
        pos = abs + tag_end_rel + 1;
    }
    None
}

fn extract_attr(tag: &str, attr: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let pat = format!("{attr}=");
    let idx = lower.find(&pat)? + pat.len();
    let rest = tag[idx..].trim_start();
    let quote = rest.as_bytes().first().copied()?;
    if quote == b'"' || quote == b'\'' {
        let inner = &rest[1..];
        let end = inner.find(quote as char)?;
        Some(inner[..end].trim().to_string())
    } else {
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(rest.len());
        Some(rest[..end].trim().to_string())
    }
}

fn extract_links_rel(html: &str, rel_target: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut pos = 0usize;
    while let Some(rel_idx) = lower[pos..].find("<link") {
        let abs = pos + rel_idx;
        let Some(end_rel) = lower[abs..].find('>') else {
            break;
        };
        let tag = &html[abs..abs + end_rel + 1];
        if extract_attr(tag, "rel").as_deref() == Some(rel_target) {
            if let Some(href) = extract_attr(tag, "href") {
                if out.len() < 32 {
                    out.push(href);
                }
            }
        }
        pos = abs + end_rel + 1;
    }
    out
}

fn extract_headings(html: &str, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    let lower = html.to_ascii_lowercase();
    for tag in ["<h1", "<h2", "<h3"] {
        let mut pos = 0usize;
        while out.len() < limit {
            let Some(rel) = lower[pos..].find(tag) else {
                break;
            };
            let abs = pos + rel;
            let Some(gt) = lower[abs..].find('>') else {
                break;
            };
            let close_tag = format!("</{}>", &tag[1..]);
            let body_start = abs + gt + 1;
            let Some(close_rel) = lower[body_start..].find(&close_tag) else {
                break;
            };
            let clean = strip_tags(&html[body_start..body_start + close_rel]);
            if !clean.is_empty() {
                out.push(clean.chars().take(140).collect());
            }
            pos = body_start + close_rel + close_tag.len();
        }
    }
    out
}

fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside = false;
    for ch in s.chars() {
        match ch {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extract_hex_colors(html: &str, limit: usize) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let bytes = html.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && seen.len() < limit {
        if bytes[i] == b'#' {
            let mut len = 0usize;
            while i + 1 + len < bytes.len() && bytes[i + 1 + len].is_ascii_hexdigit() && len < 8 {
                len += 1;
            }
            if matches!(len, 3 | 6 | 8) {
                if let Ok(hex) = std::str::from_utf8(&bytes[i..i + 1 + len]) {
                    seen.insert(hex.to_ascii_lowercase());
                }
            }
            i += 1 + len;
        } else {
            i += 1;
        }
    }
    seen.into_iter().collect()
}

fn extract_fonts(html: &str) -> Vec<String> {
    let mut fonts = BTreeSet::new();
    let lower = html.to_ascii_lowercase();
    for needle in [
        ("Inter", "inter"),
        ("Geist", "geist"),
        ("JetBrains Mono", "jetbrains"),
        ("Fira Code", "fira"),
        ("Space Grotesk", "space grotesk"),
        ("Plus Jakarta Sans", "jakarta"),
        ("IBM Plex", "ibm plex"),
        ("Roboto", "roboto"),
        ("SF Pro", "sf pro"),
    ] {
        if lower.contains(needle.1) {
            fonts.insert(needle.0.to_string());
        }
    }
    fonts.into_iter().collect()
}

fn detect_html_frameworks(html: &str, out: &mut BTreeSet<String>) {
    let lower = html.to_ascii_lowercase();
    for (label, sig) in [
        ("Next.js", "__next_data__"),
        ("Next.js", "/_next/static"),
        ("Nuxt", "__nuxt"),
        ("Astro", "astro-island"),
        ("SvelteKit", "__sveltekit"),
        ("Vite", "/@vite/client"),
        ("Tailwind CSS", "--tw-"),
        ("React", "data-reactroot"),
    ] {
        if lower.contains(sig) {
            out.insert(label.to_string());
        }
    }
}

pub fn study_summary(report: &StudyReport) -> Value {
    json!({
        "id": report.id,
        "url": report.url,
        "title": report.title,
        "framework": report.frameworks,
        "scriptsCount": report.script_urls.len(),
        "endpointsCount": report.endpoints.len(),
        "screenshotPath": report.screenshot_path,
        "createdAt": report.created_at,
    })
}
