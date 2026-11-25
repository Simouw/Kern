//! Repository discovery, status and Git operations.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::{Deserialize, Serialize};

const SKIP: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    "out",
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".turbo",
    ".cache",
    "coverage",
    "vendor",
    ".venv",
    "venv",
    "__pycache__",
    ".idea",
    ".vscode",
    "Library",
    "Applications",
];

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("git: {0}")]
    Message(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("`git {args}` failed: {stderr}")]
    Command { args: String, stderr: String },
    #[error("not a git repository: {0}")]
    NotRepo(String),
}

pub type Result<T> = std::result::Result<T, GitError>;

fn msg(error: impl std::fmt::Display) -> GitError {
    GitError::Message(error.to_string())
}

// --------------------------------------------------------------- discovery

/// Walks `root` and returns every Git worktree found, bounded by `max_depth`.
pub fn discover(root: &Path, max_depth: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut visited = std::collections::HashSet::new();
    walk(root, max_depth, &mut found, &mut visited);
    found.sort();
    found
}

fn walk(
    directory: &Path,
    depth: usize,
    found: &mut Vec<PathBuf>,
    visited: &mut std::collections::HashSet<PathBuf>,
) {
    let Ok(real) = directory.canonicalize() else {
        return;
    };
    if !visited.insert(real) {
        return;
    }
    if is_repo_dir(directory) {
        found.push(directory.to_path_buf());
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if !kind.is_dir() || kind.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || SKIP.contains(&name.as_ref()) {
            continue;
        }
        walk(&entry.path(), depth - 1, found, visited);
    }
}

fn is_repo_dir(path: &Path) -> bool {
    let dot_git = path.join(".git");
    dot_git.is_dir() || dot_git.is_file()
}

