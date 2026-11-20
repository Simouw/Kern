//! Git stage: status, staging, commit composition, history and diff.

use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, FontWeight, IntoElement, SharedString};

use crate::app::Root;
use crate::kit::{badge, icon, micro, Button, ButtonVariant, IconButton};
use crate::theme::{alpha, Theme, Type, FONT_DISPLAY, FONT_MONO};
use crate::views::format;
use crate::views::review;

pub fn stage(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    let status = root.git.status.clone();
    let path = root.git.path.clone();
    let branch = status
        .as_ref()
        .and_then(|status| status.branch.clone())
        .unwrap_or_else(|| "—".into());
    let ahead = status.as_ref().map(|status| status.ahead).unwrap_or(0);
    let behind = status.as_ref().map(|status| status.behind).unwrap_or(0);
    let staged = status
        .as_ref()
        .map(|status| status.counts.staged)
        .unwrap_or(0);
    let unstaged = status
        .as_ref()
        .map(|status| status.counts.unstaged + status.counts.untracked)
        .unwrap_or(0);
    let is_repo = status
        .as_ref()
        .map(|status| status.is_repo)
        .unwrap_or(false);
    let files = status
        .as_ref()
        .map(|status| status.files.clone())
        .unwrap_or_default();
    let selected = root.git.selected.clone();
    let commits = root.git.commits.clone();
    let branches = root.git.branches.clone();
    let generating = root.git.generating;
    let commit_message = root.git.commit_message.clone();
    let status_error = status.as_ref().and_then(|status| status.error.clone());

    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(Theme::BG)
        .child(
            div()
                .h(px(52.))
                .px(px(22.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .border_b_1()
                .border_color(Theme::BORDER_SOFT)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_GHOST)
                                .child("GIT"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .font_family(FONT_DISPLAY)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_size(px(18.))
                                        .child(format::basename(&path).to_string()),
                                )
                                .child(icon("branch", 12., Theme::TEXT_FAINT))
                                .child(
                                    div()
                                        .text_size(Type::BODY_SM)
                                        .font_family(FONT_MONO)
                                        .text_color(Theme::TEXT_DIM)
                                        .child(branch),
                                )
                                .when(ahead > 0, |element| {
                                    element.child(badge(
                                        format!("↑{ahead}"),
                                        Theme::SUCCESS,
                                        alpha(Theme::SUCCESS, 0.08),
                                    ))
                                })
                                .when(behind > 0, |element| {
                                    element.child(badge(
                                        format!("↓{behind}"),
                                        Theme::WARNING,
                                        alpha(Theme::WARNING, 0.08),
                                    ))
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            Button::new("git-fetch", "Fetch")
                                .variant(ButtonVariant::Ghost)
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| this.git_sync("fetch", cx))),
                        )
                        .child(
                            Button::new("git-pull", "Pull")
                                .variant(ButtonVariant::Ghost)
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| this.git_sync("pull", cx))),
                        )
                        .child(
                            Button::new("git-push", "Push")
                                .icon("arrow-up")
                                .variant(ButtonVariant::Secondary)
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| this.git_sync("push", cx))),
                        )
                        .child(
                            IconButton::new("git-reload", "refresh")
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| this.load_git(cx)))
                                .tooltip("Refresh"),
                        ),
                ),
        )
        .when(!is_repo, |element| {
            element.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .text_size(px(20.))
                            .text_color(Theme::TEXT_DIM)
                            .child("Not a git repository"),
                    )
                    .child(
                        div()
                            .text_size(Type::BODY_SM)
                            .text_color(Theme::TEXT_FAINT)
                            .child(path.clone()),
                    )
                    .when_some(status_error, |element, error| {
                        element.child(
                            div()
                                .text_size(Type::LABEL)
                                .text_color(Theme::DANGER)
                                .child(error),
                        )
                    }),
            )
        })
        .when(is_repo, |element| {
            element.child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    // Left column: commit + files + history
                    .child(
                        div()
                            .w(px(330.))
                            .flex_none()
                            .h_full()
                            .flex()
                            .flex_col()
                            .border_r_1()
                            .border_color(Theme::BORDER_SOFT)
                            .child(
                                div()
                                    .p(px(12.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
                                    .border_b_1()
                                    .border_color(Theme::BORDER_SOFT)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(micro("COMMIT", Theme::TEXT_FAINT))
                                            .child(
                                                Button::new(
                                                    "git-ai",
                                                    if generating {
                                                        "Writing…"
                                                    } else {
                                                        "AI message"
                                                    },
                                                )
                                                .icon("sparkle")
                                                .variant(ButtonVariant::Quiet)
                                                .small()
                                                .loading(generating)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.git_generate_message(cx)
                                                })),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .rounded(px(6.))
                                            .border_1()
                                            .border_color(Theme::BORDER)
                                            .bg(Theme::SURFACE_INSET)
                                            .px(px(2.))
                                            .child(commit_message),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_size(px(10.))
                                                    .font_family(FONT_MONO)
                                                    .text_color(Theme::TEXT_GHOST)
                                                    .child(format!(
                                                        "{staged} STAGED · {unstaged} CHANGES"
                                                    )),
                                            )
                                            .child(
                                                Button::new("git-commit", "Commit")
                                                    .icon("check")
                                                    .variant(ButtonVariant::Primary)
                                                    .small()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.git_commit(cx)
                                                    })),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .id("git-vscroll-1")
                                    .overflow_y_scroll()
                                    .child(file_section("CHANGES", &files, false, &selected, cx))
                                    .child(file_section("STAGED", &files, true, &selected, cx))
                                    .child(
                                        div()
                                            .p(px(12.))
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .child(micro("HISTORY", Theme::TEXT_FAINT))
                                            .children(commits.iter().take(24).map(|commit| {
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(7.))
                                                    .h(px(24.))
                                                    .child(
                                                        div()
                                                            .text_size(px(10.))
                                                            .font_family(FONT_MONO)
                                                            .text_color(Theme::TEXT_GHOST)
                                                            .child(commit.short.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(0.))
                                                            .text_size(Type::LABEL)
                                                            .text_color(Theme::TEXT_DIM)
                                                            .truncate()
                                                            .child(commit.summary.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(9.))
                                                            .font_family(FONT_MONO)
                                                            .text_color(Theme::TEXT_GHOST)
                                                            .child(format::age(commit.time)),
                                                    )
                                            })),
                                    )
                                    .child(
                                        div()
                                            .p(px(12.))
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .child(micro("BRANCHES", Theme::TEXT_FAINT))
                                            .children(
                                                branches.iter().filter(|b| !b.remote).take(12).map(
                                                    |branch| {
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(6.))
                                                            .h(px(24.))
                                                            .child(icon(
                                                                if branch.current {
                                                                    "check"
                                                                } else {
                                                                    "branch"
                                                                },
                                                                11.,
                                                                if branch.current {
                                                                    Theme::SUCCESS
                                                                } else {
                                                                    Theme::TEXT_GHOST
                                                                },
                                                            ))
                                                            .child(
                                                                div()
                                                                    .text_size(Type::BODY_SM)
                                                                    .font_family(FONT_MONO)
                                                                    .text_color(if branch.current {
                                                                        Theme::TEXT
                                                                    } else {
                                                                        Theme::TEXT_DIM
                                                                    })
                                                                    .child(branch.name.clone()),
                                                            )
                                                    },
                                                ),
                                            ),
                                    ),
                            ),
                    )
                    // Right: diff
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .child(review::surface(root, cx)),
                    ),
            )
        })
        .into_any_element()
}

