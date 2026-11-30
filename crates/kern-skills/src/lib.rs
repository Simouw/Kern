//! Built-in skills catalog bundled inside Kern's internal MCP server.
//!
//! Includes reverse engineering workflow instructions (REA) and third-party
//! UI, layout, accessibility, typography, color, and motion skills, stored
//! zlib-compressed at compile time and loaded on demand (progressive disclosure).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

include!(concat!(env!("OUT_DIR"), "/bundled_skills.rs"));

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SkillSummary {
    pub slug: String,
    pub display_name: String,
    pub category: String,
    pub description: String,
    pub source: String,
    pub file_count: usize,
    pub files: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillDocument {
    pub slug: String,
    pub display_name: String,
    pub category: String,
    pub path: String,
    pub source: String,
    pub content: String,
    pub truncated: bool,
    pub available_files: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSearchMatch {
    pub slug: String,
    pub display_name: String,
    pub category: String,
    pub path: String,
    pub snippet: String,
    pub score: usize,
}

fn normalize_slug(raw: &str) -> &str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "rea" | "reverse-engineer-anything" | "reverse-engineering" | "re" => "rea",
        _ => raw.trim(),
    }
}

fn decompress_file(file: &BundledFile) -> Result<String, String> {
    let bytes = miniz_oxide::inflate::decompress_to_vec_zlib(file.zlib)
        .map_err(|err| format!("failed to decompress {}: {err:?}", file.path))?;
    String::from_utf8(bytes).map_err(|err| format!("invalid UTF-8 in {}: {err}", file.path))
}

/// Returns all built-in skills shipped inside Kern.
pub fn builtin_skills() -> Vec<SkillSummary> {
    BUNDLED_SKILLS
        .iter()
        .map(|s| SkillSummary {
            slug: s.slug.to_string(),
            display_name: s.display_name.to_string(),
            category: s.category.to_string(),
            description: s.description.to_string(),
            source: "builtin".to_string(),
            file_count: s.files.len(),
            files: s.files.iter().map(|f| f.path.to_string()).collect(),
        })
        .collect()
}

/// Lists built-in skills plus optional workspace/user-local skills, filtered by
/// optional category (`"ui"`, `"re"`, `"local"`) and query substring.
pub fn list_skills(
    category: Option<&str>,
    query: Option<&str>,
    extra_dirs: &[PathBuf],
) -> Vec<SkillSummary> {
    let mut map: BTreeMap<String, SkillSummary> = BTreeMap::new();
    for item in builtin_skills() {
        map.insert(item.slug.clone(), item);
    }
    for item in scan_disk_skills(extra_dirs) {
        map.entry(item.slug.clone()).or_insert(item);
    }

    let cat_filter = category
        .map(str::trim)
        .filter(|c| !c.is_empty() && !c.eq_ignore_ascii_case("all"))
        .map(str::to_ascii_lowercase);
    let q_filter = query
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(str::to_ascii_lowercase);

    map.into_values()
        .filter(|skill| {
            if let Some(cat) = &cat_filter {
                if !skill.category.eq_ignore_ascii_case(cat) {
                    return false;
                }
            }
            if let Some(q) = &q_filter {
                let hay = format!(
                    "{} {} {}",
                    skill.slug, skill.display_name, skill.description
                )
                .to_ascii_lowercase();
                if !hay.contains(q) {
                    return false;
                }
            }
            true
        })
        .collect()
}