// ------------------------------------------------------------------- types

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoInfo {
    pub path: String,
    pub name: String,
    pub branch: Option<String>,
    pub detached: bool,
    pub remote_url: Option<String>,
    pub github: Option<String>,
    pub state: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub staged: usize,
    pub unstaged: usize,
    pub untracked: usize,
    pub conflicts: usize,
    pub changed: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileStatus {
    pub path: String,
    pub index: String,
    pub worktree: String,
    pub staged: bool,
    pub unstaged: bool,
    pub untracked: bool,
    pub conflict: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitInfo {
    pub id: String,
    pub short: String,
    pub subject: String,
    pub author: String,
    pub email: String,
    pub time: i64,
    pub parents: Vec<String>,
    #[serde(default)]
    pub body: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchInfo {
    pub name: String,
    pub current: bool,
    pub remote: bool,
    pub upstream: Option<String>,
    pub target: Option<String>,
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    pub kind: String,
    pub conflicted: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoStatus {
    pub path: String,
    pub name: String,
    pub branch: Option<String>,
    pub detached: bool,
    pub oid: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub operation: Option<Operation>,
    pub remote_url: Option<String>,
    pub github: Option<String>,
    pub files: Vec<FileStatus>,
    pub counts: Counts,
    pub last_commit: Option<CommitInfo>,
    pub dirty: bool,
    pub state: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub path: String,
    pub patch: String,
    pub staged: bool,
    pub binary: bool,
}

// ------------------------------------------------------------------- status

pub fn info(path: &Path) -> Result<RepoInfo> {
    let status = status(path)?;
    Ok(RepoInfo {
        path: status.path,
        name: status.name,
        branch: status.branch,
        detached: status.detached,
        remote_url: status.remote_url,
        github: status.github,
        state: status.state,
    })
}

pub fn status(path: &Path) -> Result<RepoStatus> {
    let repo = gix::open(path).map_err(|_| GitError::NotRepo(path.display().to_string()))?;
    let head = repo.head().map_err(msg)?;
    let detached = head.is_detached();
    let branch = head
        .referent_name()
        .map(|name| name.shorten().to_string())
        .filter(|name| !name.is_empty());
    let oid = head.id().map(|id| id.to_string());
    let mut files = Vec::new();

    let mut iter = repo
        .status(gix::progress::Discard)
        .map_err(msg)?
        .untracked_files(gix::status::UntrackedFiles::Files)
        .into_iter(Vec::<gix::bstr::BString>::new())
        .map_err(msg)?;
    for item in &mut iter {
        let item = item.map_err(msg)?;
        match item {
            gix::status::Item::TreeIndex(change) => {
                use gix::diff::index::ChangeRef;
                match change {
                    ChangeRef::Addition { location, .. }
                    | ChangeRef::Modification { location, .. } => {
                        push_file(&mut files, location.to_string(), "+", ".", true, false);
                    }
                    ChangeRef::Deletion { location, .. } => {
                        push_file(&mut files, location.to_string(), "-", ".", true, false);
                    }
                    ChangeRef::Rewrite {
                        source_location,
                        location,
                        copy,
                        ..
                    } => {
                        if !copy {
                            push_file(
                                &mut files,
                                source_location.to_string(),
                                "-",
                                ".",
                                true,
                                false,
                            );
                        }
                        push_file(&mut files, location.to_string(), "+", ".", true, false);
                    }
                }
            }
            gix::status::Item::IndexWorktree(item) => {
                use gix::status::index_worktree::Item as IW;
                use gix::status::plumbing::index_as_worktree::{Change, EntryStatus};
                match item {
                    IW::Modification {
                        rela_path, status, ..
                    } => {
                        let path = rela_path.to_string();
                        match status {
                            EntryStatus::Conflict { .. } => {
                                push_conflict(&mut files, path);
                            }
                            EntryStatus::Change(Change::Removed) => {
                                push_file(&mut files, path, ".", "-", false, false);
                            }
                            EntryStatus::Change(Change::Type { .. })
                            | EntryStatus::Change(Change::Modification { .. }) => {
                                push_file(&mut files, path, ".", "M", false, false);
                            }
                            EntryStatus::IntentToAdd => {
                                push_file(&mut files, path, ".", "?", false, true);
                            }
                            EntryStatus::Change(_) => {
                                push_file(&mut files, path, ".", "M", false, false);
                            }
                            EntryStatus::NeedsUpdate(_) => {}
                        }
                    }
                    IW::DirectoryContents { entry, .. } => {
                        if matches!(entry.status, gix::dir::entry::Status::Untracked) {
                            push_file(
                                &mut files,
                                entry.rela_path.to_string(),
                                ".",
                                "?",
                                false,
                                true,
                            );
                        }
                    }
                    IW::Rewrite {
                        source: _,
                        dirwalk_entry,
                        ..
                    } => {
                        push_file(
                            &mut files,
                            dirwalk_entry.rela_path.to_string(),
                            "R",
                            ".",
                            true,
                            false,
                        );
                    }
                }
            }
        }
    }
    if let Some(outcome) = iter.outcome_mut() {
        if outcome.has_changes() {
            let _ = outcome.write_changes();
        }
    }

    files.sort_by(|a, b| a.path.cmp(&b.path));
    let counts = count(&files);
    let (upstream, ahead, behind) = tracking(path, branch.as_deref());
    let operation = operation_state(path);
    let remote_url = remote_url(path);
    let github = remote_url.as_deref().and_then(github_full_name);
    let last_commit = last_commit(path);
    let state = state_for(&counts, ahead, behind, operation.as_ref());
    Ok(RepoStatus {
        path: path.to_string_lossy().to_string(),
        name: path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string()),
        branch,
        detached,
        oid,
        upstream,
        ahead,
        behind,
        operation,
        remote_url,
        github,
        dirty: counts.changed > 0,
        files,
        counts,
        last_commit,
        state,
    })
}

fn push_file(
    files: &mut Vec<FileStatus>,
    path: String,
    index: &str,
    worktree: &str,
    staged: bool,
    untracked: bool,
) {
    if let Some(file) = files.iter_mut().find(|file| file.path == path) {
        file.index = index.to_string();
        file.worktree = worktree.to_string();
        file.staged |= staged;
        file.unstaged |= !staged && !untracked;
        file.untracked |= untracked;
        return;
    }
    files.push(FileStatus {
        path,
        index: index.to_string(),
        worktree: worktree.to_string(),
        staged,
        unstaged: !staged && !untracked,
        untracked,
        conflict: false,
    });
}

fn push_conflict(files: &mut Vec<FileStatus>, path: String) {
    if let Some(file) = files.iter_mut().find(|file| file.path == path) {
        file.conflict = true;
        file.index = "U".into();
        file.worktree = "U".into();
        return;
    }
    files.push(FileStatus {
        path,
        index: "U".into(),
        worktree: "U".into(),
        staged: false,
        unstaged: false,
        untracked: false,
        conflict: true,
    });
}

fn count(files: &[FileStatus]) -> Counts {
    Counts {
        staged: files.iter().filter(|file| file.staged).count(),
        unstaged: files.iter().filter(|file| file.unstaged).count(),
        untracked: files.iter().filter(|file| file.untracked).count(),
        conflicts: files.iter().filter(|file| file.conflict).count(),
        changed: files.len(),
    }
}

fn state_for(counts: &Counts, ahead: u32, behind: u32, operation: Option<&Operation>) -> String {
    if counts.conflicts > 0 {
        return "conflicted".into();
    }
    if operation.is_some() {
        return "operation".into();
    }
    if counts.changed > 0 {
        return "dirty".into();
    }
    if ahead > 0 && behind > 0 {
        return "diverged".into();
    }
    if ahead > 0 {
        return "ahead".into();
    }
    if behind > 0 {
        return "behind".into();
    }
    "synced".into()
}

// ---------------------------------------------------------------- metadata

pub fn tracking(path: &Path, branch: Option<&str>) -> (Option<String>, u32, u32) {
    if branch.is_none() {
        return (None, 0, 0);
    }
    let upstream = git(path, &["rev-parse", "--abbrev-ref", "@{upstream}"])
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    if upstream.is_none() {
        return (None, 0, 0);
    }
    let counts = git(
        path,
        &["rev-list", "--count", "--left-right", "@{upstream}...HEAD"],
    )
    .unwrap_or_default();
    let mut parts = counts.split_whitespace();
    let behind = parts
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let ahead = parts
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    (upstream, ahead, behind)
}

pub fn operation_state(path: &Path) -> Option<Operation> {
    let dir = git(path, &["rev-parse", "--absolute-git-dir"]).ok()?;
    let dir = PathBuf::from(dir.trim());
    let kind = if dir.join("rebase-merge").exists() || dir.join("rebase-apply").exists() {
        "rebase"
    } else if dir.join("MERGE_HEAD").exists() {
        "merge"
    } else if dir.join("CHERRY_PICK_HEAD").exists() {
        "cherry-pick"
    } else if dir.join("REVERT_HEAD").exists() {
        "revert"
    } else if dir.join("BISECT_LOG").exists() {
        "bisect"
    } else {
        return None;
    };
    let conflicted = git(path, &["diff", "--name-only", "--diff-filter=U"])
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false);
    Some(Operation {
        kind: kind.into(),
        conflicted,
    })
}

pub fn remote_url(path: &Path) -> Option<String> {
    git(path, &["remote", "get-url", "origin"])
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub fn github_full_name(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches(".git");
    let rest = url
        .strip_prefix("git@github.com:")
        .or_else(|| url.strip_prefix("https://github.com/"))
        .or_else(|| url.strip_prefix("http://github.com/"))
        .or_else(|| url.strip_prefix("ssh://git@github.com/"))?;
    let mut parts = rest.split('/').filter(|part| !part.is_empty());
    let owner = parts.next()?;
    let repo = parts.next()?;
    Some(format!("{owner}/{repo}"))
}

pub fn last_commit(path: &Path) -> Option<CommitInfo> {
    let format = "%H%x1f%h%x1f%s%x1f%an%x1f%ae%x1f%at%x1f%P";
    let out = git(path, &["log", "-1", &format!("--format={format}")]).ok()?;
    let out = out.trim();
    if out.is_empty() {
        return None;
    }
    let mut parts = out.split('\u{1f}');
    Some(CommitInfo {
        id: parts.next()?.into(),
        short: parts.next()?.into(),
        subject: parts.next()?.into(),
        author: parts.next()?.into(),
        email: parts.next()?.into(),
        time: parts.next()?.parse().unwrap_or(0),
        parents: parts
            .next()
            .unwrap_or("")
            .split_whitespace()
            .map(str::to_string)
            .collect(),
        body: String::new(),
    })
}

pub fn log(path: &Path, limit: usize) -> Result<Vec<CommitInfo>> {
    let format = "%H%x1f%h%x1f%s%x1f%an%x1f%ae%x1f%at%x1f%P";
    let out = git(
        path,
        &[
            "log",
            &format!("-n{}", limit.clamp(1, 500)),
            &format!("--format={format}"),
        ],
    )?;
    let mut commits = Vec::new();
    for line in out.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.split('\u{1f}');
        commits.push(CommitInfo {
            id: parts.next().unwrap_or("").into(),
            short: parts.next().unwrap_or("").into(),
            subject: parts.next().unwrap_or("").into(),
            author: parts.next().unwrap_or("").into(),
            email: parts.next().unwrap_or("").into(),
            time: parts
                .next()
                .and_then(|value| value.parse().ok())
                .unwrap_or(0),
            parents: parts
                .next()
                .unwrap_or("")
                .split_whitespace()
                .map(str::to_string)
                .collect(),
            body: String::new(),
        });
    }
    Ok(commits)
}

pub fn branches(path: &Path) -> Result<Vec<BranchInfo>> {
    let out = git(
        path,
        &[
            "for-each-ref",
            "--format=%(refname:short)%1f%(objectname:short)%1f%(upstream:short)%1f%(HEAD)",
            "refs/heads",
            "refs/remotes",
        ],
    )?;
    let current = current_branch(path).unwrap_or_default();
    let mut result = Vec::new();
    for line in out.lines() {
        let mut parts = line.split('\u{1f}');
        let name = parts.next().unwrap_or("").to_string();
        if name.is_empty() || name.ends_with("/HEAD") {
            continue;
        }
        let target = parts
            .next()
            .map(str::to_string)
            .filter(|value| !value.is_empty());
        let upstream = parts
            .next()
            .map(str::to_string)
            .filter(|value| !value.is_empty());
        let head = parts.next().unwrap_or("").trim() == "*";
        let remote = name.starts_with("origin/")
            || name.starts_with("upstream/")
            || upstream.is_none() && name.contains('/');
        let (ahead, behind) = if head && upstream.is_some() {
            let (_, ahead, behind) = tracking(path, Some(&name));
            (ahead, behind)
        } else {
            (0, 0)
        };
        result.push(BranchInfo {
            current: head || name == current,
            name,
            remote,
            upstream,
            target,
            ahead,
            behind,
        });
    }
    result.sort_by(|a, b| {
        b.current
            .cmp(&a.current)
            .then(a.remote.cmp(&b.remote))
            .then(a.name.cmp(&b.name))
    });
    Ok(result)
}

pub fn current_branch(path: &Path) -> Option<String> {
    git(path, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty() && value != "HEAD")
}

// --------------------------------------------------------------------- diff

pub fn diff(path: &Path, staged: bool, file: Option<&str>) -> Result<Diff> {
    let mut args = vec!["diff", "--no-color", "--no-ext-diff"];
    if staged {
        args.push("--cached");
    }
    if let Some(file) = file {
        args.push("--");
        args.push(file);
    }
    let patch = git(path, &args)?;
    if !staged && patch.trim().is_empty() {
        if let Some(file) = file {
            if !is_secret(file) {
                return diff_untracked(path, file);
            }
        }
    }
    Ok(Diff {
        path: file.unwrap_or("").to_string(),
        binary: patch.contains("Binary files") || patch.contains("GIT binary patch"),
        patch,
        staged,
    })
}

pub fn diff_untracked(path: &Path, file: &str) -> Result<Diff> {
    let full = path.join(file);
    let bytes = std::fs::read(&full)?;
    if bytes.contains(&0) {
        return Ok(Diff {
            path: file.into(),
            patch: String::new(),
            staged: false,
            binary: true,
        });
    }
    let text = String::from_utf8_lossy(&bytes);
    let patch = text
        .lines()
        .map(|line| format!("+{line}\n"))
        .collect::<String>();
    Ok(Diff {
        path: file.into(),
        patch: format!("--- /dev/null\n+++ b/{file}\n{patch}"),
        staged: false,
        binary: false,
    })
}

// --------------------------------------------------------------- mutations

pub async fn stage(path: &Path, files: &[String]) -> Result<()> {
    let mut args = vec!["add".to_string(), "--".to_string()];
    args.extend(files.iter().cloned());
    git_async(path, &args).await.map(|_| ())
}

pub async fn stage_all(path: &Path) -> Result<()> {
    git_async(path, &["add".to_string(), "-A".to_string()])
        .await
        .map(|_| ())
}

pub async fn unstage(path: &Path, files: &[String]) -> Result<()> {
    let mut args = vec![
        "restore".to_string(),
        "--staged".to_string(),
        "--".to_string(),
    ];
    args.extend(files.iter().cloned());
    git_async(path, &args).await.map(|_| ())
}

pub async fn unstage_all(path: &Path) -> Result<()> {
    git_async(
        path,
        &[
            "reset".to_string(),
            "-q".to_string(),
            "HEAD".to_string(),
            "--".to_string(),
        ],
    )
    .await
    .map(|_| ())
}

pub async fn discard(path: &Path, files: &[String], untracked: bool) -> Result<()> {
    if untracked {
        let mut args = vec!["clean".to_string(), "-f".to_string(), "--".to_string()];
        args.extend(files.iter().cloned());
        return git_async(path, &args).await.map(|_| ());
    }
    let mut args = vec!["checkout".to_string(), "--".to_string()];
    args.extend(files.iter().cloned());
    git_async(path, &args).await.map(|_| ())
}

pub async fn commit(path: &Path, message: &str, amend: bool) -> Result<String> {
    if message.trim().is_empty() {
        return Err(GitError::Message("empty commit message".into()));
    }
    let mut args = vec!["commit".to_string(), "-m".to_string(), message.to_string()];
    if amend {
        args.push("--amend".into());
    }
    git_async(path, &args).await?;
    current_branch(path).ok_or_else(|| GitError::Message("detached HEAD".into()))
}

pub async fn fetch(path: &Path) -> Result<String> {
    git_async(
        path,
        &[
            "fetch".to_string(),
            "--all".to_string(),
            "--prune".to_string(),
        ],
    )
    .await
}

pub async fn pull(path: &Path, mode: &str) -> Result<String> {
    let mut args = vec!["pull".to_string()];
    match mode {
        "rebase" => args.push("--rebase".into()),
        "merge" => args.push("--no-rebase".into()),
        _ => args.push("--ff-only".into()),
    }
    git_async(path, &args).await
}

pub async fn push(path: &Path, branch: &str, force_with_lease: bool) -> Result<String> {
    let mut args = vec!["push".to_string()];
    if force_with_lease {
        args.push("--force-with-lease".into());
    }
    if git(path, &["rev-parse", "--abbrev-ref", "@{upstream}"]).is_err() {
        args.push("--set-upstream".into());
        args.push("origin".into());
        args.push(branch.to_string());
    }
    git_async(path, &args).await
}

pub async fn checkout(path: &Path, branch: &str) -> Result<String> {
    git_async(path, &["checkout".to_string(), branch.to_string()]).await
}

pub async fn branch_create(
    path: &Path,
    name: &str,
    start: Option<&str>,
    checkout_new: bool,
) -> Result<String> {
    let mut args = vec!["branch".to_string(), name.to_string()];
    if let Some(start) = start.filter(|value| !value.trim().is_empty()) {
        args.push(start.into());
    }
    let output = git_async(path, &args).await?;
    if checkout_new {
        checkout(path, name).await?;
    }
    Ok(output)
}

pub async fn branch_delete(path: &Path, name: &str, force: bool) -> Result<String> {
    let flag = if force { "-D" } else { "-d" };
    git_async(
        path,
        &["branch".to_string(), flag.to_string(), name.to_string()],
    )
    .await
}

pub async fn merge(path: &Path, name: &str, no_ff: bool) -> Result<String> {
    let mut args = vec!["merge".to_string()];
    if no_ff {
        args.push("--no-ff".into());
    }
    args.push(name.to_string());
    git_async(path, &args).await
}

pub async fn rebase(path: &Path, name: &str) -> Result<String> {
    git_async(path, &["rebase".to_string(), name.to_string()]).await
}

pub async fn set_upstream(path: &Path, branch: &str, upstream: &str) -> Result<String> {
    git_async(
        path,
        &[
            "branch".to_string(),
            format!("--set-upstream-to={upstream}"),
            branch.to_string(),
        ],
    )
    .await
}

pub async fn abort_operation(path: &Path, kind: &str) -> Result<String> {
    let args = match kind {
        "merge" => vec!["merge", "--abort"],
        "rebase" => vec!["rebase", "--abort"],
        "cherry-pick" => vec!["cherry-pick", "--abort"],
        "revert" => vec!["revert", "--abort"],
        _ => return Err(GitError::Message(format!("cannot abort {kind}"))),
    };
    let args = args.into_iter().map(str::to_string).collect::<Vec<_>>();
    git_async(path, &args).await
}

pub async fn resolve_conflict(path: &Path, files: &[String]) -> Result<()> {
    let mut args = vec!["add".to_string(), "--".to_string()];
    args.extend(files.iter().cloned());
    git_async(path, &args).await.map(|_| ())
}

pub fn stash_list(path: &Path) -> Result<Vec<String>> {
    let out = git(path, &["stash", "list", "--format=%gd%x1f%s"])?;
    Ok(out
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.replace('\u{1f}', " · "))
        .collect())
}

pub async fn stash_push(path: &Path, message: &str, untracked: bool) -> Result<String> {
    let mut args = vec!["stash".to_string(), "push".to_string()];
    if untracked {
        args.push("--include-untracked".into());
    }
    if !message.trim().is_empty() {
        args.push("-m".into());
        args.push(message.to_string());
    }
    git_async(path, &args).await
}

pub async fn stash_action(path: &Path, action: &str, reference: Option<&str>) -> Result<String> {
    let mut args = vec!["stash".to_string(), action.to_string()];
    if let Some(reference) = reference.filter(|value| !value.trim().is_empty()) {
        args.push(reference.to_string());
    }
    git_async(path, &args).await
}

pub fn tags(path: &Path) -> Result<Vec<String>> {
    let out = git(path, &["tag", "--list", "--sort=-creatordate"])?;
    Ok(out
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect())
}

pub async fn tag_create(
    path: &Path,
    name: &str,
    message: &str,
    reference: Option<&str>,
) -> Result<String> {
    let mut args = vec!["tag".to_string()];
    if !message.trim().is_empty() {
        args.push("-a".into());
        args.push(name.to_string());
        args.push("-m".into());
        args.push(message.to_string());
    } else {
        args.push(name.to_string());
    }
    if let Some(reference) = reference.filter(|value| !value.trim().is_empty()) {
        args.push(reference.to_string());
    }
    git_async(path, &args).await
}

pub async fn tag_delete(path: &Path, name: &str) -> Result<String> {
    git_async(
        path,
        &["tag".to_string(), "-d".to_string(), name.to_string()],
    )
    .await
}

pub async fn tag_push(path: &Path, name: &str) -> Result<String> {
    git_async(
        path,
        &["push".to_string(), "origin".to_string(), name.to_string()],
    )
    .await
}

pub fn read_ignore(path: &Path) -> Result<String> {
    Ok(std::fs::read_to_string(path.join(".gitignore")).unwrap_or_default())
}

pub fn write_ignore(path: &Path, content: &str) -> Result<()> {
    std::fs::write(path.join(".gitignore"), content)?;
    Ok(())
}

pub fn show_file(path: &Path, file: &str, rev: &str) -> Result<String> {
    git(path, &["show", &format!("{rev}:{file}")])
}

pub async fn init(path: &Path, branch: &str) -> Result<String> {
    git_async(
        path,
        &["init".to_string(), "-b".to_string(), branch.to_string()],
    )
    .await
}

pub async fn remote_add(path: &Path, name: &str, url: &str) -> Result<String> {
    git_async(
        path,
        &[
            "remote".to_string(),
            "add".to_string(),
            name.to_string(),
            url.to_string(),
        ],
    )
    .await
}

pub fn has_commits(path: &Path) -> bool {
    git(path, &["rev-parse", "--verify", "HEAD"]).is_ok()
}

/// Context sent to the model for an AI commit message.
pub fn commit_context(path: &Path, max_chars: usize) -> Result<serde_json::Value> {
    let status = status(path)?;
    let staged = status.counts.staged > 0;
    let mut patch = if staged {
        diff(path, true, None)?.patch
    } else {
        diff(path, false, None)?.patch
    };
    if !staged {
        for file in status
            .files
            .iter()
            .filter(|file| file.untracked && !is_secret(&file.path))
            .take(8)
        {
            if let Ok(untracked) = diff_untracked(path, &file.path) {
                patch.push_str(&untracked.patch);
            }
        }
    }
    patch = strip_secret_sections(&patch);
    if patch.len() > max_chars {
        patch.truncate(max_chars);
        patch.push_str("\n\n[diff truncated]");
    }
    let files = status
        .files
        .iter()
        .filter(|file| !is_secret(&file.path))
        .map(|file| file.path.clone())
        .collect::<Vec<_>>();
    let history = log(path, 12)
        .unwrap_or_default()
        .into_iter()
        .map(|commit| commit.subject)
        .collect::<Vec<_>>();
    Ok(serde_json::json!({
        "branch": status.branch,
        "upstream": status.upstream,
        "staged": staged,
        "files": files,
        "counts": status.counts,
        "patch": patch,
        "subjects": history,
    }))
}

fn is_secret(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    path.ends_with(".env")
        || path.contains("/.env")
        || path.ends_with(".pem")
        || path.ends_with(".key")
        || path.ends_with(".p12")
        || path.ends_with(".pfx")
        || path.ends_with(".keystore")
        || path.ends_with("id_rsa")
        || path.ends_with("id_ed25519")
        || path.ends_with("credentials.json")
        || path.ends_with("secrets.json")
        || path.ends_with("secrets.yml")
        || path.ends_with("secrets.yaml")
}

fn strip_secret_sections(patch: &str) -> String {
    let mut out = String::new();
    for (index, section) in patch.split("diff --git ").enumerate() {
        if index == 0 {
            out.push_str(section);
            continue;
        }
        let path = section
            .split_whitespace()
            .nth(1)
            .unwrap_or("")
            .trim_start_matches("a/");
        if is_secret(path) {
            continue;
        }
        out.push_str("diff --git ");
        out.push_str(section);
    }
    out
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeInfo {
    pub path: String,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub bare: bool,
    pub detached: bool,
    pub locked: bool,
}

fn parse_worktrees(output: &str) -> Vec<WorktreeInfo> {
    let mut items = Vec::new();
    let mut current: Option<WorktreeInfo> = None;
    for line in output.lines().chain(std::iter::once("")) {
        if line.trim().is_empty() {
            if let Some(item) = current.take() {
                items.push(item);
            }
            continue;
        }
        if let Some(path) = line.strip_prefix("worktree ") {
            if let Some(item) = current.take() {
                items.push(item);
            }
            current = Some(WorktreeInfo {
                path: path.to_string(),
                head: None,
                branch: None,
                bare: false,
                detached: false,
                locked: false,
            });
            continue;
        }
        let Some(item) = current.as_mut() else {
            continue;
        };
        if let Some(head) = line.strip_prefix("HEAD ") {
            item.head = Some(head.to_string());
        } else if let Some(branch) = line.strip_prefix("branch ") {
            item.branch = Some(branch.trim_start_matches("refs/heads/").to_string());
        } else if line == "bare" {
            item.bare = true;
        } else if line == "detached" {
            item.detached = true;
        } else if line.starts_with("locked") {
            item.locked = true;
        }
    }
    items
}

pub fn worktrees(path: &Path) -> Result<Vec<WorktreeInfo>> {
    let output = git(path, &["worktree", "list", "--porcelain"])?;
    Ok(parse_worktrees(&output))
}

/// Adds a worktree. When `directory` is empty, a sibling directory named
/// `<repo>-<branch>` is used.
pub async fn worktree_add(
    path: &Path,
    directory: Option<&str>,
    branch: &str,
    create_branch: bool,
) -> Result<String> {
    let branch = branch.trim();
    if branch.is_empty() {
        return Err(GitError::Message("branch is required".into()));
    }
    let directory = match directory.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => std::path::PathBuf::from(value),
        None => {
            let name = path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("repo");
            path.parent()
                .unwrap_or(path)
                .join(format!("{name}-{}", branch.replace('/', "-")))
        }
    };
    let directory = directory.to_string_lossy().to_string();
    let mut args = vec!["worktree".to_string(), "add".to_string()];
    if create_branch {
        args.push("-b".into());
        args.push(branch.to_string());
        args.push(directory.clone());
    } else {
        args.push(directory.clone());
        args.push(branch.to_string());
    }
    git_async(path, &args).await?;
    Ok(directory)
}

pub async fn worktree_remove(path: &Path, directory: &str, force: bool) -> Result<()> {
    let directory = directory.trim();
    if directory.is_empty() {
        return Err(GitError::Message("worktree directory is required".into()));
    }
    let mut args = vec!["worktree".to_string(), "remove".to_string()];
    if force {
        args.push("--force".into());
    }
    args.push(directory.to_string());
    git_async(path, &args).await?;
    Ok(())
}

// ------------------------------------------------------------------ helper

fn git(path: &Path, args: &[&str]) -> Result<String> {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(path)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_PAGER", "cat")
        .env("GIT_ASKPASS", "true")
        .stdin(Stdio::null())
        .output()?;
    if !output.status.success() {
        return Err(GitError::Command {
            args: args.join(" "),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

async fn git_async(path: &Path, args: &[String]) -> Result<String> {
    let output = tokio::process::Command::new("git")
        .args(args)
        .current_dir(path)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_PAGER", "cat")
        .env("GIT_ASKPASS", "true")
        .stdin(Stdio::null())
        .output()
        .await?;
    if !output.status.success() {
        return Err(GitError::Command {
            args: args.join(" "),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn init_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tmp");
        let run = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(dir.path())
                .env("GIT_AUTHOR_NAME", "Test")
                .env("GIT_AUTHOR_EMAIL", "test@example.com")
                .env("GIT_COMMITTER_NAME", "Test")
                .env("GIT_COMMITTER_EMAIL", "test@example.com")
                .output()
                .expect("git");
        };
        run(&["init", "-q", "-b", "main"]);
        std::fs::write(dir.path().join("a.txt"), "one\n").expect("file");
        run(&["add", "a.txt"]);
        run(&["commit", "-q", "-m", "initial"]);
        dir
    }

    #[test]
    fn discovers_repos_and_reads_status() {
        let dir = init_repo();
        std::fs::write(dir.path().join("a.txt"), "two\n").expect("edit");
        std::fs::write(dir.path().join("b.txt"), "new\n").expect("new");
        let found = discover(dir.path(), 2);
        assert!(found.iter().any(|path| path == dir.path()));
        let status = status(dir.path()).expect("status");
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert!(status.counts.unstaged >= 1);
        assert!(status.counts.untracked >= 1);
        assert_eq!(status.last_commit.expect("commit").subject, "initial");
    }

    #[tokio::test]
    async fn creates_lists_and_removes_worktrees() {
        let dir = init_repo();
        let target = worktree_add(dir.path(), None, "feature/worktree", true)
            .await
            .expect("add worktree");
        let items = worktrees(dir.path()).expect("list worktrees");
        assert!(items.iter().any(|item| item.path == target));
        assert!(items
            .iter()
            .any(|item| item.branch.as_deref() == Some("feature/worktree")));
        worktree_remove(dir.path(), &target, true)
            .await
            .expect("remove worktree");
        let items = worktrees(dir.path()).expect("list after remove");
        assert!(!items.iter().any(|item| item.path == target));
    }

    #[test]
    fn parses_github_remotes() {
        assert_eq!(
            github_full_name("git@github.com:Owner/Repo.git").as_deref(),
            Some("Owner/Repo")
        );
        assert_eq!(
            github_full_name("https://github.com/Owner/Repo").as_deref(),
            Some("Owner/Repo")
        );
        assert_eq!(github_full_name("https://gitlab.com/a/b"), None);
    }
}