fn file_section(
    label: &'static str,
    files: &[crate::backend::dto::GitFile],
    staged: bool,
    selected: &Option<String>,
    cx: &mut Context<Root>,
) -> impl IntoElement {
    let list: Vec<_> = files
        .iter()
        .filter(|file| file.staged == staged)
        .cloned()
        .collect();
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(12.))
                .pt(px(10.))
                .pb(px(4.))
                .flex()
                .items_center()
                .justify_between()
                .child(micro(label, Theme::TEXT_FAINT))
                .child(
                    div()
                        .text_size(px(9.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .child(list.len().to_string()),
                ),
        )
        .when(list.is_empty(), |element| {
            element.child(
                div()
                    .px(px(12.))
                    .py(px(4.))
                    .text_size(Type::LABEL)
                    .text_color(Theme::TEXT_GHOST)
                    .child("—"),
            )
        })
        .children(list.into_iter().map(|file| {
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
                .id(SharedString::from(format!(
                    "git-stage-file-{staged}-{path}"
                )))
                .mx(px(6.))
                .px(px(8.))
                .h(px(27.))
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
                        .w(px(11.))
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
                        .text_color(if active { Theme::TEXT } else { Theme::TEXT_DIM })
                        .truncate()
                        .child(path.clone()),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("git-toggle-{staged}-{path}")))
                        .px(px(4.))
                        .text_size(px(9.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .cursor_pointer()
                        .hover(|style| style.text_color(Theme::TEXT))
                        .on_click({
                            let stage_path = path.clone();
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.git_stage(stage_path.clone(), staged, cx);
                            })
                        })
                        .child(if staged { "−" } else { "+" }),
                )
        }))
}