/// Loads `SKILL.md` (default) or a relative reference file for a skill.
pub fn read_skill(
    slug: &str,
    reference_path: Option<&str>,
    max_chars: Option<usize>,
    extra_dirs: &[PathBuf],
) -> Result<SkillDocument, String> {
    let normalized = normalize_slug(slug);
    let rel_path = sanitize_relative_path(reference_path.unwrap_or("SKILL.md"))?;

    if let Some(bundled) = BUNDLED_SKILLS
        .iter()
        .find(|s| s.slug.eq_ignore_ascii_case(normalized))
    {
        let file = bundled
            .files
            .iter()
            .find(|f| f.path == rel_path)
            .or_else(|| {
                bundled
                    .files
                    .iter()
                    .find(|f| f.path.eq_ignore_ascii_case(&rel_path))
            })
            .ok_or_else(|| {
                let sample: Vec<&str> = bundled.files.iter().take(25).map(|f| f.path).collect();
                format!(
                    "reference `{rel_path}` not found in skill `{}`; available: {}",
                    bundled.slug,
                    sample.join(", ")
                )
            })?;
        let raw = decompress_file(file)?;
        let (content, truncated) = apply_char_cap(raw, max_chars.unwrap_or(48_000));
        return Ok(SkillDocument {
            slug: bundled.slug.to_string(),
            display_name: bundled.display_name.to_string(),
            category: bundled.category.to_string(),
            path: file.path.to_string(),
            source: "builtin".to_string(),
            content,
            truncated,
            available_files: bundled.files.iter().map(|f| f.path.to_string()).collect(),
        });
    }

    // Fallback to disk skills if slug is user-installed locally.
    for root in extra_dirs {
        let candidate_dir = root.join(slug.trim());
        if candidate_dir.is_dir() {
            let target = candidate_dir.join(&rel_path);
            let canonical_dir = candidate_dir
                .canonicalize()
                .map_err(|e| format!("cannot access skill dir: {e}"))?;
            let canonical_file = target
                .canonicalize()
                .map_err(|_| format!("reference `{rel_path}` not found in local skill `{slug}`"))?;
            if !canonical_file.starts_with(&canonical_dir) {
                return Err("path escapes skill directory".to_string());
            }
            let raw = fs::read_to_string(&canonical_file)
                .map_err(|e| format!("failed to read `{rel_path}`: {e}"))?;
            let (content, truncated) = apply_char_cap(raw, max_chars.unwrap_or(48_000));
            let available_files = collect_disk_md_paths(&canonical_dir);
            return Ok(SkillDocument {
                slug: slug.trim().to_string(),
                display_name: slug.trim().to_string(),
                category: "local".to_string(),
                path: rel_path,
                source: canonical_dir.to_string_lossy().to_string(),
                content,
                truncated,
                available_files,
            });
        }
    }

    Err(format!(
        "skill `{slug}` not found; call `kern_skills_list` to inspect available skills"
    ))
}

/// Keyword search across bundled skill titles, descriptions, filenames, and bodies.
pub fn search_skills(query: &str, category: Option<&str>, limit: usize) -> Vec<SkillSearchMatch> {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|w| w.trim().to_ascii_lowercase())
        .filter(|w| w.len() >= 2)
        .collect();
    if terms.is_empty() {
        return Vec::new();
    }

    let cat_filter = category
        .map(str::trim)
        .filter(|c| !c.is_empty() && !c.eq_ignore_ascii_case("all"))
        .map(str::to_ascii_lowercase);

    let mut hits = Vec::new();
    for skill in BUNDLED_SKILLS {
        if let Some(cat) = &cat_filter {
            if !skill.category.eq_ignore_ascii_case(cat) {
                continue;
            }
        }
        for file in skill.files {
            let Ok(body) = decompress_file(file) else {
                continue;
            };
            let body_lower = body.to_ascii_lowercase();
            let path_lower = file.path.to_ascii_lowercase();
            let slug_lower = skill.slug.to_ascii_lowercase();

            let mut score = 0usize;
            for term in &terms {
                if slug_lower.contains(term) {
                    score += 8;
                }
                if path_lower.contains(term) {
                    score += 5;
                }
                if body_lower.contains(term) {
                    score += 2;
                }
            }
            if score == 0 {
                continue;
            }
            let snippet = extract_snippet(&body, &terms);
            hits.push(SkillSearchMatch {
                slug: skill.slug.to_string(),
                display_name: skill.display_name.to_string(),
                category: skill.category.to_string(),
                path: file.path.to_string(),
                snippet,
                score,
            });
        }
    }

    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.slug.cmp(&b.slug)));
    hits.truncate(limit.clamp(1, 30));
    hits
}

/// Compact summary for agent system prompts (progressive disclosure).
pub fn catalog_prompt_summary() -> String {
    let mut re = Vec::new();
    let mut ui = Vec::new();
    for s in BUNDLED_SKILLS {
        if s.category == "re" {
            re.push(s.slug);
        } else {
            ui.push(s.slug);
        }
    }
    format!(
        "Built-in Kern MCP Skills active (`kern_skills_list`, `kern_skill_load`, `kern_skills_search`): \
         Reverse Engineering methodology (`{}`) and {} UI/UX craft skills ({}). \
         Load relevant skills on demand with `kern_skill_load` before doing reverse engineering or non-trivial UI/animation/accessibility work.",
        re.join(", "),
        ui.len(),
        ui.join(", ")
    )
}

