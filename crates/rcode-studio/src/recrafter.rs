//! Recrafter: an evidence-backed inventory of a web project.
//!
//! It reads only what is on disk (package manifest, lockfiles, routes,
//! components, assets) and never executes the project. Every finding carries
//! the path it came from so the agent can cite it before proposing a rebuild.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

const SKIP: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".turbo",
    ".cache",
    "coverage",
    "vendor",
];

const COMPONENT_EXT: &[&str] = &["tsx", "jsx", "vue", "svelte", "astro"];
const MAX_COMPONENTS: usize = 160;
const MAX_ROUTES: usize = 160;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecrafterReport {
    pub root: String,
    pub name: Option<String>,
    pub frameworks: Vec<String>,
    pub package_manager: String,
    pub scripts: BTreeMap<String, String>,
    pub dependencies: Vec<String>,
    pub entry_points: Vec<String>,
    pub routes: Vec<String>,
    pub components: Vec<String>,
    pub assets: usize,
    pub source_files: usize,
    pub has_electron: bool,
    pub has_tauri: bool,
    pub notes: Vec<String>,
    pub time_created: i64,
}

/// Scans a project directory. Missing files are not an error: the report simply
/// says less, and lists what it could not establish.
pub fn scan(root: &Path) -> std::io::Result<RecrafterReport> {
    let mut report = RecrafterReport {
        root: root.to_string_lossy().to_string(),
        name: None,
        frameworks: Vec::new(),
        package_manager: "unknown".into(),
        scripts: BTreeMap::new(),
        dependencies: Vec::new(),
        entry_points: Vec::new(),
        routes: Vec::new(),
        components: Vec::new(),
        assets: 0,
        source_files: 0,
        has_electron: false,
        has_tauri: false,
        notes: Vec::new(),
        time_created: rcode_schema::now_ms(),
    };

    let package = root.join("package.json");
    let mut deps = Vec::new();
    if let Ok(text) = std::fs::read_to_string(&package) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            report.name = value
                .get("name")
                .and_then(|value| value.as_str())
                .map(str::to_string);
            if let Some(scripts) = value.get("scripts").and_then(|value| value.as_object()) {
                for (key, script) in scripts {
                    if let Some(script) = script.as_str() {
                        report.scripts.insert(key.clone(), script.to_string());
                    }
                }
            }
            for section in ["dependencies", "devDependencies", "peerDependencies"] {
                if let Some(map) = value.get(section).and_then(|value| value.as_object()) {
                    for key in map.keys() {
                        deps.push(key.clone());
                    }
                }
            }
        }
    }
    deps.sort();
    deps.dedup();
    report.dependencies = deps;

    report.package_manager = if root.join("pnpm-lock.yaml").exists() {
        "pnpm"
    } else if root.join("yarn.lock").exists() {
        "yarn"
    } else if root.join("bun.lockb").exists() || root.join("bun.lock").exists() {
        "bun"
    } else if root.join("package-lock.json").exists() {
        "npm"
    } else {
        "unknown"
    }
    .into();

    let has = |name: &str| report.dependencies.iter().any(|dep| dep == name);
    let mut frameworks: Vec<String> = Vec::new();
    if has("next") {
        frameworks.push("Next.js".into());
    }
    if has("nuxt") {
        frameworks.push("Nuxt".into());
    }
    if has("@sveltejs/kit") {
        frameworks.push("SvelteKit".into());
    } else if has("svelte") {
        frameworks.push("Svelte".into());
    }
    if has("astro") {
        frameworks.push("Astro".into());
    }
    if has("solid-js") {
        frameworks.push("Solid".into());
    }
    if has("@angular/core") {
        frameworks.push("Angular".into());
    }
    if has("react") && !frameworks.iter().any(|name| name.contains("Next")) {
        frameworks.push("React".into());
    }
    if has("vue") && !frameworks.iter().any(|name| name.contains("Nuxt")) {
        frameworks.push("Vue".into());
    }
    if has("vite") {
        frameworks.push("Vite".into());
    }
    if has("electron") {
        frameworks.push("Electron".into());
    }
    if root.join("src-tauri").exists() || root.join("tauri.conf.json").exists() {
        frameworks.push("Tauri".into());
    }
    report.has_electron = has("electron");
    report.has_tauri = frameworks.iter().any(|name| name == "Tauri");
    report.frameworks = frameworks;

    for entry in [
        "index.html",
        "src/main.tsx",
        "src/main.ts",
        "src/index.tsx",
        "src/index.ts",
        "src/App.tsx",
        "src/App.ts",
        "src/app/page.tsx",
        "app/page.tsx",
        "pages/index.tsx",
    ] {
        if root.join(entry).exists() {
            report.entry_points.push(entry.into());
        }
    }

    let mut files = Vec::new();
    walk(root, root, &mut files, 0);
    files.sort();
    report.source_files = files.len();

    for relative in &files {
        let extension = Path::new(relative)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        let file_name = Path::new(relative)
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        if COMPONENT_EXT.contains(&extension)
            && file_name
                .chars()
                .next()
                .is_some_and(|value| value.is_ascii_uppercase())
            && report.components.len() < MAX_COMPONENTS
        {
            report.components.push(relative.clone());
        }
        if report.routes.len() < MAX_ROUTES {
            if let Some(route) = route_for(relative) {
                report.routes.push(route);
            }
        }
    }
    report.routes.sort();
    report.routes.dedup();

    for directory in ["public", "static", "assets"] {
        report.assets += count_assets(&root.join(directory), 0);
    }

    if report.frameworks.is_empty() {
        report
            .notes
            .push("No web framework detected from package.json; static HTML is assumed.".into());
    }
    if !root.join("package.json").exists() {
        report
            .notes
            .push("No package.json: build and dev commands cannot be established.".into());
    }
    if report.has_electron || report.has_tauri {
        report.notes.push(
            "Desktop shell detected: the web renderer can be previewed, native IPC is not executed."
                .into(),
        );
    }
    report
        .notes
        .push("Recrafter reads files only; it does not build, run or install the project.".into());
    Ok(report)
}

