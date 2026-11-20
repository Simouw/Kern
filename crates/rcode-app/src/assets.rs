//! Embedded fonts, icons and licences.

use std::borrow::Cow;

use anyhow::Result;
use gpui::{AssetSource, SharedString};

mod table {
    include!(concat!(env!("OUT_DIR"), "/embedded_assets.rs"));
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(table::load(path).map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(table::list(path)
            .into_iter()
            .map(SharedString::from)
            .collect())
    }
}

/// Fonts registered with the text system on startup. Bundling them keeps the
/// interface identical on machines without Inter / JetBrains Mono installed.
pub const FONTS: &[&str] = &[
    "fonts/Inter-Regular.ttf",
    "fonts/Inter-Medium.ttf",
    "fonts/Inter-SemiBold.ttf",
    "fonts/Inter-Bold.ttf",
    "fonts/InterDisplay-SemiBold.ttf",
    "fonts/InterDisplay-Bold.ttf",
    "fonts/JetBrainsMono-Regular.ttf",
    "fonts/JetBrainsMono-Medium.ttf",
    "fonts/JetBrainsMono-Bold.ttf",
];

pub fn font_bytes() -> Vec<Cow<'static, [u8]>> {
    FONTS
        .iter()
        .filter_map(|path| table::load(path).map(Cow::Borrowed))
        .collect()
}

/// Icon path for an embedded SVG, e.g. `icon("inbox")`.
pub fn icon_path(name: &str) -> String {
    format!("icons/{name}.svg")
}
