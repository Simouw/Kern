//! Titlebar, global rail and transient chrome.

use gpui::prelude::*;
use gpui::{
    div, px, App, Context, FontWeight, Hsla, IntoElement, MouseButton, SharedString, Window,
};

use crate::app::{Root, Toast, View};
use crate::kit::{badge, icon, IconButton};
use crate::theme::{alpha, Theme, Type, FONT_DISPLAY, FONT_MONO, FONT_SANS};
use crate::views::format;

/// Window chrome: brand, workspace, command hint, window controls.
pub fn titlebar(root: &mut Root, cx: &mut Context<Root>) -> impl IntoElement {
    let project = root
        .current
        .as_ref()
        .map(|session| format::basename(&session.directory).to_string())
        .or_else(|| {
            root.ui
                .project_filter
                .as_ref()
                .map(|id| root.project_name(id))
        })
        .unwrap_or_else(|| "All projects".into());
    let branch = root
        .git
        .status
        .as_ref()
        .and_then(|status| status.branch.clone())
        .filter(|_| root.view == View::Git || root.current.is_some());
    let needs = root.needs_count();

    div()
        .h(px(36.))
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .bg(Theme::SIDE)
        .border_b_1()
        .border_color(Theme::BORDER_SOFT)
        .px(px(10.))
        .gap(px(10.))
        .child(brand_mark())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(11.))
                        .font_family(FONT_MONO)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(Theme::TEXT_DIM)
                        .child("R-CODE"),
                )
                .child(div().w(px(1.)).h(px(12.)).bg(Theme::BORDER))
                .child(
                    div()
                        .text_size(Type::BODY_SM)
                        .text_color(Theme::TEXT_FAINT)
                        .child(project),
                )
                .when_some(branch, |element, branch| {
                    element
                        .child(div().text_color(Theme::TEXT_GHOST).child("/"))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(icon("branch", 12., Theme::TEXT_FAINT))
                                .child(
                                    div()
                                        .text_size(Type::BODY_SM)
                                        .text_color(Theme::TEXT_DIM)
                                        .child(branch),
                                ),
                        )
                }),
        )
        // Drag region.
        .child(div().id("titlebar-drag").flex_1().h_full().on_mouse_down(
            MouseButton::Left,
            |event, window, _cx| {
                if event.click_count == 2 {
                    window.titlebar_double_click();
                } else {
                    window.start_window_move();
                }
            },
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .when(needs > 0, |element| {
                    element.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .child(crate::kit::dot(Theme::WARNING, 5.))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .font_family(FONT_MONO)
                                    .text_color(Theme::WARNING)
                                    .child(format!(
                                        "{needs} NEED{}",
                                        if needs == 1 { "S" } else { "" }
                                    )),
                            ),
                    )
                })
                .child(
                    div()
                        .id("titlebar-palette")
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .h(px(22.))
                        .px(px(7.))
                        .rounded(px(4.))
                        .bg(Theme::SURFACE)
                        .border_1()
                        .border_color(Theme::BORDER_SOFT)
                        .cursor_pointer()
                        .hover(|style| style.bg(Theme::SURFACE_2))
                        .on_click(cx.listener(|this, _, _, cx| this.open_palette(cx)))
                        .child(icon("search", 11., Theme::TEXT_FAINT))
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_FAINT)
                                .child("COMMANDS"),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_GHOST)
                                .child(if cfg!(target_os = "macos") {
                                    "⌘K"
                                } else {
                                    "CTRL K"
                                }),
                        ),
                )
                .child(window_controls(cx)),
        )
}

fn brand_mark() -> impl IntoElement {
    let bars = [7.0, 12.0, 16.0, 11.0, 14.0, 6.0];
    div().flex().items_end().gap(px(2.)).h(px(17.)).child(
        div()
            .flex()
            .items_end()
            .gap(px(2.))
            .children(bars.iter().map(|height| {
                div()
                    .w(px(2.5))
                    .h(px(*height))
                    .rounded(px(1.))
                    .bg(Theme::ACCENT)
            })),
    )
}

