//! Settings: connection, models, permissions, shortcuts, about.

use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, FontWeight, IntoElement, SharedString};

use crate::app::{Root, SettingsSection};
use crate::kit::{badge, icon, key_value_row, micro, Button, ButtonVariant};
use crate::theme::{alpha, Theme, Type, FONT_DISPLAY, FONT_MONO};
use crate::views::format;

pub fn stage(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    let section = root.settings_section;
    let body = match section {
        SettingsSection::General => general(root, cx),
        SettingsSection::Connection => connection(root, cx),
        SettingsSection::Models => models(root, cx),
        SettingsSection::Permissions => permissions(root, cx),
        SettingsSection::Shortcuts => shortcuts(cx),
        SettingsSection::About => about(),
    };

    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(Theme::BG)
        .child(
            div()
                .px(px(28.))
                .pt(px(22.))
                .pb(px(14.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(micro("SETTINGS", Theme::TEXT_FAINT))
                .child(
                    div()
                        .font_family(FONT_DISPLAY)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(26.))
                        .text_color(Theme::TEXT)
                        .child(section.label()),
                ),
        )
        .child(div().h(px(1.)).bg(Theme::BORDER_SOFT))
        .child(
            div()
                .flex_1()
                .min_h(px(0.))
                .id("settings-vscroll-1")
                .overflow_y_scroll()
                .child(
                    div()
                        .max_w(px(760.))
                        .mx_auto()
                        .px(px(28.))
                        .py(px(22.))
                        .flex()
                        .flex_col()
                        .gap(px(22.))
                        .child(body),
                ),
        )
        .into_any_element()
}

fn block(title: &'static str, hint: &'static str, body: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(Type::BODY_LG)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Theme::TEXT)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(Type::BODY_SM)
                        .text_color(Theme::TEXT_FAINT)
                        .child(hint),
                ),
        )
        .child(
            div()
                .rounded(px(7.))
                .border_1()
                .border_color(Theme::BORDER_SOFT)
                .bg(Theme::SIDE)
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(body),
        )
}

fn row(label: &'static str, hint: &'static str, control: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(18.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(Type::BODY)
                        .text_color(Theme::TEXT_DIM)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(Type::LABEL)
                        .text_color(Theme::TEXT_GHOST)
                        .child(hint),
                ),
        )
        .child(control)
}

fn toggle(
    element_id: &'static str,
    value: bool,
    cx: &mut Context<Root>,
    on_toggle: impl Fn(&mut Root, &mut Context<Root>) + 'static,
) -> impl IntoElement {
    div()
        .id(crate::kit::id(element_id))
        .w(px(34.))
        .h(px(18.))
        .rounded(px(999.))
        .bg(if value {
            Theme::SUCCESS
        } else {
            Theme::SURFACE_3
        })
        .p(px(2.))
        .flex()
        .items_center()
        .cursor_pointer()
        .justify_start()
        .child(
            div()
                .size(px(14.))
                .rounded(px(999.))
                .bg(if value { Theme::BG } else { Theme::TEXT_FAINT })
                .when(value, |element| element.ml(px(16.))),
        )
        .on_click(cx.listener(move |this, _, _, cx| on_toggle(this, cx)))
}

