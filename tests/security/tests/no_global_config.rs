//! R-Code must never create or modify another agent's configuration.
//! This test redirects every XDG path into a temporary directory and verifies that
//! opening the store and loading config only touches `rcode` directories.

use std::path::Path;

#[test]
fn paths_and_store_stay_inside_rcode_directories() {
    let home = tempfile::tempdir().expect("home");
    std::env::set_var("HOME", home.path());
    std::env::set_var("XDG_CONFIG_HOME", home.path().join("config"));
    std::env::set_var("XDG_DATA_HOME", home.path().join("data"));
    std::env::set_var("XDG_CACHE_HOME", home.path().join("cache"));

    let paths = rcode_core::Paths::discover();
    paths.ensure().expect("ensure");
    assert!(paths.config.ends_with("rcode"));
    assert!(paths.data.ends_with("rcode"));
    assert!(paths.cache.ends_with("rcode"));
    for path in [&paths.config, &paths.data, &paths.cache] {
        assert!(
            !path.to_string_lossy().contains("opencode"),
            "R-Code path must not reference OpenCode: {}",
            path.display()
        );
    }

    let store = rcode_storage::Store::open(paths.database()).expect("store");
    store
        .kv_set("theme", &serde_json::json!("dark"))
        .expect("kv");
    let _ = rcode_core::load_config(Some(home.path()));

    // No OpenCode directory was created anywhere under the fake home.
    assert_no_opencode(home.path());
}

fn assert_no_opencode(root: &Path) {
    for entry in std::fs::read_dir(root).expect("read").flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        assert_ne!(
            name,
            "opencode",
            "unexpected OpenCode directory {}",
            path.display()
        );
        if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            assert_no_opencode(&path);
        }
    }
}
