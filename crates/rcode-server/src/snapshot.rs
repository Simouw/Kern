//! Workspace checkpoints for the Revert action.
//!
//! A checkpoint stores every tracked file as a content-addressed blob and a
//! JSON manifest as another blob. Reverting restores those files and removes
//! files that were created after the checkpoint, all inside the workspace.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use rcode_storage::Store;

const MAX_FILES: usize = 20_000;
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 256 * 1024 * 1024;
const EXCLUDED: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "target",
    "vendor",
    "dist",
    "build",
    "out",
    ".next",
    ".nuxt",
    ".cache",
    ".turbo",
    ".parcel-cache",
    ".venv",
    "venv",
    "__pycache__",
    ".rcode",
    ".rcode-backup",
    "coverage",
];

#[derive(Debug, thiserror::Error)]
pub enum SnapshotError {
    #[error("snapshot is too large (limit: 20k files / 256 MiB)")]
    TooLarge,
    #[error("invalid snapshot: {0}")]
    Invalid(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("storage: {0}")]
    Storage(#[from] rcode_storage::Error),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ManifestFile {
    path: String,
    hash: String,
    size: u64,
    #[serde(default)]
    mode: Option<u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Manifest {
    files: Vec<ManifestFile>,
    #[serde(default)]
    complete: bool,
}

#[derive(Clone, Debug)]
pub struct SnapshotRef {
    pub hash: String,
    pub files: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreStats {
    pub restored: usize,
    pub removed: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffEntry {
    pub path: String,
    pub status: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDiff {
    pub added: usize,
    pub modified: usize,
    pub deleted: usize,
    pub files: Vec<DiffEntry>,
}

fn hash(bytes: &[u8]) -> String {
    let mut digest = Sha256::new();
    digest.update(bytes);
    hex::encode(digest.finalize())
}

pub(crate) fn excluded(name: &str) -> bool {
    EXCLUDED.contains(&name)
}

fn collect_files(
    directory: &Path,
    output: &mut Vec<PathBuf>,
    total: &mut u64,
    enforce_limits: bool,
) -> Result<(), SnapshotError> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if excluded(&name) {
            continue;
        }
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            collect_files(&path, output, total, enforce_limits)?;
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        let size = entry.metadata()?.len();
        if enforce_limits
            && (size > MAX_FILE_BYTES
                || *total + size > MAX_TOTAL_BYTES
                || output.len() >= MAX_FILES)
        {
            return Err(SnapshotError::TooLarge);
        }
        *total += size;
        output.push(path);
    }
    Ok(())
}

fn relative(root: &Path, path: &Path) -> Result<String, SnapshotError> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| SnapshotError::Invalid("path leaves the workspace".into()))?;
    if relative
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(SnapshotError::Invalid("path traversal".into()));
    }
    Ok(relative.to_string_lossy().replace('\\', "/"))
}

fn safe_join(root: &Path, relative: &str) -> Result<PathBuf, SnapshotError> {
    let path = Path::new(relative);
    if path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(SnapshotError::Invalid("unsafe snapshot path".into()));
    }
    Ok(root.join(path))
}

/// Captures the workspace. Returns `Ok(None)` when snapshots are unavailable
/// because the workspace exceeds the safety limits; the caller continues the
/// run without a revert checkpoint.
pub fn capture(store: &Store, root: &Path) -> Result<Option<SnapshotRef>, SnapshotError> {
    if !root.is_dir() {
        return Ok(None);
    }
    let mut files = Vec::new();
    let mut total = 0u64;
    if let Err(error) = collect_files(root, &mut files, &mut total, true) {
        if matches!(error, SnapshotError::TooLarge) {
            return Ok(None);
        }
        return Err(error);
    }
    files.sort();
    let mut manifest = Manifest {
        files: Vec::with_capacity(files.len()),
        complete: true,
    };
    for path in &files {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(_) => continue,
        };
        let digest = hash(&bytes);
        store.put_blob("application/octet-stream", &bytes)?;
        let mode = {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::metadata(path)
                    .ok()
                    .map(|metadata| metadata.permissions().mode())
            }
            #[cfg(not(unix))]
            {
                None
            }
        };
        manifest.files.push(ManifestFile {
            path: relative(root, path)?,
            hash: digest,
            size: bytes.len() as u64,
            mode,
        });
    }
    let manifest_bytes =
        serde_json::to_vec(&manifest).map_err(|error| SnapshotError::Invalid(error.to_string()))?;
    let manifest_hash = hash(&manifest_bytes);
    store.put_blob("application/json", &manifest_bytes)?;
    Ok(Some(SnapshotRef {
        hash: manifest_hash,
        files: manifest
            .files
            .iter()
            .map(|file| file.path.clone())
            .collect(),
    }))
}

fn load_manifest(store: &Store, hash: &str) -> Result<Manifest, SnapshotError> {
    let (_, bytes) = store
        .get_blob(hash)?
        .ok_or_else(|| SnapshotError::Invalid("snapshot manifest not found".into()))?;
    serde_json::from_slice(&bytes).map_err(|error| SnapshotError::Invalid(error.to_string()))
}