fn general(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    let context_open = root.context_open;
    let signal_open = root.signal_open;
    let detail = root.detail;
    let projects = root.projects.len();
    let sessions = root.sessions.len();
    div()
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(block(
            "Workspace",
            "R-Code is local: the agent, the database and the server stay on this machine.",
            div()
                .flex()
                .flex_col()
                .child(key_value_row("Projects", projects.to_string(), None))
                .child(key_value_row("Sessions", sessions.to_string(), None))
                .child(key_value_row(
                    "Engine",
                    format!("R-Code {}", env!("CARGO_PKG_VERSION")),
                    None,
                ))
                .child(key_value_row("UI", "GPUI (native)", None)),
        ))
        .child(block(
            "Layout",
            "Panels are per-window state; the work stage always keeps its measure.",
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(row(
                    "Session list",
                    "Show the contextual list beside the rail",
                    toggle("toggle-context", context_open, cx, |this, cx| {
                        this.context_open = !this.context_open;
                        crate::persistence::save(&this.persisted());
                        cx.notify();
                    }),
                ))
                .child(row(
                    "Signal rail",
                    "Status, context budget, queue and model",
                    toggle("toggle-signal", signal_open, cx, |this, cx| {
                        this.signal_open = !this.signal_open;
                        crate::persistence::save(&this.persisted());
                        cx.notify();
                    }),
                ))
                .child(row(
                    "Transcript detail",
                    "Compact hides activity bodies; Full expands every tool",
                    div().flex().items_center().gap(px(2.)).children(
                        [
                            crate::app::Detail::Compact,
                            crate::app::Detail::Standard,
                            crate::app::Detail::Full,
                        ]
                        .into_iter()
                        .map(|option| {
                            let active = detail == option;
                            div()
                                .id(SharedString::from(format!(
                                    "settings-detail-{}",
                                    option.slug()
                                )))
                                .h(px(26.))
                                .px(px(9.))
                                .flex()
                                .items_center()
                                .rounded(px(4.))
                                .bg(if active {
                                    Theme::SURFACE_2
                                } else {
                                    Theme::SIDE
                                })
                                .text_size(Type::BODY_SM)
                                .text_color(if active {
                                    Theme::TEXT
                                } else {
                                    Theme::TEXT_FAINT
                                })
                                .cursor_pointer()
                                .hover(|style| style.bg(Theme::SURFACE_2))
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.set_detail(option, cx)),
                                )
                                .child(option.label())
                        }),
                    ),
                )),
        ))
        .child(block(
            "Keyboard",
            "Shortcuts are global unless a text field owns the key.",
            div()
                .flex()
                .flex_col()
                .child(key_value_row(
                    "Commands",
                    format!("{}+K", format::mod_key()),
                    None,
                ))
                .child(key_value_row("New session", "⌘N", None))
                .child(key_value_row(
                    "Inbox / Sessions / Git / Settings",
                    "⌘1 … ⌘4",
                    None,
                ))
                .child(key_value_row("Toggle session list", "⌘B", None))
                .child(key_value_row("Toggle signal rail", "⌘J", None))
                .child(key_value_row("Stop the run", "⌘.", None))
                .child(key_value_row("Send prompt", "⌘↵", None)),
        ))
        .into_any_element()
}

