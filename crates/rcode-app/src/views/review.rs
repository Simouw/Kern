//! Changes surface: the session's worktree diff, the review boundary.

use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, FontWeight, IntoElement, SharedString};

use crate::app::Root;
use crate::kit::{badge, icon, Button, ButtonVariant, IconButton};
use crate::theme::{alpha, Theme, Type, FONT_MONO};
use crate::views::format;
use crate::views::session::{changed_files, diff_stats};

pub fn surface(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    let status = root.git.status.clone();
    let selected = root.git.selected.clone();
    let diff = root.git.diff.clone();
    let files = status
        .as_ref()
        .map(|status| status.files.clone())
        .unwrap_or_default();
    let session_id = root.current.as_ref().map(|session| session.id.clone());
    let touched = changed_files(root);
    let title = status
        .as_ref()
        .and_then(|status| status.root.clone())
        .map(|root| format::basename(&root).to_string())
        .unwrap_or_else(|| "worktree".into());
    let branch = status
        .as_ref()
        .and_then(|status| status.branch.clone())
        .unwrap_or_else(|| "—".into());
    let staged = files.iter().filter(|file| file.staged).count();
    let unstaged = files.len() - staged;

    div()
        .flex_1()
        .min_h(px(0.))
        .flex()
        .flex_col()
        .bg(Theme::BG)
        .child(
            div()
                .h(px(44.))
                .px(px(18.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .border_b_1()
                .border_color(Theme::BORDER_SOFT)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(icon("diff", 14., Theme::TEXT_FAINT))
                        .child(
                            div()
                                .text_size(Type::BODY_SM)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(Theme::TEXT_DIM)
                                .child(title),
                        )
                        .child(div().w(px(1.)).h(px(12.)).bg(Theme::BORDER_SOFT))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(icon("branch", 11., Theme::TEXT_GHOST))
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .font_family(FONT_MONO)
                                        .text_color(Theme::TEXT_FAINT)
                                        .child(branch),
                                ),
                        )
                        .child(badge(
                            format!("{staged} STAGED"),
                            Theme::SUCCESS,
                            alpha(Theme::SUCCESS, 0.08),
                        ))
                        .child(badge(
                            format!("{unstaged} UNSTAGED"),
                            Theme::WARNING,
                            alpha(Theme::WARNING, 0.08),
                        ))
                        .when(!touched.is_empty(), |element| {
                            element.child(badge(
                                format!("{} TOUCHED THIS SESSION", touched.len()),
                                Theme::TEXT_FAINT,
                                Theme::SURFACE,
                            ))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            Button::new("review-mark", "Mark reviewed")
                                .icon("check")
                                .variant(ButtonVariant::Ghost)
                                .small()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(session_id) = session_id.clone() {
                                        this.post::<serde_json::Value, _>(
                                            cx,
                                            format!("/api/session/{session_id}/reviewed"),
                                            serde_json::json!({}),
                                            |this, result, cx| match result {
                                                Ok(_) => this.notify("Turn marked reviewed", cx),
                                                Err(error) => this.report(error, cx),
                                            },
                                        );
                                    }
                                })),
                        )
                        .child(
                            IconButton::new("review-refresh", "refresh")
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| this.load_git(cx)))
                                .tooltip("Refresh diff"),
                        ),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .child(
                    div()
                        .w(px(250.))
                        .flex_none()
                        .h_full()
                        .flex()
                        .flex_col()
                        .border_r_1()
                        .border_color(Theme::BORDER_SOFT)
                        .bg(Theme::SIDE)
                        .id("review-vscroll-1")
                        .overflow_y_scroll()
                        .child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .text_size(px(9.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_GHOST)
                                .child("WORKTREE"),
                        )
                        .when(files.is_empty(), |element| {
                            element.child(
                                div()
                                    .px(px(12.))
                                    .py(px(8.))
                                    .text_size(Type::LABEL)
                                    .text_color(Theme::TEXT_GHOST)
                                    .child("No changes."),
                            )
                        })
                        .children(files.into_iter().map(|file| {
                            let path = file.path.clone();
                            let active = selected.as_deref() == Some(path.as_str());
                            let status = file
                                .status
                                .chars()
                                .next()
                                .unwrap_or('M')
                                .to_string()
                                .to_uppercase();
                            let tone = match status.as_str() {
                                "A" => Theme::SUCCESS,
                                "D" => Theme::DANGER,
                                _ => Theme::WARNING,
                            };
                            div()
                                .id(SharedString::from(format!("review-file-{path}")))
                                .mx(px(6.))
                                .px(px(8.))
                                .h(px(28.))
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .rounded(px(4.))
                                .when(active, |element| element.bg(Theme::SURFACE_2))
                                .cursor_pointer()
                                .hover(|style| style.bg(alpha(Theme::SURFACE_2, 0.6)))
                                .on_click({
                                    let select_path = path.clone();
                                    cx.listener(move |this, _, _, cx| {
                                        this.git.selected = Some(select_path.clone());
                                        this.load_git_diff(cx);
                                        cx.notify();
                                    })
                                })
                                .child(
                                    div()
                                        .w(px(12.))
                                        .text_size(px(10.))
                                        .font_family(FONT_MONO)
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(tone)
                                        .child(status),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .text_size(Type::BODY_SM)
                                        .text_color(if active {
                                            Theme::TEXT
                                        } else {
                                            Theme::TEXT_DIM
                                        })
                                        .truncate()
                                        .child(path),
                                )
                        }))
                        .when(!touched.is_empty(), |element| {
                            element.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .px(px(12.))
                                            .py(px(8.))
                                            .text_size(px(9.))
                                            .font_family(FONT_MONO)
                                            .text_color(Theme::TEXT_GHOST)
                                            .child("TOUCHED BY AGENT"),
                                    )
                                    .children(touched.into_iter().map(|(path, add, del, _)| {
                                        div()
                                            .px(px(12.))
                                            .h(px(24.))
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(icon("file", 11., Theme::TEXT_GHOST))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.))
                                                    .text_size(px(11.))
                                                    .font_family(FONT_MONO)
                                                    .text_color(Theme::TEXT_FAINT)
                                                    .truncate()
                                                    .child(path),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(9.))
                                                    .font_family(FONT_MONO)
                                                    .text_color(Theme::SUCCESS)
                                                    .child(format!("+{add}")),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(9.))
                                                    .font_family(FONT_MONO)
                                                    .text_color(Theme::DANGER)
                                                    .child(format!("−{del}")),
                                            )
                                    })),
                            )
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .h_full()
                        .child(diff_view(root, diff, cx)),
                ),
        )
        .into_any_element()
}