pub fn restore(
    store: &Store,
    root: &Path,
    manifest_hash: &str,
) -> Result<RestoreStats, SnapshotError> {
    let manifest = load_manifest(store, manifest_hash)?;
    if !manifest.complete {
        return Err(SnapshotError::Invalid("snapshot is incomplete".into()));
    }
    let mut expected = HashSet::new();
    let mut restored = 0usize;
    for file in &manifest.files {
        let path = safe_join(root, &file.path)?;
        let Some((_, bytes)) = store.get_blob(&file.hash)? else {
            return Err(SnapshotError::Invalid(format!(
                "blob missing for {}",
                file.path
            )));
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, &bytes)?;
        #[cfg(unix)]
        if let Some(mode) = file.mode {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(mode));
        }
        expected.insert(file.path.clone());
        restored += 1;
    }

    let mut current = Vec::new();
    let mut total = 0u64;
    collect_files(root, &mut current, &mut total, false)?;
    let mut removed = 0usize;
    for path in current {
        let relative_path = relative(root, &path)?;
        if !expected.contains(&relative_path) {
            fs::remove_file(path)?;
            removed += 1;
        }
    }
    Ok(RestoreStats { restored, removed })
}

pub fn diff(
    store: &Store,
    root: &Path,
    manifest_hash: &str,
) -> Result<SnapshotDiff, SnapshotError> {
    let manifest = load_manifest(store, manifest_hash)?;
    let expected: BTreeMap<String, String> = manifest
        .files
        .into_iter()
        .map(|file| (file.path, file.hash))
        .collect();
    let mut entries = Vec::new();
    let mut added = 0usize;
    let mut modified = 0usize;
    let mut deleted = 0usize;
    for (path, expected_hash) in &expected {
        let absolute = safe_join(root, path)?;
        match fs::read(&absolute) {
            Ok(bytes) if hash(&bytes) == *expected_hash => {}
            Ok(_) => {
                modified += 1;
                entries.push(DiffEntry {
                    path: path.clone(),
                    status: "modified".into(),
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                deleted += 1;
                entries.push(DiffEntry {
                    path: path.clone(),
                    status: "deleted".into(),
                });
            }
            Err(error) => return Err(error.into()),
        }
    }
    let mut current = Vec::new();
    let mut total = 0u64;
    collect_files(root, &mut current, &mut total, false)?;
    for path in current {
        let relative_path = relative(root, &path)?;
        if !expected.contains_key(&relative_path) {
            added += 1;
            entries.push(DiffEntry {
                path: relative_path,
                status: "added".into(),
            });
        }
    }
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(SnapshotDiff {
        added,
        modified,
        deleted,
        files: entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn snapshot_restores_modified_and_removes_new_files() {
        let store = Store::open_memory().expect("store");
        let dir = tempdir().expect("tmp");
        fs::write(dir.path().join("keep.txt"), "before").expect("write");
        fs::create_dir_all(dir.path().join("src")).expect("dir");
        fs::write(dir.path().join("src/code.rs"), "fn main() {}").expect("write");
        let snapshot = capture(&store, dir.path())
            .expect("capture")
            .expect("snapshot");

        fs::write(dir.path().join("keep.txt"), "after").expect("write");
        fs::write(dir.path().join("new.txt"), "new").expect("write");
        fs::write(dir.path().join("large.bin"), vec![0u8; 3 * 1024 * 1024]).expect("write");
        fs::remove_file(dir.path().join("src/code.rs")).expect("remove");

        let diff = diff(&store, dir.path(), &snapshot.hash).expect("diff");
        assert_eq!(diff.modified, 1);
        assert_eq!(diff.added, 2);
        assert_eq!(diff.deleted, 1);

        let stats = restore(&store, dir.path(), &snapshot.hash).expect("restore");
        assert_eq!(stats.restored, 2);
        assert_eq!(stats.removed, 2);
        assert_eq!(
            fs::read_to_string(dir.path().join("keep.txt")).expect("read"),
            "before"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("src/code.rs")).expect("read"),
            "fn main() {}"
        );
        assert!(!dir.path().join("new.txt").exists());
        assert!(!dir.path().join("large.bin").exists());
    }

    #[test]
    fn excluded_directories_are_not_snapshotted() {
        let store = Store::open_memory().expect("store");
        let dir = tempdir().expect("tmp");
        fs::create_dir_all(dir.path().join("node_modules/pkg")).expect("dir");
        fs::write(dir.path().join("node_modules/pkg/index.js"), "no").expect("write");
        fs::write(dir.path().join("main.rs"), "yes").expect("write");
        let snapshot = capture(&store, dir.path())
            .expect("capture")
            .expect("snapshot");
        assert_eq!(snapshot.files, vec!["main.rs"]);
    }
}