fn connection(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    let auth = root.auth.clone();
    let connected = auth
        .as_ref()
        .and_then(|auth| auth.get("connected"))
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    let credentials = auth
        .as_ref()
        .and_then(|auth| auth.get("credentials"))
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    let device = root.device.clone();
    let usage = root.usage.clone();
    let providers = root.providers.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(block(
            "OpenCode Console",
            "Device flow. The device code never leaves this machine; only the user code reaches the window.",
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(crate::kit::dot(
                            if connected { Theme::SUCCESS } else { Theme::TEXT_FAINT },
                            6.,
                        ))
                        .child(
                            div()
                                .text_size(Type::BODY)
                                .text_color(if connected { Theme::TEXT } else { Theme::TEXT_DIM })
                                .child(if connected { "Connected" } else { "Not connected" }),
                        )
                        .when(connected, |element| {
                            element.child(badge("CONSOLE", Theme::ACCENT, alpha(Theme::ACCENT, 0.1)))
                        }),
                )
                .children(credentials.iter().map(|credential| {
                    let label = credential
                        .get("label")
                        .and_then(|value| value.as_str())
                        .unwrap_or("Credential")
                        .to_string();
                    let method = credential
                        .get("method")
                        .and_then(|value| value.as_str())
                        .unwrap_or("")
                        .to_string();
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(Type::BODY_SM)
                                .text_color(Theme::TEXT_DIM)
                                .child(format!("{label} · {method}")),
                        )
                        .child(
                            Button::new("logout", "Log out")
                                .variant(ButtonVariant::Ghost)
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| this.logout_provider("opencode", cx))),
                        )
                }))
                .when(!connected, |element| {
                    element.child(
                        Button::new("device-start", "Connect with device flow")
                            .icon("lock")
                            .variant(ButtonVariant::Primary)
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| this.start_device_login(cx))),
                    )
                })
                .when_some(device, |element, device| {
                    element
                        .child(
                            div()
                                .rounded(px(6.))
                                .border_1()
                                .border_color(Theme::BORDER)
                                .bg(Theme::SURFACE_INSET)
                                .p(px(12.))
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .font_family(FONT_MONO)
                                        .text_color(Theme::TEXT_GHOST)
                                        .child("USER CODE"),
                                )
                                .child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(px(20.))
                                        .text_color(Theme::ACCENT)
                                        .child(device.code.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(Type::LABEL)
                                        .text_color(Theme::TEXT_FAINT)
                                        .child(device.uri.clone()),
                                )
                                .when_some(device.error, |element, error| {
                                    element.child(
                                        div()
                                            .text_size(Type::LABEL)
                                            .text_color(Theme::DANGER)
                                            .child(error),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    Button::new("device-open", "Open verification page")
                                        .icon("external")
                                        .variant(ButtonVariant::Secondary)
                                        .small()
                                        .on_click({
                                            let uri = device.uri.clone();
                                            cx.listener(move |this, _, _, cx| {
                                                if let Err(error) = open::that(&uri) {
                                                    this.report(format!("Could not open browser: {error}"), cx);
                                                }
                                            })
                                        }),
                                )
                                .when(!device.connected, |element| {
                                    element.child(
                                        div()
                                            .text_size(Type::LABEL)
                                            .text_color(Theme::TEXT_GHOST)
                                            .child("Waiting for approval…"),
                                    )
                                }),
                        )
                }),
        ))
        .child(block(
            "Usage",
            "OpenCode Go rolling, weekly and monthly meters, when connected.",
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .when_some(usage.as_ref().and_then(|usage| usage.go.clone()), |element, go| {
                    element
                        .child(meter_row("Rolling", go.rolling.percent, go.rolling.resets_at.clone()))
                        .child(meter_row("Weekly", go.weekly.percent, go.weekly.resets_at.clone()))
                        .child(meter_row("Monthly", go.monthly.percent, go.monthly.resets_at.clone()))
                })
                .when(usage.as_ref().and_then(|usage| usage.go.clone()).is_none(), |element| {
                    element.child(
                        div()
                            .text_size(Type::BODY_SM)
                            .text_color(Theme::TEXT_FAINT)
                            .child("No usage data. Connect a Console account, or use an API key provider."),
                    )
                }),
        ))
        .child(block(
            "Providers",
            "Detected from configuration and environment. Keys stay in the keyring or vault.",
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .children(providers.iter().map(|provider| {
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(crate::kit::dot(
                                    if provider.configured || provider.env_ready { Theme::SUCCESS } else { Theme::TEXT_GHOST },
                                    5.,
                                ))
                                .child(
                                    div()
                                        .text_size(Type::BODY_SM)
                                        .text_color(Theme::TEXT_DIM)
                                        .child(provider.name.clone()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_GHOST)
                                .child(format!("{} MODELS", provider.model_count)),
                        )
                }))
                .when(providers.is_empty(), |element| {
                    element.child(
                        div()
                            .text_size(Type::BODY_SM)
                            .text_color(Theme::TEXT_FAINT)
                            .child("Loading providers…"),
                    )
                }),
        ))
        .into_any_element()
}

fn meter_row(label: &'static str, percent: f64, resets: String) -> impl IntoElement {
    let fraction = (percent / 100.).clamp(0., 1.) as f32;
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(Type::BODY_SM)
                        .text_color(Theme::TEXT_DIM)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_FAINT)
                        .child(format!("{:.0}% · {resets}", percent)),
                ),
        )
        .child(crate::kit::meter(
            fraction,
            if percent > 85. {
                Theme::DANGER
            } else {
                Theme::ACCENT
            },
        ))
}