fn window_controls(cx: &mut Context<Root>) -> impl IntoElement {
    let _ = cx;
    div()
        .flex()
        .items_center()
        .gap(px(2.))
        .child(
            div()
                .id("win-min")
                .size(px(26.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .cursor_pointer()
                .hover(|style| style.bg(Theme::SURFACE_2))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.minimize_window())
                .child(div().w(px(9.)).h(px(1.)).bg(Theme::TEXT_DIM)),
        )
        .child(
            div()
                .id("win-max")
                .size(px(26.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .cursor_pointer()
                .hover(|style| style.bg(Theme::SURFACE_2))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.zoom_window())
                .child(
                    div()
                        .size(px(8.))
                        .border_1()
                        .border_color(Theme::TEXT_DIM)
                        .rounded(px(1.)),
                ),
        )
        .child(
            div()
                .id("win-close")
                .size(px(26.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .cursor_pointer()
                .hover(|style| style.bg(alpha(Theme::DANGER, 0.9)))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.remove_window())
                .child(icon("close", 12., Theme::TEXT_DIM)),
        )
}

/// The 64px global rail. Navigation, attention count, panel toggles.
pub fn rail(root: &mut Root, cx: &mut Context<Root>) -> impl IntoElement {
    let needs = root.needs_count();
    let working = root.working_count();
    let view = root.view;
    div()
        .w(Theme::RAIL)
        .flex_none()
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .bg(Theme::SIDE)
        .border_r_1()
        .border_color(Theme::BORDER_SOFT)
        .py(px(10.))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .flex_1()
                .child(rail_item(
                    "rail-inbox",
                    "inbox",
                    "Inbox",
                    view == View::Inbox,
                    Some(needs),
                    cx.listener(|this, _, _, cx| this.navigate(View::Inbox, cx)),
                ))
                .child(rail_item(
                    "rail-sessions",
                    "chat",
                    "Sessions",
                    view == View::Sessions || view == View::Session,
                    None,
                    cx.listener(|this, _, _, cx| this.navigate(View::Sessions, cx)),
                ))
                .child(rail_item(
                    "rail-git",
                    "branch",
                    "Git",
                    view == View::Git,
                    None,
                    cx.listener(|this, _, _, cx| this.navigate(View::Git, cx)),
                ))
                .child(rail_item(
                    "rail-preview",
                    "eye",
                    "Preview",
                    view == View::Preview,
                    None,
                    cx.listener(|this, _, _, cx| this.navigate(View::Preview, cx)),
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .child(div().w(px(18.)).h(px(1.)).bg(Theme::BORDER_SOFT).my(px(4.)))
                .child(
                    div()
                        .id("rail-working")
                        .size(px(34.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(5.))
                        .when(working > 0, |element| {
                            element.child(badge(
                                working.to_string(),
                                Theme::ACCENT_INK,
                                Theme::ACCENT,
                            ))
                        })
                        .when(working == 0, |element| {
                            element.child(crate::kit::dot(Theme::TEXT_GHOST, 5.))
                        })
                        .tooltip(crate::kit::text_tooltip(if working > 0 {
                            format!(
                                "{working} session{} working",
                                if working == 1 { "" } else { "s" }
                            )
                        } else {
                            "No agent running".into()
                        })),
                )
                .child(
                    IconButton::new("rail-context", "panel-left")
                        .selected(root.context_open)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.context_open = !this.context_open;
                            crate::persistence::save(&this.persisted());
                            cx.notify();
                        })),
                )
                .child(
                    IconButton::new("rail-signal", "panel-right")
                        .selected(root.signal_open)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.signal_open = !this.signal_open;
                            crate::persistence::save(&this.persisted());
                            cx.notify();
                        })),
                )
                .child(rail_item(
                    "rail-settings",
                    "sliders",
                    "Settings",
                    view == View::Settings,
                    None,
                    cx.listener(|this, _, _, cx| this.navigate(View::Settings, cx)),
                ))
                .child(
                    div()
                        .mt(px(6.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(3.))
                        .child(crate::kit::dot(Theme::SUCCESS, 5.))
                        .child(
                            div()
                                .text_size(px(8.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_GHOST)
                                .child("LOCAL"),
                        ),
                ),
        )
}

fn rail_item(
    element_id: &'static str,
    icon_name: &'static str,
    label: &'static str,
    active: bool,
    count: Option<usize>,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(element_id)
        .relative()
        .w(px(44.))
        .h(px(40.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .bg(if active {
            Theme::SURFACE_2
        } else {
            Theme::SIDE
        })
        .when(!active, |element| {
            element.hover(|style| style.bg(alpha(Theme::SURFACE_2, 0.7)))
        })
        .cursor_pointer()
        .on_click(on_click)
        .child(icon(
            icon_name,
            17.,
            if active {
                Theme::TEXT
            } else {
                Theme::TEXT_FAINT
            },
        ))
        .when(active, |element| {
            element.child(
                div()
                    .absolute()
                    .left(px(-10.))
                    .top(px(9.))
                    .bottom(px(9.))
                    .w(px(2.))
                    .rounded(px(1.))
                    .bg(Theme::ACCENT),
            )
        })
        .when_some(count.filter(|count| *count > 0), |element, count| {
            element.child(
                div()
                    .absolute()
                    .top(px(5.))
                    .right(px(5.))
                    .size(px(14.))
                    .rounded(px(999.))
                    .bg(Theme::WARNING)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_size(px(9.))
                            .font_family(FONT_MONO)
                            .font_weight(FontWeight::BOLD)
                            .text_color(Theme::ACCENT_INK)
                            .child(if count > 9 {
                                "9+".to_string()
                            } else {
                                count.to_string()
                            }),
                    ),
            )
        })
        .tooltip(crate::kit::text_tooltip(label))
}

/// Bottom-center toast, R-Code tone: flat surface with a status dot.
pub fn toast(root: &mut Root, toast: &Toast, cx: &mut Context<Root>) -> impl IntoElement {
    let _ = root;
    let tone = toast.tone;
    let text = toast.text.clone();
    div()
        .absolute()
        .bottom(px(26.))
        .left(px(0.))
        .right(px(0.))
        .flex()
        .justify_center()
        .child(
            div()
                .id("toast")
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .h(px(34.))
                .rounded(px(6.))
                .bg(Theme::SURFACE_3)
                .border_1()
                .border_color(Theme::BORDER)
                .shadow_lg()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toast = None;
                    cx.notify();
                }))
                .child(crate::kit::dot(tone, 6.))
                .child(
                    div()
                        .text_size(Type::BODY_SM)
                        .text_color(Theme::TEXT)
                        .child(text),
                ),
        )
}

