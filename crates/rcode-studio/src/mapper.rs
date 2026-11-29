use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

const MAX_FILES: usize = 1500;
const MAX_DEPTH: usize = 10;
const MAX_FILE_BYTES: u64 = 256 * 1024;

/// Best-effort mapping from a Studio DOM selection back to source code.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SourceMatch {
    pub path: String,
    pub line: usize,
    pub score: u32,
    pub reason: String,
}

#[derive(Default)]
struct Signals {
    tag: String,
    id: Option<String>,
    test_id: Option<String>,
    aria_label: Option<String>,
    name: Option<String>,
    classes: Vec<String>,
    text_fragments: Vec<String>,
}

impl Signals {
    fn from_selection(selection: &crate::Selection) -> Option<Self> {
        let obj = selection.element.as_object()?;
        let tag = obj
            .get("tag")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let id = clean_opt(obj.get("id"));
        let test_id = clean_opt(obj.get("testId"));
        let aria_label = clean_opt(obj.get("ariaLabel"));
        let name = clean_opt(obj.get("name"));
        let classes = obj
            .get("classes")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|c| is_semantic_class(c))
                    .take(5)
                    .map(ToOwned::to_owned)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let text_fragments =
            extract_text_fragments(obj.get("text").and_then(Value::as_str).unwrap_or(""));

        let has_signal = id.is_some()
            || test_id.is_some()
            || aria_label.is_some()
            || name.is_some()
            || !classes.is_empty()
            || !text_fragments.is_empty();
        if !has_signal {
            return None;
        }
        Some(Self {
            tag,
            id,
            test_id,
            aria_label,
            name,
            classes,
            text_fragments,
        })
    }
}

fn clean_opt(val: Option<&Value>) -> Option<String> {
    val.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 120)
        .map(ToOwned::to_owned)
}

fn is_semantic_class(cls: &str) -> bool {
    if cls.len() < 3 || cls.len() > 64 {
        return false;
    }
    if cls.contains(':') || cls.contains('[') || cls.contains('/') {
        return false;
    }
    const NOISE_PREFIXES: &[&str] = &[
        "p-",
        "px-",
        "py-",
        "pt-",
        "pb-",
        "pl-",
        "pr-",
        "m-",
        "mx-",
        "my-",
        "mt-",
        "mb-",
        "ml-",
        "mr-",
        "w-",
        "h-",
        "min-",
        "max-",
        "text-",
        "bg-",
        "border-",
        "rounded",
        "flex",
        "grid",
        "gap-",
        "items-",
        "justify-",
        "col-",
        "row-",
        "space-",
        "z-",
        "top-",
        "left-",
        "right-",
        "bottom-",
        "inset-",
        "opacity-",
        "shadow",
        "transition",
        "duration-",
        "ease-",
    ];
    if NOISE_PREFIXES.iter().any(|p| cls.starts_with(p)) {
        return false;
    }
    !matches!(
        cls,
        "relative"
            | "absolute"
            | "fixed"
            | "sticky"
            | "block"
            | "inline"
            | "inline-block"
            | "hidden"
            | "active"
            | "open"
            | "selected"
            | "disabled"
    )
}

fn extract_text_fragments(text: &str) -> Vec<String> {
    let trimmed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.len() < 4 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let short: String = trimmed.chars().take(40).collect();
    if short.len() >= 4 {
        out.push(short);
    }
    if let Some(word) = trimmed
        .split_whitespace()
        .find(|w| w.len() >= 6 && w.chars().all(|c| c.is_alphanumeric() || c == '-'))
    {
        if !out.iter().any(|existing| existing == word) {
            out.push(word.to_string());
        }
    }
    out
}

/// Resolves the most likely source file and line inside `workspace` for a Studio selection.
pub fn locate_element(workspace: &Path, selection: &crate::Selection) -> Option<SourceMatch> {
    let signals = Signals::from_selection(selection)?;
    let root = workspace.canonicalize().ok()?;
    if !root.is_dir() {
        return None;
    }

    let mut files = Vec::new();
    collect_source_files(&root, &root, 0, &mut files);
    if files.is_empty() {
        return None;
    }

    let mut best: Option<SourceMatch> = None;
    for path in files {
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        if let Some((score, line, reason)) = score_file(&path, &content, &signals) {
            if score < 25 {
                continue;
            }
            let rel = path
                .strip_prefix(&root)
                .ok()
                .map(|p| p.to_string_lossy().replace('\\', "/"))?;
            let replace = match &best {
                None => true,
                Some(current) => score > current.score,
            };
            if replace {
                best = Some(SourceMatch {
                    path: rel,
                    line,
                    score,
                    reason,
                });
            }
        }
    }
    best
}

