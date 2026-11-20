//! Session stage: header, surfaces and the turn ledger.

use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, FontWeight, IntoElement, SharedString};

use crate::app::{Detail, Root, Surface};
use crate::kit::{badge, icon, Button, ButtonVariant};
use crate::theme::{alpha, Theme, Type, FONT_DISPLAY, FONT_MONO};
use crate::views::chrome::{empty_state, status_label};
use crate::views::{composer, format, review, timeline};

pub fn stage(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    let Some(session) = root.current.clone() else {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(Theme::BG)
            .child(empty_state(
                "No session open",
                "Pick a session from the inbox, or start a new one.",
            ))
            .into_any_element();
    };

    let changed = changed_files(root);
    let changed_count = changed.len();
    let attention = root
        .states
        .get(&session.id)
        .map(|state| state.attention.clone())
        .or_else(|| {
            root.inbox
                .iter()
                .find(|entry| entry.session.id == session.id)
                .map(|entry| entry.state.attention.clone())
        })
        .unwrap_or_else(|| {
            if root.busy {
                "working".into()
            } else {
                "idle".into()
            }
        });
    let tone = match attention.as_str() {
        "needs_you" => Theme::WARNING,
        "working" => Theme::ACCENT,
        "done" => Theme::SUCCESS,
        _ => Theme::TEXT_FAINT,
    };
    let project = root.project_name(&session.project_id);
    let directory = session.directory.clone();
    let title = session.label().to_string();
    let _session_id = session.id.clone();
    let read_only = session.read_only;
    let adopt_id = session.id.clone();

    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(Theme::BG)
        .min_w(px(0.))
        // Header
        .child(
            div()
                .px(px(22.))
                .pt(px(16.))
                .pb(px(12.))
                .flex()
                .items_start()
                .justify_between()
                .gap(px(16.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .min_w(px(0.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .font_family(FONT_MONO)
                                        .text_color(Theme::TEXT_GHOST)
                                        .child(project.to_uppercase()),
                                )
                                .when(
                                    format::basename(&directory).to_uppercase()
                                        != project.to_uppercase(),
                                    |element| {
                                        element
                                            .child(
                                                div()
                                                    .text_color(Theme::TEXT_GHOST)
                                                    .text_size(px(10.))
                                                    .child("/"),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(10.))
                                                    .font_family(FONT_MONO)
                                                    .text_color(Theme::TEXT_GHOST)
                                                    .truncate()
                                                    .child(
                                                        format::basename(&directory).to_uppercase(),
                                                    ),
                                            )
                                    },
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .font_family(FONT_DISPLAY)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_size(px(22.))
                                        .text_color(Theme::TEXT)
                                        .truncate()
                                        .child(title),
                                )
                                .child(status_label(Root::attention_label(&attention), tone))
                                .when(read_only, |element| {
                                    element.child(badge(
                                        "READ ONLY",
                                        Theme::WARNING,
                                        alpha(Theme::WARNING, 0.1),
                                    ))
                                }),
                        )
                        .child(
                            div()
                                .text_size(Type::LABEL)
                                .text_color(Theme::TEXT_FAINT)
                                .truncate()
                                .child(directory),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .when(read_only, |element| {
                            element.child(
                                Button::new("adopt-session", "Adopt")
                                    .icon("lock")
                                    .variant(ButtonVariant::Primary)
                                    .small()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.adopt_session(adopt_id.clone(), cx);
                                    })),
                            )
                        })
                        .child(
                            Button::new(
                                "review-button",
                                if changed_count > 0 {
                                    format!("Review {changed_count}")
                                } else {
                                    "Review".into()
                                },
                            )
                            .icon("diff")
                            .variant(if changed_count > 0 {
                                ButtonVariant::Secondary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.surface = Surface::Changes;
                                let path = this
                                    .current
                                    .as_ref()
                                    .map(|session| session.directory.clone())
                                    .unwrap_or_default();
                                if !path.is_empty() {
                                    this.set_git_path(path, cx);
                                }
                                cx.notify();
                            })),
                        )
                        .child(
                            Button::new("preview-button", "Preview")
                                .icon("eye")
                                .variant(ButtonVariant::Ghost)
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.surface = Surface::Preview;
                                    this.load_studio(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("session-more")
                                .size(px(24.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(5.))
                                .cursor_pointer()
                                .hover(|style| style.bg(Theme::SURFACE_2))
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(
                                        move |this, event: &gpui::MouseDownEvent, _, cx| {
                                            let anchor = event.position;
                                            let items = vec![
                                                crate::views::MenuItem::new(
                                                    "rename",
                                                    "Rename session",
                                                )
                                                .icon("pencil"),
                                                crate::views::MenuItem::new(
                                                    "refresh",
                                                    "Reload transcript",
                                                )
                                                .icon("refresh"),
                                                crate::views::MenuItem::new(
                                                    "delete",
                                                    "Delete session",
                                                )
                                                .icon("trash")
                                                .danger()
                                                .separator(),
                                            ];
                                            this.open_menu(anchor, items, cx);
                                        },
                                    ),
                                )
                                .child(icon("more-horizontal", 15., Theme::TEXT_FAINT)),
                        ),
                ),
        )
        // Surface tabs
        .child(
            div()
                .px(px(22.))
                .h(Theme::TABS)
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(Theme::BORDER_SOFT)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .child(tab(root, cx, "Conversation", Surface::Conversation, None))
                        .child(tab(
                            root,
                            cx,
                            "Changes",
                            Surface::Changes,
                            Some(changed_count),
                        ))
                        .child(tab(root, cx, "Preview", Surface::Preview, None)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .child(detail_label("DETAIL", Theme::TEXT_GHOST))
                        .children(
                            [Detail::Compact, Detail::Standard, Detail::Full]
                                .into_iter()
                                .map(|detail| {
                                    let active = root.detail == detail;
                                    div()
                                        .id(SharedString::from(format!("detail-{}", detail.slug())))
                                        .px(px(6.))
                                        .h(px(20.))
                                        .flex()
                                        .items_center()
                                        .rounded(px(3.))
                                        .text_size(px(9.))
                                        .font_family(FONT_MONO)
                                        .text_color(if active {
                                            Theme::TEXT
                                        } else {
                                            Theme::TEXT_FAINT
                                        })
                                        .bg(if active { Theme::SURFACE_2 } else { Theme::BG })
                                        .cursor_pointer()
                                        .hover(|style| style.bg(Theme::SURFACE_2))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_detail(detail, cx);
                                        }))
                                        .child(detail.label().to_uppercase())
                                }),
                        ),
                ),
        )
        // Surface content
        .child(match root.surface {
            Surface::Conversation => div()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .flex_col()
                .child(timeline::timeline(root, cx))
                .child(composer::composer(root, cx))
                .into_any_element(),
            Surface::Changes => review::surface(root, cx),
            Surface::Preview => crate::views::preview::surface(root, cx),
        })
        .into_any_element()
}