/// Section header used by the context panel and stage surfaces.
pub fn section_header(
    title: impl Into<SharedString>,
    trailing: Option<SharedString>,
) -> impl IntoElement {
    div()
        .h(px(38.))
        .px(px(12.))
        .flex()
        .items_center()
        .justify_between()
        .border_b_1()
        .border_color(Theme::BORDER_SOFT)
        .child(
            div()
                .text_size(px(10.))
                .font_family(FONT_SANS)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Theme::TEXT_DIM)
                .child(title.into()),
        )
        .children(trailing.map(|trailing| {
            div()
                .text_size(px(10.))
                .font_family(FONT_MONO)
                .text_color(Theme::TEXT_GHOST)
                .child(trailing)
        }))
}

/// Empty state block: mark, headline, hint.
pub fn empty_state(title: &'static str, hint: &'static str) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .child(brand_mark())
        .child(
            div()
                .font_family(FONT_DISPLAY)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(20.))
                .text_color(Theme::TEXT_DIM)
                .child(title),
        )
        .child(
            div()
                .text_size(Type::BODY_SM)
                .text_color(Theme::TEXT_FAINT)
                .text_center()
                .max_w(px(360.))
                .child(hint),
        )
}

/// Small "status" label with dot, used in headers and cards.
pub fn status_label(text: impl Into<SharedString>, tone: Hsla) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(crate::kit::dot(tone, 5.))
        .child(
            div()
                .text_size(px(10.))
                .font_family(FONT_MONO)
                .font_weight(FontWeight::MEDIUM)
                .text_color(tone)
                .child(text.into()),
        )
}