fn models(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    let models = root.models.clone();
    let current = root.model.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(block(
            "Catalog",
            "Routing is by `provider/model`. Reasoning and tool support come from the catalog.",
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div().flex().items_center().justify_end().child(
                        Button::new("models-refresh", "Refresh catalog")
                            .icon("refresh")
                            .variant(ButtonVariant::Ghost)
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| this.load_models(cx))),
                    ),
                )
                .children(models.iter().take(120).map(|model| {
                    let id = format!("{}/{}", model.provider_id, model.model_id);
                    let selected = current.as_deref() == Some(id.as_str());
                    let id_for_click = id.clone();
                    div()
                        .id(SharedString::from(format!("settings-model-{id}")))
                        .px(px(8.))
                        .h(px(34.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .rounded(px(4.))
                        .when(selected, |element| element.bg(Theme::SURFACE_2))
                        .cursor_pointer()
                        .hover(|style| style.bg(Theme::SURFACE_2))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_model(id_for_click.clone(), cx);
                            this.settings_section = SettingsSection::Models;
                        }))
                        .child(icon(
                            if selected { "check-circle" } else { "circle" },
                            12.,
                            if selected {
                                Theme::ACCENT
                            } else {
                                Theme::TEXT_GHOST
                            },
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(Type::BODY_SM)
                                        .text_color(if selected {
                                            Theme::TEXT
                                        } else {
                                            Theme::TEXT_DIM
                                        })
                                        .truncate()
                                        .child(model.label().to_string()),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.))
                                        .font_family(FONT_MONO)
                                        .text_color(Theme::TEXT_GHOST)
                                        .child(format!(
                                            "{} · {} · {} ctx",
                                            format::provider_label(&model.provider_id),
                                            model.model_id,
                                            format::compact(model.context)
                                        )),
                                ),
                        )
                        .when(model.reasoning, |element| {
                            element.child(badge("REASONING", Theme::TEXT_FAINT, Theme::SURFACE))
                        })
                        .when(model.tool_call, |element| {
                            element.child(badge("TOOLS", Theme::TEXT_FAINT, Theme::SURFACE))
                        })
                })),
        ))
        .into_any_element()
}

fn permissions(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    let never_ask = root.never_ask();
    div()
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(block(
            "Approvals",
            "R-Code pauses before a sensitive tool. The decision is always visible in the transcript.",
            div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(row(
                    "Ask for every sensitive action",
                    "Recommended. Bash, edits outside the worktree and network calls wait for you.",
                    toggle("toggle-never-ask", !never_ask, cx, move |this, cx| {
                        let next = !this.never_ask();
                        this.set_never_ask(!next, cx);
                    }),
                ))
                .child(
                    div()
                        .rounded(px(5.))
                        .bg(Theme::SURFACE_INSET)
                        .border_1()
                        .border_color(Theme::BORDER_SOFT)
                        .px(px(10.))
                        .py(px(8.))
                        .text_size(Type::LABEL)
                        .text_color(Theme::TEXT_FAINT)
                        .child("Auto-approve is a convenience, not a sandbox: the agent still runs with your user permissions. Prefer explicit denies for destructive commands."),
                ),
        ))
        .child(block(
            "Current policy",
            "Read from the workspace configuration.",
            div()
                .flex()
                .flex_col()
                .child(key_value_row(
                    "Mode",
                    if never_ask { "auto-approve".to_string() } else { "supervised".to_string() },
                    Some(if never_ask { Theme::WARNING } else { Theme::SUCCESS }),
                ))
                .child(key_value_row(
                    "Confinement",
                    "worktree",
                    None,
                ))
                .child(key_value_row("Server", "127.0.0.1 · per-process token", None)),
        ))
        .into_any_element()
}