/// Counts bundled skills by `(total, re, ui)`.
pub fn builtin_counts() -> (usize, usize, usize) {
    let total = BUNDLED_SKILLS.len();
    let re = BUNDLED_SKILLS.iter().filter(|s| s.category == "re").count();
    let ui = total.saturating_sub(re);
    (total, re, ui)
}

fn sanitize_relative_path(raw: &str) -> Result<String, String> {
    let normalized = raw.trim().replace('\\', "/");
    let candidate = if normalized.is_empty() {
        "SKILL.md"
    } else {
        normalized.as_str()
    };
    let path = Path::new(candidate);
    let mut clean = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Normal(part) => clean.push(part.to_string_lossy().to_string()),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("invalid skill path: {raw}"));
            }
        }
    }
    if clean.is_empty() {
        Ok("SKILL.md".to_string())
    } else {
        Ok(clean.join("/"))
    }
}

fn apply_char_cap(mut content: String, cap: usize) -> (String, bool) {
    if content.chars().count() <= cap {
        return (content, false);
    }
    let mut byte_idx = 0;
    for (chars, (idx, _)) in content.char_indices().enumerate() {
        if chars >= cap {
            byte_idx = idx;
            break;
        }
    }
    content.truncate(byte_idx);
    content.push_str("\n\n...[truncated]");
    (content, true)
}

fn extract_snippet(body: &str, terms: &[String]) -> String {
    let lower = body.to_ascii_lowercase();
    let pos = terms
        .iter()
        .filter_map(|t| lower.find(t.as_str()))
        .min()
        .unwrap_or(0);
    let start_byte = floor_char_boundary(body, pos.saturating_sub(60));
    let end_byte = ceil_char_boundary(body, (pos + 180).min(body.len()));
    body[start_byte..end_byte]
        .replace('\n', " ")
        .trim()
        .to_string()
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn ceil_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

fn scan_disk_skills(dirs: &[PathBuf]) -> Vec<SkillSummary> {
    let mut found = Vec::new();
    for root in dirs {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let skill_md = path.join("SKILL.md");
            if !skill_md.is_file() {
                continue;
            }
            let slug = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let text = fs::read_to_string(&skill_md).unwrap_or_default();
            let desc = text
                .lines()
                .find(|l| l.starts_with("description:"))
                .map(|l| {
                    l.trim_start_matches("description:")
                        .trim()
                        .trim_matches('"')
                })
                .filter(|d| !d.is_empty())
                .unwrap_or("Local workspace skill")
                .to_string();
            let files = collect_disk_md_paths(&path);
            found.push(SkillSummary {
                slug: slug.clone(),
                display_name: slug,
                category: "local".to_string(),
                description: desc,
                source: path.to_string_lossy().to_string(),
                file_count: files.len(),
                files,
            });
        }
    }
    found
}

fn collect_disk_md_paths(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    fn walk(base: &Path, cur: &Path, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(cur) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("md") {
                let rel = p
                    .strip_prefix(base)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push(rel);
            }
        }
    }
    walk(root, root, &mut files);
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_skills_cover_rea_and_ui_catalog() {
        let skills = builtin_skills();
        assert!(
            skills.len() >= 35,
            "expected bundled skills, got {}",
            skills.len()
        );
        assert!(skills.iter().any(|s| s.slug == "rea" && s.category == "re"));
        assert!(skills
            .iter()
            .any(|s| s.slug == "impeccable" && s.category == "ui"));
        assert!(skills
            .iter()
            .any(|s| s.slug == "apple" && s.category == "ui"));
        assert!(skills
            .iter()
            .any(|s| s.slug == "modern-web-guidance" && s.category == "ui"));
    }

    #[test]
    fn reads_rea_and_nested_references_and_blocks_traversal() {
        let doc = read_skill("reverse-engineer-anything", None, None, &[]).expect("rea alias");
        assert_eq!(doc.slug, "rea");
        assert!(doc.content.contains("REA"));

        let apple_doc = read_skill("apple", Some("references/cross-platform.md"), None, &[])
            .expect("nested apple reference");
        assert!(apple_doc.content.contains("Apple") || !apple_doc.content.is_empty());

        let traversal = read_skill("apple", Some("../../etc/passwd"), None, &[]);
        assert!(traversal.is_err());
    }

    #[test]
    fn searches_across_ui_and_re_skills() {
        let hits = search_skills("popover manual", Some("ui"), 5);
        assert!(!hits.is_empty());
    }
}
