use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=../../ui/dist");
    let root = Path::new("../../ui/dist");
    let mut files = Vec::new();
    if root.exists() {
        collect(root, root, &mut files);
    }
    files.sort();
    let mut code = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    for (relative, absolute) in files {
        let absolute = absolute.canonicalize().unwrap_or(absolute);
        code.push_str(&format!(
            "({:?}, include_bytes!({:?})),\n",
            relative,
            absolute.to_string_lossy()
        ));
    }
    code.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("ui_assets.rs");
    std::fs::write(out, code).expect("write embedded UI assets");
}

fn collect(root: &Path, directory: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            collect(root, &path, out);
        } else if file_type.is_file() {
            let relative = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((relative, path));
        }
    }
}
