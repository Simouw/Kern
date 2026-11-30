//! Embedded webview assets. The build script embeds `ui/dist` when it exists, so a
//! single `rcode` binary can serve the UI without external files. When the UI has
//! not been built, the server falls back to the minimal page.

include!(concat!(env!("OUT_DIR"), "/ui_assets.rs"));

pub fn get(path: &str) -> Option<&'static [u8]> {
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    FILES
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, bytes)| *bytes)
}

pub fn index() -> Option<&'static [u8]> {
    get("index.html")
}

pub fn has_assets() -> bool {
    !FILES.is_empty()
}

pub fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_paths_are_none() {
        assert!(get("/definitely/not/here.js").is_none());
    }
}
