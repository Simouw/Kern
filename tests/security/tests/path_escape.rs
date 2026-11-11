//! Path confinement must hold even for symlinks and `..` segments.

use std::path::Path;

use rcode_core::{Decision, PermissionEngine};
use rcode_schema::PermissionRules;

fn engine(root: &Path) -> PermissionEngine {
    PermissionEngine::new(PermissionRules::default(), root)
}

#[test]
fn traversal_and_sensitive_files_are_denied() {
    let root = tempfile::tempdir().expect("root");
    std::fs::write(root.path().join("ok.txt"), "ok").expect("ok");
    std::fs::create_dir_all(root.path().join("nested")).expect("nested");
    std::fs::write(root.path().join("nested/deep.txt"), "deep").expect("deep");
    std::fs::write(root.path().join(".env"), "TOKEN=secret").expect("env");
    let engine = engine(root.path());

    assert!(engine.resolve(Path::new("ok.txt")).is_ok());
    assert!(engine.resolve(Path::new("nested/../ok.txt")).is_err());
    assert!(engine.resolve(Path::new("../../etc/passwd")).is_err());
    assert!(engine.resolve(Path::new("/etc/passwd")).is_err());
    assert!(engine.resolve(Path::new(".env")).is_err());
    assert_eq!(engine.evaluate("read", "../secret"), Decision::Deny);
    assert_eq!(engine.evaluate("read", ".env"), Decision::Deny);
}

#[cfg(unix)]
#[test]
fn symlinks_escaping_the_workspace_are_denied() {
    let root = tempfile::tempdir().expect("root");
    let outside = tempfile::tempdir().expect("outside");
    let secret = outside.path().join("secret.txt");
    std::fs::write(&secret, "secret").expect("secret");
    let link = root.path().join("link.txt");
    std::os::unix::fs::symlink(&secret, &link).expect("symlink");

    let engine = engine(root.path());
    let error = engine.resolve(Path::new("link.txt")).expect_err("escape");
    assert!(
        error.to_string().contains("outside") || error.to_string().contains("sensitive"),
        "unexpected error: {error}"
    );
}

#[test]
fn write_resolution_allows_new_nested_files_but_not_escapes() {
    let root = tempfile::tempdir().expect("root");
    let engine = engine(root.path());
    let resolved = engine
        .resolve_for_write(Path::new("src/generated/new.txt"))
        .expect("new file");
    assert!(resolved.starts_with(root.path().canonicalize().expect("canonical")));
    assert!(engine
        .resolve_for_write(Path::new("../escape.txt"))
        .is_err());
}
