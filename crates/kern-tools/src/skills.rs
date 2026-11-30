//! Built-in tools for Kern's internal skills catalog (`rea` + third-party UI skills).
//!
//! All skills are compiled into the binary (and supplemented by workspace-local
//! skill folders when present) and loaded on demand so system prompts stay compact.

use std::path::PathBuf;

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::{arg_opt_str, arg_str, arg_u64, Tool, ToolContext, ToolError, ToolOutput};

pub struct SkillsListTool;
pub struct SkillLoadTool;
pub struct SkillsSearchTool;

fn extra_skill_dirs(workspace: &std::path::Path) -> Vec<PathBuf> {
    let mut dirs = vec![
        workspace.join(".kern/skills"),
        workspace.join(".agents/skills"),
    ];
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        dirs.push(home.join(".agents/skills"));
        dirs.push(home.join(".config/kern/skills"));
    }
    dirs
}

#[async_trait]
impl Tool for SkillsListTool {
    fn name(&self) -> &str {
        "kern_skills_list"
    }

    fn description(&self) -> &str {
        "List Kern's built-in internal MCP skills (reverse engineering methodology and UI/UX engineering guides) plus local workspace skills. Optional `category` (`ui`, `re`, `local`, `all`) and `query` filter."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "category": {"type": "string", "description": "Filter by category: `ui`, `re`, `local`, or `all`."},
                "query": {"type": "string", "description": "Optional search filter on skill name or description."}
            },
            "additionalProperties": false
        })
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        ctx.check_cancelled()?;
        let category = arg_opt_str(&args, "category")?;
        let query = arg_opt_str(&args, "query")?;
        let dirs = extra_skill_dirs(&ctx.workspace);
        let skills = kern_skills::list_skills(category.as_deref(), query.as_deref(), &dirs);

        let lines: Vec<String> = skills
            .iter()
            .map(|s| {
                format!(
                    "- `{}` [{} · {} · {} files]: {}",
                    s.slug, s.category, s.source, s.file_count, s.description
                )
            })
            .collect();
        let output = if lines.is_empty() {
            "No matching skills found.".to_string()
        } else {
            lines.join("\n")
        };

        Ok(ToolOutput {
            title: format!("Internal MCP skills · {}", skills.len()),
            output,
            metadata: json!({
                "count": skills.len(),
                "skills": skills,
            }),
        })
    }
}

#[async_trait]
impl Tool for SkillLoadTool {
    fn name(&self) -> &str {
        "kern_skill_load"
    }

    fn description(&self) -> &str {
        "Load a skill's instructions (`SKILL.md`) or a nested reference markdown file from Kern's internal skills MCP. Call `kern_skills_list` first to see available slugs and reference paths."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "skill": {"type": "string", "description": "Skill slug, e.g. `rea`, `impeccable`, `apple`, `modern-web-guidance`, `animate`, `better-ui`."},
                "path": {"type": "string", "description": "Optional relative reference file inside the skill, defaulting to `SKILL.md`."},
                "maxChars": {"type": "integer", "description": "Optional character cap (defaults to 48000)."}
            },
            "required": ["skill"],
            "additionalProperties": false
        })
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        ctx.check_cancelled()?;
        let skill = arg_str(&args, "skill")?;
        let path = arg_opt_str(&args, "path")?;
        let max_chars = arg_u64(&args, "maxChars")?.map(|v| v as usize);
        let dirs = extra_skill_dirs(&ctx.workspace);

        let doc = kern_skills::read_skill(&skill, path.as_deref(), max_chars, &dirs)
            .map_err(ToolError::Failed)?;

        let mut header = format!(
            "# Skill: {} (`{}` · {})\nSource: {} · File: `{}`\n\n",
            doc.display_name, doc.slug, doc.category, doc.source, doc.path
        );
        if doc.available_files.len() > 1 {
            let preview: Vec<&str> = doc
                .available_files
                .iter()
                .filter(|p| p.as_str() != doc.path)
                .take(20)
                .map(String::as_str)
                .collect();
            if !preview.is_empty() {
                header.push_str(&format!(
                    "Other reference files ({} total): {}\n\n---\n\n",
                    doc.available_files.len(),
                    preview.join(", ")
                ));
            }
        }
        header.push_str(&doc.content);

        Ok(ToolOutput {
            title: format!("Skill · {} ({})", doc.slug, doc.path),
            output: header,
            metadata: json!({
                "slug": doc.slug,
                "path": doc.path,
                "truncated": doc.truncated,
                "fileCount": doc.available_files.len(),
            }),
        })
    }
}

#[async_trait]
impl Tool for SkillsSearchTool {
    fn name(&self) -> &str {
        "kern_skills_search"
    }

    fn description(&self) -> &str {
        "Search across all bundled reverse engineering (`rea`) and UI engineering skills/references by keyword or topic."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "query": {"type": "string", "description": "Search keywords, e.g. `contrast`, `popover`, `spring`, `ghidra`, `sourcemap`."},
                "category": {"type": "string", "description": "Optional category filter: `ui`, `re`, or `all`."},
                "limit": {"type": "integer", "description": "Maximum matches to return (1-30, default 10)."}
            },
            "required": ["query"],
            "additionalProperties": false
        })
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        ctx.check_cancelled()?;
        let query = arg_str(&args, "query")?;
        let category = arg_opt_str(&args, "category")?;
        let limit = arg_u64(&args, "limit")?.unwrap_or(10) as usize;
        let matches = kern_skills::search_skills(&query, category.as_deref(), limit);

        let lines: Vec<String> = matches
            .iter()
            .map(|m| {
                format!(
                    "- `{}` -> `{}` (score {}): {}",
                    m.slug, m.path, m.score, m.snippet
                )
            })
            .collect();
        let output = if lines.is_empty() {
            format!("No skill reference matches found for `{query}`.")
        } else {
            lines.join("\n")
        };

        Ok(ToolOutput {
            title: format!("Skill search · {}", matches.len()),
            output,
            metadata: json!({
                "query": query,
                "matches": matches,
            }),
        })
    }
}