fn walk(root: &Path, base: &Path, out: &mut Vec<String>, depth: usize) {
    if depth > 12 || out.len() > 20000 {
        return;
    }
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if SKIP.contains(&name.as_ref()) || name.starts_with('.') {
            continue;
        }
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            walk(&path, base, out, depth + 1);
        } else if file_type.is_file() {
            if let Ok(relative) = path.strip_prefix(base) {
                out.push(relative.to_string_lossy().to_string());
            }
        }
    }
}

fn route_for(relative: &str) -> Option<String> {
    let normalized = relative.replace('\\', "/");
    let inside = [
        "app/",
        "pages/",
        "src/pages/",
        "src/app/",
        "routes/",
        "src/routes/",
    ]
    .iter()
    .find_map(|prefix| normalized.strip_prefix(prefix))?;
    let extension = Path::new(inside).extension()?.to_str()?;
    if !matches!(
        extension,
        "tsx" | "jsx" | "vue" | "svelte" | "astro" | "ts" | "js"
    ) {
        return None;
    }
    let stem = inside.trim_end_matches(&format!(".{extension}"));
    let stem = stem
        .strip_suffix("/index")
        .unwrap_or(stem)
        .strip_suffix("/page")
        .unwrap_or(stem)
        .strip_suffix("/+page")
        .unwrap_or(stem);
    if stem.is_empty() || stem == "index" {
        Some("/".into())
    } else {
        Some(format!("/{}", stem.trim_matches('/')))
    }
}

fn count_assets(root: &Path, depth: usize) -> usize {
    if depth > 8 {
        return 0;
    }
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(_) => return 0,
    };
    let mut count = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            count += count_assets(&path, depth + 1);
        } else if entry
            .file_type()
            .map(|kind| kind.is_file())
            .unwrap_or(false)
        {
            count += 1;
        }
    }
    count
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StudioCompatibility {
    pub compatible: bool,
    pub has_static_preview: bool,
    pub frameworks: Vec<String>,
    pub dev_command: Option<String>,
    pub default_port: Option<u16>,
    pub preview_root: String,
    pub reason: String,
}

