use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=skills");

    let skills_root = Path::new("skills");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let compressed_root = out_dir.join("compressed");
    fs::create_dir_all(&compressed_root).expect("create compressed dir");

    #[derive(Clone)]
    struct FileEntry {
        rel_path: String,
        bin_path: PathBuf,
    }

    #[derive(Clone)]
    struct SkillEntry {
        category: String,
        slug: String,
        display_name: String,
        description: String,
        files: Vec<FileEntry>,
    }

    let mut skills: BTreeMap<(String, String), SkillEntry> = BTreeMap::new();
    let mut counter = 0usize;

    if skills_root.exists() {
        for cat_entry in sorted_dirs(skills_root) {
            let category = file_name_string(&cat_entry);
            for skill_entry in sorted_dirs(&cat_entry) {
                let slug = file_name_string(&skill_entry);
                let mut md_files = Vec::new();
                collect_markdown(&skill_entry, &skill_entry, &mut md_files);
                md_files.sort_by(|a, b| a.0.cmp(&b.0));

                let mut description = String::new();
                let mut frontmatter_name = String::new();
                if let Some((_, skill_md)) = md_files.iter().find(|(rel, _)| rel == "SKILL.md") {
                    if let Ok(text) = fs::read_to_string(skill_md) {
                        (frontmatter_name, description) = parse_frontmatter(&text);
                    }
                }
                if description.is_empty() {
                    description = format!("Built-in {slug} reference skill");
                }
                let display_name = humanize_slug(&slug, &frontmatter_name);

                let mut files = Vec::new();
                for (rel_path, abs_path) in md_files {
                    let raw = fs::read(&abs_path).expect("read skill markdown");
                    let deflated = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6);
                    counter += 1;
                    let bin_path = compressed_root.join(format!("skill_{counter}.zlib"));
                    fs::write(&bin_path, deflated).expect("write compressed skill file");
                    files.push(FileEntry { rel_path, bin_path });
                }

                skills.insert(
                    (category.clone(), slug.clone()),
                    SkillEntry {
                        category: category.clone(),
                        slug,
                        display_name,
                        description,
                        files,
                    },
                );
            }
        }
    }

    let mut code = String::from(
        "pub struct BundledFile {\n    pub path: &'static str,\n    pub zlib: &'static [u8],\n}\n\n\
         pub struct BundledSkill {\n    pub slug: &'static str,\n    pub category: &'static str,\n    \
         pub display_name: &'static str,\n    pub description: &'static str,\n    pub files: &'static [BundledFile],\n}\n\n\
         pub static BUNDLED_SKILLS: &[BundledSkill] = &[\n",
    );

    for skill in skills.values() {
        code.push_str("    BundledSkill {\n");
        code.push_str(&format!("        slug: {:?},\n", skill.slug));
        code.push_str(&format!("        category: {:?},\n", skill.category));
        code.push_str(&format!(
            "        display_name: {:?},\n",
            skill.display_name
        ));
        code.push_str(&format!("        description: {:?},\n", skill.description));
        code.push_str("        files: &[\n");
        for file in &skill.files {
            let abs = file
                .bin_path
                .canonicalize()
                .unwrap_or_else(|_| file.bin_path.clone());
            code.push_str(&format!(
                "            BundledFile {{ path: {:?}, zlib: include_bytes!({:?}) }},\n",
                file.rel_path,
                abs.to_string_lossy()
            ));
        }
        code.push_str("        ],\n");
        code.push_str("    },\n");
    }
    code.push_str("];\n");

    fs::write(out_dir.join("bundled_skills.rs"), code).expect("write bundled_skills.rs");
}

fn sorted_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    out.sort();
    out
}

fn file_name_string(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

fn collect_markdown(root: &Path, current: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_markdown(root, &path, out);
        } else if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("md") {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, path));
        }
    }
}

fn humanize_slug(slug: &str, frontmatter_name: &str) -> String {
    match slug {
        "rea" => return "Reverse Engineering Methodology".to_string(),
        "apple" => return "Apple Human Interface Guidelines".to_string(),
        "impeccable" => return "Impeccable UI Craft".to_string(),
        "modern-web-guidance" => return "Modern Web Platform Guidance".to_string(),
        "design-taste-frontend" => return "Taste Frontend Craft".to_string(),
        _ => {}
    }
    let source = if !frontmatter_name.is_empty()
        && !frontmatter_name.eq_ignore_ascii_case("reverse-engineer-anything")
    {
        frontmatter_name
    } else {
        slug
    };
    source
        .split('-')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_frontmatter(text: &str) -> (String, String) {
    let trimmed = text.trim_start_matches('\u{feff}');
    let Some(rest) = trimmed.strip_prefix("---") else {
        return (String::new(), String::new());
    };
    let Some((header, _)) = rest.split_once("\n---") else {
        return (String::new(), String::new());
    };
    let mut name = String::new();
    let mut description = String::new();
    let mut collecting_desc = false;
    let mut block_scalar = false;

    for line in header.lines() {
        if collecting_desc {
            let is_indented =
                line.starts_with(' ') || line.starts_with('\t') || line.trim().is_empty();
            if is_indented {
                let piece = line.trim();
                if !piece.is_empty() {
                    if !description.is_empty() {
                        description.push(' ');
                    }
                    description.push_str(piece);
                }
                continue;
            }
            collecting_desc = false;
            block_scalar = false;
        }
        if let Some(val) = line.strip_prefix("name:") {
            name = strip_quotes(val.trim()).to_string();
        } else if let Some(val) = line.strip_prefix("description:") {
            let v = val.trim();
            if v == ">-" || v == ">" || v == "|-" || v == "|" || v.is_empty() {
                collecting_desc = true;
                block_scalar = true;
            } else {
                description = strip_quotes(v).to_string();
                collecting_desc = !v.ends_with('"') && !v.ends_with('\'') && !block_scalar;
            }
        }
    }
    if description.len() > 240 {
        let mut cut = 237;
        while !description.is_char_boundary(cut) {
            cut -= 1;
        }
        description.truncate(cut);
        description.push_str("...");
    }
    (name, description)
}

fn strip_quotes(s: &str) -> &str {
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        &s[1..s.len() - 1]
    } else {
        s
    }
}
