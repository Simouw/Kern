//! The signal rail: status, this turn, context budget, queue, configuration.

use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, IntoElement};

use crate::app::{Root, Surface};
use crate::kit::{badge, icon, key_value_row, meter, micro};
use crate::theme::{alpha, Theme, Type, FONT_MONO};
use crate::views::format;
use crate::views::session::diff_stats;

pub fn panel(root: &mut Root, cx: &mut Context<Root>) -> impl IntoElement {
    let session = root.current.clone();
    let attention = session
        .as_ref()
        .and_then(|session| root.states.get(&session.id))
        .map(|state| state.attention.clone())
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
    let queued = root.queue.len();
    let tokens_used = last_request_tokens(root).unwrap_or(0);
    let session_tokens = tokens_used;
    let cost = session.as_ref().map(|session| session.cost).unwrap_or(0.);
    let context = root.context_used();
    let model = root.model_label();
    let agent = root.agent_label();
    let supervised = !root.never_ask();
    let worktree = session
        .as_ref()
        .map(|session| session.directory.clone())
        .unwrap_or_default();
    let since = session
        .as_ref()
        .and_then(|session| root.states.get(&session.id))
        .map(|state| state.since)
        .unwrap_or(0);
    let current_action = session
        .as_ref()
        .and_then(|session| root.states.get(&session.id))
        .and_then(|state| state.current_action.clone());
    let pending = root.permission.clone();

    let stats = current_turn_stats(root);
    let last = last_turn(root);

    div()
        .w(Theme::SIGNAL)
        .flex_none()
        .h_full()
        .flex()
        .flex_col()
        .bg(Theme::SIDE)
        .border_l_1()
        .border_color(Theme::BORDER_SOFT)
        .id("signal-vscroll-1")
        .overflow_y_scroll()
        .child(
            div()
                .h(px(38.))
                .px(px(14.))
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(Theme::BORDER_SOFT)
                .child(
                    div()
                        .text_size(px(10.))
                        .font_family(FONT_MONO)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(Theme::TEXT_DIM)
                        .child("SIGNAL"),
                )
                .child(
                    div()
                        .id("signal-close")
                        .size(px(20.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(3.))
                        .cursor_pointer()
                        .hover(|style| style.bg(Theme::SURFACE_2))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.signal_open = false;
                            crate::persistence::save(&this.persisted());
                            cx.notify();
                        }))
                        .child(icon("close", 11., Theme::TEXT_GHOST)),
                ),
        )
        .child(section(
            "STATUS",
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(icon("shield", 12., tone))
                        .child(badge(
                            Root::attention_label(&attention),
                            tone,
                            alpha(tone, 0.1),
                        ))
                        .when_some(
                            if since > 0 { Some(since) } else { None },
                            |element, since| {
                                element.child(
                                    div()
                                        .text_size(px(10.))
                                        .font_family(FONT_MONO)
                                        .text_color(Theme::TEXT_GHOST)
                                        .child(format::age(since)),
                                )
                            },
                        ),
                )
                .child(
                    div()
                        .text_size(Type::BODY_SM)
                        .text_color(Theme::TEXT_FAINT)
                        .child(if let Some(pending) = pending {
                            format::shorten(&pending.title, 72)
                        } else if let Some(action) = current_action {
                            format::shorten(&action, 96)
                        } else if attention == "working" {
                            "The agent is working.".to_string()
                        } else {
                            "Waiting for your next prompt.".to_string()
                        }),
                )
                .when(root.permission.is_some(), |element| {
                    element.child(
                        div()
                            .id("signal-review-permission")
                            .text_size(Type::LABEL)
                            .text_color(Theme::TEXT_DIM)
                            .cursor_pointer()
                            .hover(|style| style.text_color(Theme::TEXT))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.surface = Surface::Conversation;
                                cx.notify();
                            }))
                            .child("Open approval →"),
                    )
                }),
        ))
        .child(section(
            "THIS TURN",
            div()
                .flex()
                .flex_col()
                .child(key_value_row(
                    "Started",
                    if stats.started > 0 {
                        format::clock(stats.started)
                    } else {
                        "—".into()
                    },
                    None,
                ))
                .child(key_value_row(
                    "Changed",
                    format!(
                        "{} file{}",
                        stats.files,
                        if stats.files == 1 { "" } else { "s" }
                    ),
                    None,
                ))
                .child(key_value_row(
                    "Delta",
                    format!("+{} −{}", stats.add, stats.del),
                    Some(if stats.failed {
                        Theme::DANGER
                    } else {
                        Theme::TEXT_DIM
                    }),
                ))
                .child(key_value_row("Commands", stats.commands.to_string(), None))
                .child(key_value_row(
                    "Evidence",
                    if stats.test_failed {
                        "tests failing".to_string()
                    } else if stats.test_passed {
                        "tests passed".to_string()
                    } else if stats.commands > 0 {
                        "commands run".to_string()
                    } else {
                        "waiting".to_string()
                    },
                    Some(if stats.test_failed {
                        Theme::DANGER
                    } else if stats.test_passed {
                        Theme::SUCCESS
                    } else {
                        Theme::TEXT_FAINT
                    }),
                )),
        ))
        .child(section(
            format!("CONTEXT"),
            div()
                .flex()
                .flex_col()
                .gap(px(7.))
                .child(meter(
                    context as f32,
                    if context > 0.8 {
                        Theme::DANGER
                    } else {
                        Theme::ACCENT
                    },
                ))
                .child(key_value_row("Used", format::compact(tokens_used), None))
                .child(key_value_row(
                    "Session total",
                    format::compact(session_tokens),
                    None,
                ))
                .child(key_value_row("Cost", format::money(cost), None))
                .child(
                    div()
                        .text_size(px(10.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .child(format!("{:.0}% OF MODEL WINDOW", context * 100.)),
                ),
        ))
        .child(section(
            format!("QUEUE · {queued}"),
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .when(root.queue.is_empty(), |element| {
                    element.child(
                        div()
                            .text_size(Type::LABEL)
                            .text_color(Theme::TEXT_GHOST)
                            .child("Nothing queued."),
                    )
                })
                .children(root.queue.iter().take(5).map(|entry| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(Type::LABEL)
                                .text_color(Theme::TEXT_DIM)
                                .truncate()
                                .child(entry.texts.first().cloned().unwrap_or_default()),
                        )
                        .when(entry.steer, |element| {
                            element.child(badge("STEER", Theme::ACCENT, alpha(Theme::ACCENT, 0.1)))
                        })
                }))
                .when(queued > 5, |element| {
                    element.child(
                        div()
                            .text_size(px(10.))
                            .font_family(FONT_MONO)
                            .text_color(Theme::TEXT_GHOST)
                            .child(format!("+{} more", queued - 5)),
                    )
                }),
        ))
        .child(section(
            "LAST TURN",
            div()
                .flex()
                .flex_col()
                .child(key_value_row(
                    "Outcome",
                    if last.failed {
                        "failed".to_string()
                    } else if last.ended > 0 {
                        "completed".to_string()
                    } else {
                        "—".to_string()
                    },
                    Some(if last.failed {
                        Theme::DANGER
                    } else {
                        Theme::SUCCESS
                    }),
                ))
                .child(key_value_row(
                    "Duration",
                    if last.started > 0 && last.ended > 0 {
                        format::duration(last.started, last.ended)
                    } else {
                        "—".into()
                    },
                    None,
                ))
                .child(key_value_row(
                    "Files",
                    if last.files > 0 {
                        format!("{} · +{} −{}", last.files, last.add, last.del)
                    } else {
                        "—".into()
                    },
                    None,
                ))
                .child(
                    div()
                        .id("signal-open-review")
                        .mt(px(6.))
                        .text_size(Type::LABEL)
                        .text_color(Theme::TEXT_DIM)
                        .cursor_pointer()
                        .hover(|style| style.text_color(Theme::TEXT))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.surface = Surface::Changes;
                            if let Some(session) = this.current.clone() {
                                this.set_git_path(session.directory, cx);
                            }
                            cx.notify();
                        }))
                        .child("Review last turn →"),
                ),
        ))
        .child(div().h(px(1.)).w_full().bg(Theme::BORDER_SOFT))
        .child(
            div()
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(9.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .child("MODEL"),
                )
                .child(
                    div()
                        .text_size(Type::BODY_SM)
                        .text_color(Theme::TEXT_DIM)
                        .child(model),
                )
                .child(
                    div()
                        .mt(px(6.))
                        .text_size(px(9.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .child("AGENT"),
                )
                .child(
                    div()
                        .text_size(Type::BODY_SM)
                        .text_color(Theme::TEXT_DIM)
                        .child(agent),
                )
                .child(
                    div()
                        .mt(px(6.))
                        .text_size(px(9.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .child("MODE"),
                )
                .child(
                    div()
                        .text_size(Type::BODY_SM)
                        .text_color(if supervised {
                            Theme::TEXT_DIM
                        } else {
                            Theme::WARNING
                        })
                        .child(if supervised {
                            "Supervised"
                        } else {
                            "Auto-approve"
                        }),
                )
                .child(
                    div()
                        .mt(px(6.))
                        .text_size(px(9.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .child("WORKTREE"),
                )
                .child(
                    div()
                        .text_size(Type::BODY_SM)
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_DIM)
                        .truncate()
                        .child(worktree),
                ),
        )
}

fn section(title: impl Into<String>, body: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .border_b_1()
        .border_color(Theme::BORDER_SOFT)
        .px(px(14.))
        .py(px(12.))
        .gap(px(8.))
        .child(micro(title.into(), Theme::TEXT_GHOST))
        .child(body)
}

#[derive(Default, Clone, Copy)]
struct Stats {
    started: i64,
    ended: i64,
    files: u32,
    add: u32,
    del: u32,
    commands: u32,
    failed: bool,
    test_passed: bool,
    test_failed: bool,
}

fn last_request_tokens(root: &Root) -> Option<u64> {
    for item in root.timeline.iter().rev() {
        for part in item.parts.iter().rev() {
            if part.kind == "step-finish" {
                if let Some(tokens) = part.tokens.as_ref() {
                    return Some(tokens.input + tokens.output);
                }
            }
        }
    }
    None
}

/// Stats for the most recent user turn (the one being reviewed).
fn current_turn_stats(root: &Root) -> Stats {
    let start = root
        .timeline
        .iter()
        .rposition(|item| item.message.role == "user")
        .unwrap_or(0);
    let mut stats = Stats::default();
    for item in &root.timeline[start..] {
        stats.started = if stats.started == 0 {
            item.message.time_created
        } else {
            stats.started.min(item.message.time_created)
        };
        stats.ended = stats.ended.max(
            item.message
                .time_updated
                .unwrap_or(item.message.time_created),
        );
        for part in &item.parts {
            stats.ended = stats
                .ended
                .max(part.time_updated.or(part.time_end).unwrap_or(0));
            if part.kind != "tool" {
                continue;
            }
            let tool = part.tool.as_deref().unwrap_or_default();
            if matches!(
                tool,
                "write" | "edit" | "patch" | "apply_patch" | "multiedit"
            ) {
                stats.files += 1;
                let (add, del) = diff_stats(part.output.as_deref().unwrap_or_default());
                stats.add += add;
                stats.del += del;
            }
            if matches!(tool, "shell" | "bash" | "execute") {
                stats.commands += 1;
            }
            if part.status.as_deref() == Some("error") {
                stats.failed = true;
            }
        }
    }
    stats
}

fn last_turn(root: &Root) -> Stats {
    let mut last = Stats::default();
    for item in root.timeline.iter().rev() {
        if item.message.role != "assistant" {
            continue;
        }
        last.started = item.message.time_created;
        for part in &item.parts {
            last.ended = last
                .ended
                .max(part.time_updated.or(part.time_end).unwrap_or(0));
            if part.kind == "tool" {
                let tool = part.tool.as_deref().unwrap_or_default();
                if matches!(
                    tool,
                    "write" | "edit" | "patch" | "apply_patch" | "multiedit"
                ) {
                    last.files += 1;
                    let (add, del) = diff_stats(part.output.as_deref().unwrap_or_default());
                    last.add += add;
                    last.del += del;
                }
                if part.status.as_deref() == Some("error") {
                    last.failed = true;
                }
            }
        }
        break;
    }
    last
}
