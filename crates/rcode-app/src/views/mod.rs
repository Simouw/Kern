//! Screens, shared overlay components and global key bindings.

pub mod chrome;
pub mod composer;
pub mod context;
pub mod dialog;
pub mod format;
pub mod git;
pub mod inbox;
pub mod menu;
pub mod palette;
pub mod preview;
pub mod review;
pub mod session;
pub mod settings;
pub mod signal;
pub mod timeline;

use gpui::{actions, KeyBinding, Pixels, Point};

#[derive(Clone, Debug)]
pub struct MenuItem {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
    pub icon: Option<&'static str>,
    pub shortcut: Option<String>,
    pub disabled: bool,
    pub danger: bool,
    pub checked: bool,
    pub separator_before: bool,
}

impl MenuItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: None,
            icon: None,
            shortcut: None,
            disabled: false,
            danger: false,
            checked: false,
            separator_before: false,
        }
    }
    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    pub fn separator(mut self) -> Self {
        self.separator_before = true;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

pub struct MenuState {
    pub anchor: Point<Pixels>,
    pub items: Vec<MenuItem>,
    pub selected: usize,
}

actions!(
    rcode,
    [
        TogglePalette,
        NewSession,
        NavInbox,
        NavSessions,
        NavGit,
        NavSettings,
        NavPreview,
        ToggleContext,
        ToggleSignal,
        StopRun,
        SubmitComposer,
        RefreshData,
        PaletteUp,
        PaletteDown,
        CloseOverlay,
        ScrollUp,
        ScrollDown,
        Repaint,
    ]
);

pub fn key_bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("secondary-k", TogglePalette, None),
        KeyBinding::new("secondary-k", TogglePalette, None),
        KeyBinding::new("secondary-n", NewSession, None),
        KeyBinding::new("secondary-n", NewSession, None),
        KeyBinding::new("secondary-1", NavInbox, None),
        KeyBinding::new("secondary-2", NavSessions, None),
        KeyBinding::new("secondary-3", NavGit, None),
        KeyBinding::new("secondary-4", NavSettings, None),
        KeyBinding::new("secondary-5", NavPreview, None),
        KeyBinding::new("secondary-b", ToggleContext, None),
        KeyBinding::new("secondary-j", ToggleSignal, None),
        KeyBinding::new("secondary-.", StopRun, None),
        KeyBinding::new("secondary-enter", SubmitComposer, None),
        KeyBinding::new("secondary-r", RefreshData, None),
        KeyBinding::new("secondary-p", PaletteUp, Some("Palette")),
        KeyBinding::new("secondary-n", PaletteDown, Some("Palette")),
        KeyBinding::new("tab", PaletteDown, Some("Palette")),
        KeyBinding::new("shift-tab", PaletteUp, Some("Palette")),
        KeyBinding::new("escape", CloseOverlay, Some("Palette")),
        KeyBinding::new("escape", CloseOverlay, Some("Overlay")),
        KeyBinding::new("pageup", ScrollUp, Some("RCode")),
        KeyBinding::new("pagedown", ScrollDown, Some("RCode")),
        KeyBinding::new("secondary-shift-r", Repaint, Some("RCode")),
    ]
}