fn shortcuts(cx: &mut Context<Root>) -> AnyElement {
    let _ = cx;
    let rows = [
        (
            "Commands",
            if cfg!(target_os = "macos") {
                "⌘K"
            } else {
                "Ctrl+K"
            },
        ),
        (
            "New session",
            if cfg!(target_os = "macos") {
                "⌘N"
            } else {
                "Ctrl+N"
            },
        ),
        (
            "Inbox",
            if cfg!(target_os = "macos") {
                "⌘1"
            } else {
                "Ctrl+1"
            },
        ),
        (
            "Sessions",
            if cfg!(target_os = "macos") {
                "⌘2"
            } else {
                "Ctrl+2"
            },
        ),
        (
            "Git",
            if cfg!(target_os = "macos") {
                "⌘3"
            } else {
                "Ctrl+3"
            },
        ),
        (
            "Settings",
            if cfg!(target_os = "macos") {
                "⌘4"
            } else {
                "Ctrl+4"
            },
        ),
        (
            "Toggle session list",
            if cfg!(target_os = "macos") {
                "⌘B"
            } else {
                "Ctrl+B"
            },
        ),
        (
            "Toggle signal rail",
            if cfg!(target_os = "macos") {
                "⌘J"
            } else {
                "Ctrl+J"
            },
        ),
        (
            "Stop run",
            if cfg!(target_os = "macos") {
                "⌘."
            } else {
                "Ctrl+."
            },
        ),
        (
            "Send prompt",
            if cfg!(target_os = "macos") {
                "⌘↵"
            } else {
                "Ctrl+Enter"
            },
        ),
        ("Close overlay", "esc"),
        ("Palette navigation", "↑ ↓"),
    ];
    div()
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(block(
            "Keyboard",
            "Every decision has a key. Lists are reachable by mouse and keyboard.",
            div()
                .flex()
                .flex_col()
                .children(rows.into_iter().map(|(label, keys)| {
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .h(px(28.))
                        .child(
                            div()
                                .text_size(Type::BODY_SM)
                                .text_color(Theme::TEXT_DIM)
                                .child(label),
                        )
                        .child(
                            div()
                                .px(px(6.))
                                .h(px(20.))
                                .flex()
                                .items_center()
                                .rounded(px(3.))
                                .border_1()
                                .border_color(Theme::BORDER_SOFT)
                                .bg(Theme::SURFACE)
                                .text_size(px(10.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_FAINT)
                                .child(keys),
                        )
                })),
        ))
        .into_any_element()
}

fn about() -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(block(
            "R-Code",
            "A local control room for coding agents. Rust engine, GPUI interface.",
            div()
                .flex()
                .flex_col()
                .child(key_value_row(
                    "Version",
                    env!("CARGO_PKG_VERSION").to_string(),
                    None,
                ))
                .child(key_value_row("UI", "GPUI 0.2.2", None))
                .child(key_value_row("Engine", "rcode-agent", None))
                .child(key_value_row("Transport", "HTTP + SSE on loopback", None))
                .child(key_value_row("Storage", "SQLite", None)),
        ))
        .child(block(
            "Credits and licences",
            "Third-party components retain their own licences.",
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(credit("GPUI", "Apache-2.0 · Zed Industries"))
                .child(credit("Inter", "SIL Open Font License 1.1"))
                .child(credit("JetBrains Mono", "SIL Open Font License 1.1"))
                .child(credit("R-Code", "MIT"))
                .child(
                    div()
                        .text_size(Type::LABEL)
                        .text_color(Theme::TEXT_GHOST)
                        .child("Component provenance is documented in docs/GPUI_MIGRATION.md."),
                ),
        ))
        .into_any_element()
}

fn credit(name: &'static str, licence: &'static str) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(Type::BODY_SM)
                .text_color(Theme::TEXT_DIM)
                .child(name),
        )
        .child(
            div()
                .text_size(Type::LABEL)
                .text_color(Theme::TEXT_FAINT)
                .child(licence),
        )
}