/// Fast check (<1ms) establishing whether a workspace is a web/UI project
/// suited for the Onlook-style Studio split view.
pub fn detect_compatibility(workspace: &Path) -> StudioCompatibility {
    let preview_root = crate::detect_preview_root(workspace);
    let has_static_preview = preview_root.join("index.html").is_file();

    let mut frameworks: Vec<String> = Vec::new();
    let mut dev_command: Option<String> = None;
    let mut default_port: Option<u16> = None;

    for subdir in ["", "ui", "web", "frontend", "app", "apps/web", "client"] {
        let dir = if subdir.is_empty() {
            workspace.to_path_buf()
        } else {
            workspace.join(subdir)
        };
        let pkg_path = dir.join("package.json");
        let Ok(raw) = std::fs::read_to_string(&pkg_path) else {
            continue;
        };
        let Ok(pkg) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        for section in ["dependencies", "devDependencies", "peerDependencies"] {
            if let Some(deps) = pkg.get(section).and_then(|v| v.as_object()) {
                for (dep, fw, port) in [
                    ("next", "Next.js", 3000u16),
                    ("nuxt", "Nuxt", 3000u16),
                    ("@sveltejs/kit", "SvelteKit", 5173u16),
                    ("svelte", "Svelte", 5173u16),
                    ("astro", "Astro", 4321u16),
                    ("solid-js", "Solid", 5173u16),
                    ("react", "React", 5173u16),
                    ("vue", "Vue", 5173u16),
                    ("vite", "Vite", 5173u16),
                    ("@angular/core", "Angular", 4200u16),
                ] {
                    if deps.contains_key(dep) && !frameworks.iter().any(|f| f == fw) {
                        frameworks.push(fw.to_string());
                        if default_port.is_none() {
                            default_port = Some(port);
                        }
                    }
                }
            }
        }
        if dev_command.is_none() {
            if let Some(scripts) = pkg.get("scripts").and_then(|v| v.as_object()) {
                for script_name in ["dev", "start", "preview"] {
                    if let Some(cmd) = scripts.get(script_name).and_then(|v| v.as_str()) {
                        let runner = detect_runner(&dir, workspace);
                        let full = if subdir.is_empty() {
                            format!("{runner} {script_name}")
                        } else if runner.starts_with("npm") {
                            format!("npm --prefix {subdir} run {script_name}")
                        } else if runner.starts_with("pnpm") {
                            format!("pnpm --dir {subdir} {script_name}")
                        } else if runner.starts_with("yarn") {
                            format!("yarn --cwd {subdir} {script_name}")
                        } else {
                            format!("cd {subdir} && {runner} {script_name}")
                        };
                        if let Some(explicit_port) = extract_port_flag(cmd) {
                            default_port = Some(explicit_port);
                        }
                        dev_command = Some(full);
                        break;
                    }
                }
            }
        }
    }

    let compatible = has_static_preview || !frameworks.is_empty() || dev_command.is_some();
    let reason = if has_static_preview {
        format!(
            "Static preview ready ({})",
            preview_root
                .strip_prefix(workspace)
                .ok()
                .map(|p| p.display().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "root".into())
        )
    } else if !frameworks.is_empty() {
        format!("Detected web stack: {}", frameworks.join(", "))
    } else if dev_command.is_some() {
        "Detected dev server script in package.json".into()
    } else {
        "No static HTML or web frontend framework detected".into()
    };

    let resolved_port = default_port.or_else(|| dev_command.as_ref().map(|_| 5173));

    StudioCompatibility {
        compatible,
        has_static_preview,
        frameworks,
        dev_command,
        default_port: resolved_port,
        preview_root: preview_root.to_string_lossy().to_string(),
        reason,
    }
}

fn detect_runner(dir: &Path, root: &Path) -> &'static str {
    for base in [dir, root] {
        if base.join("pnpm-lock.yaml").exists() {
            return "pnpm";
        }
        if base.join("yarn.lock").exists() {
            return "yarn";
        }
        if base.join("bun.lockb").exists() || base.join("bun.lock").exists() {
            return "bun run";
        }
    }
    "npm run"
}

fn extract_port_flag(script: &str) -> Option<u16> {
    let parts: Vec<&str> = script.split_whitespace().collect();
    for pair in parts.windows(2) {
        if matches!(pair[0], "--port" | "-p") {
            if let Ok(port) = pair[1].parse::<u16>() {
                if port >= 1024 {
                    return Some(port);
                }
            }
        }
    }
    for part in parts {
        if let Some(val) = part.strip_prefix("--port=") {
            if let Ok(port) = val.parse::<u16>() {
                if port >= 1024 {
                    return Some(port);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_framework_routes_and_components() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(
            dir.path().join("package.json"),
            r#"{"name":"demo","scripts":{"dev":"vite"},"dependencies":{"react":"18","vite":"5"}}"#,
        )
        .expect("package");
        std::fs::create_dir_all(dir.path().join("src/pages")).expect("pages");
        std::fs::write(dir.path().join("src/pages/index.tsx"), "export default 1").expect("page");
        std::fs::write(dir.path().join("src/pages/about.tsx"), "export default 2").expect("page");
        std::fs::write(dir.path().join("src/Button.tsx"), "export default 3").expect("component");
        let report = scan(dir.path()).expect("scan");
        assert!(report.frameworks.contains(&"React".to_string()));
        assert!(report.routes.contains(&"/".to_string()));
        assert!(report
            .components
            .iter()
            .any(|path| path.ends_with("Button.tsx")));
        assert_eq!(report.scripts.get("dev").map(String::as_str), Some("vite"));
    }

    #[test]
    fn compatibility_detects_ui_subdir_and_port() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir_all(dir.path().join("ui/dist")).expect("dist");
        std::fs::write(dir.path().join("ui/dist/index.html"), "<html></html>").expect("html");
        std::fs::write(
            dir.path().join("ui/package.json"),
            r#"{"scripts":{"dev":"vite --port 4173"},"dependencies":{"solid-js":"1.9"}}"#,
        )
        .expect("pkg");
        let compat = detect_compatibility(dir.path());
        assert!(compat.compatible);
        assert!(compat.has_static_preview);
        assert_eq!(compat.default_port, Some(4173));
        assert_eq!(
            compat.dev_command.as_deref(),
            Some("npm --prefix ui run dev")
        );

        let empty = tempfile::tempdir().expect("empty");
        let none = detect_compatibility(empty.path());
        assert!(!none.compatible);
    }
}