fn detail_label(text: &'static str, color: gpui::Hsla) -> impl IntoElement {
    div()
        .px(px(4.))
        .text_size(px(9.))
        .font_family(FONT_MONO)
        .text_color(color)
        .child(text)
}

fn tab(
    root: &mut Root,
    cx: &mut Context<Root>,
    label: &'static str,
    surface: Surface,
    count: Option<usize>,
) -> impl IntoElement {
    let active = root.surface == surface;
    let session_directory = root
        .current
        .as_ref()
        .map(|session| session.directory.clone());
    div()
        .id(SharedString::from(format!("surface-{label}")))
        .h(Theme::TABS)
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(6.))
        .relative()
        .cursor_pointer()
        .text_size(Type::BODY)
        .text_color(if active {
            Theme::TEXT
        } else {
            Theme::TEXT_FAINT
        })
        .border_b_1()
        .border_color(if active { Theme::TEXT } else { Theme::BG })
        .on_click(cx.listener(move |this, _event, _, cx| {
            this.surface = surface;
            if surface == Surface::Changes {
                if let Some(path) = session_directory.clone() {
                    this.set_git_path(path, cx);
                }
            }
            if surface == Surface::Preview {
                this.load_studio(cx);
            }
            cx.notify();
        }))
        .child(label)
        .children(
            count
                .filter(|count| *count > 0)
                .map(|count| badge(count.to_string(), Theme::TEXT_FAINT, Theme::SURFACE_3)),
        )
}

/// Files touched in this session, derived from edit tools.
pub fn changed_files(root: &Root) -> Vec<(String, u32, u32, String)> {
    let mut files: Vec<(String, u32, u32, String)> = Vec::new();
    for item in &root.timeline {
        for part in &item.parts {
            if part.kind != "tool" {
                continue;
            }
            let tool = part.tool.as_deref().unwrap_or_default();
            if !matches!(
                tool,
                "write" | "edit" | "patch" | "apply_patch" | "multiedit"
            ) {
                continue;
            }
            let path = part
                .input
                .as_ref()
                .and_then(|input| input.get("path").or_else(|| input.get("file")))
                .and_then(|value| value.as_str())
                .map(str::to_owned)
                .or_else(|| part.title.clone())
                .unwrap_or_else(|| tool.to_string());
            let (add, del) = diff_stats(part.output.as_deref().unwrap_or_default());
            if let Some(existing) = files.iter_mut().find(|file| file.0 == path) {
                existing.1 += add;
                existing.2 += del;
            } else {
                files.push((path, add, del, part.status.clone().unwrap_or_default()));
            }
        }
    }
    files
}

pub fn diff_stats(output: &str) -> (u32, u32) {
    let mut add = 0;
    let mut del = 0;
    for line in output.lines().take(4000) {
        if line.starts_with('+') && !line.starts_with("+++") {
            add += 1;
        }
        if line.starts_with('-') && !line.starts_with("---") {
            del += 1;
        }
    }
    (add, del)
}

pub fn small_meta(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_size(px(10.))
        .font_family(FONT_MONO)
        .text_color(Theme::TEXT_GHOST)
        .child(text.into())
}