fn diff_view(
    root: &mut Root,
    diff: Option<crate::backend::dto::GitDiff>,
    _cx: &mut Context<Root>,
) -> AnyElement {
    let Some(diff) = diff else {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .text_size(Type::BODY_SM)
                    .text_color(Theme::TEXT_GHOST)
                    .child("Select a file to see its diff."),
            )
            .into_any_element();
    };
    let _ = root;
    let header_label = format!(
        "{}{}",
        diff.path,
        if diff.staged { " · staged" } else { "" }
    );
    if diff.binary {
        return div()
            .size_full()
            .flex()
            .flex_col()
            .child(diff_header(header_label))
            .child(
                div()
                    .p(px(18.))
                    .text_size(Type::BODY_SM)
                    .text_color(Theme::TEXT_FAINT)
                    .child("Binary file — no text diff."),
            )
            .into_any_element();
    }
    if diff.patch.trim().is_empty() {
        return div()
            .size_full()
            .flex()
            .flex_col()
            .child(diff_header(header_label))
            .child(
                div()
                    .p(px(18.))
                    .text_size(Type::BODY_SM)
                    .text_color(Theme::TEXT_FAINT)
                    .child("No textual changes for this file."),
            )
            .into_any_element();
    }

    let (add, del) = diff_stats(&diff.patch);
    let lines: Vec<(u32, String, gpui::Hsla, gpui::Hsla)> = diff
        .patch
        .lines()
        .enumerate()
        .map(|(index, line)| {
            let (ink, bg) = if line.starts_with("+++") || line.starts_with("---") {
                (Theme::TEXT_FAINT, Theme::SURFACE_INSET)
            } else if line.starts_with("@@") {
                (Theme::INFO, alpha(Theme::INFO, 0.05))
            } else if line.starts_with('+') {
                (Theme::SUCCESS, alpha(Theme::SUCCESS, 0.06))
            } else if line.starts_with('-') {
                (Theme::DANGER, alpha(Theme::DANGER, 0.06))
            } else {
                (Theme::TEXT_DIM, Theme::SURFACE_INSET)
            };
            (index as u32 + 1, line.to_string(), ink, bg)
        })
        .collect();

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(34.))
                .px(px(14.))
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(Theme::BORDER_SOFT)
                .child(
                    div()
                        .text_size(px(11.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_DIM)
                        .child(header_label),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::SUCCESS)
                                .child(format!("+{add}")),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::DANGER)
                                .child(format!("−{del}")),
                        ),
                ),
        )
        .child(
            div()
                .id("diff-scroll")
                .flex_1()
                .min_h(px(0.))
                .id("review-vscroll-2")
                .overflow_y_scroll()
                .id("review-hscroll-1")
                .overflow_x_scroll()
                .bg(Theme::SURFACE_INSET)
                .font_family(FONT_MONO)
                .text_size(px(12.))
                .line_height(px(19.))
                .children(lines.into_iter().map(|(number, line, ink, bg)| {
                    div()
                        .flex()
                        .flex_none()
                        .bg(bg)
                        .child(
                            div()
                                .w(px(44.))
                                .pr(px(8.))
                                .text_size(px(10.))
                                .text_color(Theme::TEXT_GHOST)
                                .text_right()
                                .child(number.to_string()),
                        )
                        .child(
                            div()
                                .px(px(8.))
                                .text_color(ink)
                                .whitespace_nowrap()
                                .child(line),
                        )
                })),
        )
        .into_any_element()
}

fn diff_header(label: String) -> impl IntoElement {
    div()
        .h(px(34.))
        .px(px(14.))
        .flex()
        .items_center()
        .border_b_1()
        .border_color(Theme::BORDER_SOFT)
        .child(
            div()
                .text_size(px(11.))
                .font_family(FONT_MONO)
                .text_color(Theme::TEXT_DIM)
                .child(label),
        )
}