fn collect_source_files(root: &Path, dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_FILES {
            break;
        }
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            if matches!(
                name_str.as_ref(),
                "node_modules"
                    | "target"
                    | "dist"
                    | "build"
                    | ".next"
                    | ".nuxt"
                    | "coverage"
                    | "out"
            ) {
                continue;
            }
            collect_source_files(root, &path, depth + 1, out);
        } else if ft.is_file() && is_candidate_source(&path) {
            if let Ok(canon) = path.canonicalize() {
                if canon.starts_with(root) {
                    out.push(canon);
                }
            }
        }
    }
}

fn is_candidate_source(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("tsx" | "jsx" | "ts" | "js" | "svelte" | "vue" | "html" | "htm" | "rs" | "css")
    )
}

fn is_markup_or_component_file(path: &Path) -> bool {
    !matches!(path.extension().and_then(|e| e.to_str()), Some("css"))
}

fn score_file(path: &Path, content: &str, signals: &Signals) -> Option<(u32, usize, String)> {
    let mut best_line_score = 0u32;
    let mut best_line = 1usize;
    let mut best_reason = String::new();
    let mut file_bonus = 0u32;

    let open_tag = if !signals.tag.is_empty() {
        Some(format!("<{}", signals.tag))
    } else {
        None
    };
    if let Some(tag) = &open_tag {
        if content.contains(tag.as_str()) {
            file_bonus += 8;
        }
    }
    let markup = is_markup_or_component_file(path);

    for (idx, line) in content.lines().enumerate() {
        let mut line_score = 0u32;
        let mut reason: Option<String> = None;

        if let Some(test_id) = &signals.test_id {
            if contains_attr(line, "data-testid", test_id)
                || contains_attr(line, "data-test", test_id)
            {
                line_score += 120;
                reason.get_or_insert_with(|| format!("data-testid={test_id}"));
            } else if line.contains(test_id.as_str()) {
                line_score += 45;
                reason.get_or_insert_with(|| format!("testId token `{test_id}`"));
            }
        }

        if let Some(id) = &signals.id {
            if contains_attr(line, "id", id) {
                line_score += 95;
                reason.get_or_insert_with(|| format!("id=#{id}"));
            } else if !markup && line.contains(&format!("#{id}")) {
                line_score += 30;
                reason.get_or_insert_with(|| format!("CSS #{id}"));
            }
        }

        if let Some(aria) = &signals.aria_label {
            if contains_attr(line, "aria-label", aria) {
                line_score += 65;
                reason.get_or_insert_with(|| format!("aria-label=\"{aria}\""));
            }
        }

        if let Some(name) = &signals.name {
            if contains_attr(line, "name", name) {
                line_score += 40;
                reason.get_or_insert_with(|| format!("name=\"{name}\""));
            }
        }

        let mut cls_hits = 0u32;
        for cls in &signals.classes {
            if line.contains(cls.as_str()) {
                cls_hits += 1;
                line_score += if markup { 22 } else { 12 };
                reason.get_or_insert_with(|| format!("class .{cls}"));
            }
        }
        if cls_hits > 1 {
            line_score += 10;
        }

        for frag in &signals.text_fragments {
            if line.contains(frag.as_str()) {
                line_score += if open_tag.as_ref().is_some_and(|t| line.contains(t.as_str())) {
                    38
                } else {
                    24
                };
                reason.get_or_insert_with(|| format!("text \"{frag}\""));
                break;
            }
        }

        if line_score > 0 {
            if let Some(tag) = &open_tag {
                if line.contains(tag.as_str()) {
                    line_score += 12;
                }
            }
            if line_score > best_line_score {
                best_line_score = line_score;
                best_line = idx + 1;
                best_reason = reason.unwrap_or_else(|| "element match".into());
            }
        }
    }

    if best_line_score == 0 {
        return None;
    }
    Some((best_line_score + file_bonus, best_line, best_reason))
}

fn contains_attr(line: &str, attr: &str, value: &str) -> bool {
    let dq = format!("{attr}=\"{value}\"");
    let sq = format!("{attr}='{value}'");
    let jsx_dq = format!("{attr}={{\"{value}\"}}");
    line.contains(&dq) || line.contains(&sq) || line.contains(&jsx_dq)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maps_testid_and_class_back_to_source_line() {
        let dir = tempfile::tempdir().expect("tmp");
        let src = dir.path().join("src");
        fs::create_dir_all(&src).expect("src");
        fs::write(
            src.join("Hero.tsx"),
            "export function Hero() {\n  return (\n    <button data-testid=\"launch-btn\" class=\"cta-glow\">\n      Launch Kern\n    </button>\n  );\n}\n",
        )
        .expect("write");
        let selection = crate::Selection {
            url: "http://127.0.0.1:4000/".into(),
            element: json!({
                "tag": "button",
                "classes": ["cta-glow"],
                "testId": "launch-btn",
                "text": "Launch Kern"
            }),
            ..Default::default()
        };
        let found = locate_element(dir.path(), &selection).expect("match");
        assert_eq!(found.path, "src/Hero.tsx");
        assert_eq!(found.line, 3);
        assert!(found.reason.contains("launch-btn"));
    }
}
