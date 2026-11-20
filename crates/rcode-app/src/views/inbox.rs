//! Inbox (attention before inventory) and the sessions table.

use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, FontWeight, IntoElement, SharedString};

use crate::app::Root;
use crate::backend::dto::InboxEntry;
use crate::kit::{badge, icon, micro, Button, ButtonVariant};
use crate::theme::{alpha, Theme, Type, FONT_DISPLAY, FONT_MONO};
use crate::views::chrome::{empty_state, status_label};
use crate::views::format;

pub fn stage(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    let needs = root.inbox_groups().0;
    let working = root.inbox_groups().1;
    let done = root.inbox_groups().2;
    let has_sessions = !root.sessions.is_empty();

    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(Theme::BG)
        .child(
            div()
                .px(px(28.))
                .pt(px(24.))
                .pb(px(18.))
                .flex()
                .items_end()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(micro("CONTROL ROOM", Theme::TEXT_FAINT))
                        .child(
                            div()
                                .font_family(FONT_DISPLAY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(30.))
                                .text_color(Theme::TEXT)
                                .child("What needs you now"),
                        )
                        .child(
                            div()
                                .text_size(Type::BODY)
                                .text_color(Theme::TEXT_FAINT)
                                .child("Approvals, questions and finished turns, across every project."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            Button::new("inbox-refresh", "Refresh")
                                .icon("refresh")
                                .variant(ButtonVariant::Ghost)
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| this.refresh_inbox(cx))),
                        )
                        .child(
                            Button::new("inbox-compose", "New session")
                                .icon("plus")
                                .variant(ButtonVariant::Primary)
                                .on_click(cx.listener(|this, _, _, cx| this.open_new_session_dialog(cx))),
                        ),
                ),
        )
        .child(
            div()
                .px(px(28.))
                .flex_1()
                .min_h(px(0.))
                .id("inbox-vscroll-1").overflow_y_scroll()
                .pb(px(28.))
                .flex()
                .flex_col()
                .gap(px(24.))
                .when(needs.is_empty() && working.is_empty() && (!has_sessions || done.is_empty()), |element| {
                    element.child(
                        div()
                            .h(px(280.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(empty_state(
                                "All clear",
                                "No approvals are waiting. Start a session, or pick one from the list.",
                            )),
                    )
                })
                .when(!needs.is_empty(), |element| {
                    element.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(section_label("NEEDS YOU", Some(needs.len().to_string())))
                            .children(needs.iter().map(|entry| attention_card(entry, cx))),
                    )
                })
                .when(!working.is_empty(), |element| {
                    element.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(section_label("WORKING", Some(working.len().to_string())))
                            .children(working.iter().map(|entry| working_row(entry, cx))),
                    )
                })
                .when(!done.is_empty(), |element| {
                    element.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(section_label("RECENTLY FINISHED", Some(done.len().to_string())))
                            .children(done.iter().take(8).map(|entry| working_row(entry, cx))),
                    )
                }),
        )
        .into_any_element()
}

fn section_label(text: &'static str, count: Option<String>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .pb(px(2.))
        .child(micro(text, Theme::TEXT_FAINT))
        .children(count.map(|count| {
            div()
                .text_size(px(10.))
                .font_family(FONT_MONO)
                .text_color(Theme::TEXT_GHOST)
                .child(count)
        }))
}

fn attention_card(entry: &InboxEntry, cx: &mut Context<Root>) -> AnyElement {
    let session_id = entry.session.id.clone();
    let title = entry.session.label().to_string();
    let project = entry
        .project
        .as_ref()
        .map(|project| project.label().to_string())
        .unwrap_or_default();
    let pending = entry.pending.clone();
    let permission_id = pending.as_ref().map(|pending| pending.id.clone());
    let pending_title = pending
        .as_ref()
        .map(|pending| pending.title.clone())
        .unwrap_or_else(|| entry.state.current_action.clone().unwrap_or_default());
    let permission = pending
        .as_ref()
        .map(|pending| pending.permission.clone())
        .unwrap_or_default();
    let pattern = pending
        .as_ref()
        .map(|pending| pending.pattern.clone())
        .unwrap_or_default();
    let age = format::age(entry.state.updated.max(entry.session.time_updated));
    let queued = entry.queued;
    let needs_review = entry.state.attention == "done";

    div()
        .w_full()
        .rounded(px(8.))
        .border_1()
        .border_color(alpha(Theme::WARNING, 0.28))
        .bg(alpha(Theme::WARNING, 0.04))
        .p(px(16.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(status_label(
                                    if needs_review {
                                        "READY TO REVIEW"
                                    } else {
                                        "NEEDS APPROVAL"
                                    },
                                    if needs_review {
                                        Theme::SUCCESS
                                    } else {
                                        Theme::WARNING
                                    },
                                ))
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .font_family(FONT_MONO)
                                        .text_color(Theme::TEXT_GHOST)
                                        .child(age),
                                ),
                        )
                        .child(
                            div()
                                .font_family(FONT_DISPLAY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(20.))
                                .text_color(Theme::TEXT)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(Type::BODY_SM)
                                .text_color(Theme::TEXT_FAINT)
                                .child(if project.is_empty() {
                                    format::shorten(&entry.session.directory, 60)
                                } else {
                                    format!(
                                        "{project} · {}",
                                        format::shorten(&entry.session.directory, 46)
                                    )
                                }),
                        ),
                )
                .child(
                    Button::new("open", "Open")
                        .icon("arrow-right")
                        .trailing_icon("arrow-right")
                        .variant(ButtonVariant::Secondary)
                        .small()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_session(session_id.clone(), cx);
                        })),
                ),
        )
        .when(
            !pending_title.is_empty() || !pattern.is_empty(),
            |element| {
                element.child(
                    div()
                        .rounded(px(6.))
                        .bg(Theme::SURFACE_INSET)
                        .border_1()
                        .border_color(Theme::BORDER_SOFT)
                        .px(px(12.))
                        .py(px(10.))
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(icon("terminal", 13., Theme::TEXT_FAINT))
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .font_family(FONT_MONO)
                                        .text_color(Theme::WARNING)
                                        .child(permission.to_uppercase()),
                                ),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(Type::BODY_SM)
                                .text_color(Theme::TEXT)
                                .child(if pattern.is_empty() {
                                    pending_title.clone()
                                } else {
                                    pattern.clone()
                                }),
                        )
                        .when_some(
                            pending.as_ref().filter(|_| !pending_title.is_empty()),
                            |element, _| {
                                element.child(
                                    div()
                                        .text_size(Type::LABEL)
                                        .text_color(Theme::TEXT_FAINT)
                                        .child(pending_title.clone()),
                                )
                            },
                        ),
                )
            },
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .when(queued > 0, |element| {
                            element.child(badge(
                                format!("{queued} queued"),
                                Theme::TEXT_FAINT,
                                Theme::SURFACE_3,
                            ))
                        })
                        .child(
                            div()
                                .text_size(Type::LABEL)
                                .text_color(Theme::TEXT_GHOST)
                                .child(if needs_review {
                                    "Turn finished — review the changes."
                                } else if pending.is_some() {
                                    "The run is waiting on this decision."
                                } else {
                                    "Waiting for your answer."
                                }),
                        ),
                )
                .child(div().flex().items_center().gap(px(6.)).when_some(
                    permission_id,
                    |element, permission_id| {
                        element
                            .child(
                                Button::new("allow", "Allow")
                                    .icon("check")
                                    .variant(ButtonVariant::Primary)
                                    .small()
                                    .on_click({
                                        let id = permission_id.clone();
                                        cx.listener(move |this, _, _, cx| {
                                            this.reply_permission(id.clone(), true, cx);
                                        })
                                    }),
                            )
                            .child(
                                Button::new("deny", "Deny")
                                    .variant(ButtonVariant::Ghost)
                                    .small()
                                    .on_click({
                                        let id = permission_id.clone();
                                        cx.listener(move |this, _, _, cx| {
                                            this.open_deny_dialog(id.clone(), cx);
                                        })
                                    }),
                            )
                    },
                )),
        )
        .into_any_element()
}

fn working_row(entry: &InboxEntry, cx: &mut Context<Root>) -> AnyElement {
    let session_id = entry.session.id.clone();
    let title = entry.session.label().to_string();
    let age = format::age(entry.state.updated.max(entry.session.time_updated));
    let working = entry.state.attention == "working";
    let tone = if working {
        Theme::ACCENT
    } else {
        Theme::SUCCESS
    };
    let project = entry
        .project
        .as_ref()
        .map(|project| project.label().to_string())
        .unwrap_or_default();
    let detail = entry
        .state
        .current_action
        .clone()
        .map(|action| format::shorten(&action, 64))
        .unwrap_or_else(|| entry.state.last_outcome.clone().unwrap_or_default());
    let queued = entry.queued;

    div()
        .id(SharedString::from(format!("inbox-working-{session_id}")))
        .w_full()
        .px(px(10.))
        .h(px(48.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(5.))
        .cursor_pointer()
        .hover(|style| style.bg(Theme::SURFACE))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.open_session(session_id.clone(), cx);
        }))
        .child(crate::kit::dot(tone, 6.))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .text_size(Type::BODY)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(Theme::TEXT_DIM)
                        .truncate()
                        .child(title),
                )
                .child(
                    div()
                        .text_size(Type::LABEL)
                        .text_color(Theme::TEXT_FAINT)
                        .truncate()
                        .child(if detail.is_empty() {
                            if project.is_empty() {
                                format::shorten(&entry.session.directory, 50)
                            } else {
                                project
                            }
                        } else if project.is_empty() {
                            detail
                        } else {
                            format!("{project} · {detail}")
                        }),
                ),
        )
        .when(queued > 0, |element| {
            element.child(badge(
                format!("{queued}"),
                Theme::TEXT_FAINT,
                Theme::SURFACE_3,
            ))
        })
        .child(
            div()
                .text_size(px(10.))
                .font_family(FONT_MONO)
                .text_color(Theme::TEXT_GHOST)
                .child(age),
        )
        .into_any_element()
}

// --------------------------------------------------------------- sessions

pub fn sessions_stage(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    let sessions = root.filtered_sessions();
    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(Theme::BG)
        .child(
            div()
                .px(px(28.))
                .pt(px(24.))
                .pb(px(16.))
                .flex()
                .items_end()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(micro("SESSIONS", Theme::TEXT_FAINT))
                        .child(
                            div()
                                .font_family(FONT_DISPLAY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(26.))
                                .child("Every turn, preserved"),
                        )
                        .child(
                            div()
                                .text_size(Type::BODY_SM)
                                .text_color(Theme::TEXT_FAINT)
                                .child("Select a session to inspect its ledger. Nothing is archived silently."),
                        ),
                )
                .child(
                    Button::new("sessions-new-2", "New session")
                        .icon("plus")
                        .variant(ButtonVariant::Primary)
                        .on_click(cx.listener(|this, _, _, cx| this.open_new_session_dialog(cx))),
                ),
        )
        .child(div().h(px(1.)).bg(Theme::BORDER_SOFT))
        .child(
            div()
                .flex_1()
                .min_h(px(0.))
                .id("inbox-vscroll-2").overflow_y_scroll()
                .when(sessions.is_empty(), |element| {
                    element.child(
                        div()
                            .h(px(360.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(empty_state("No sessions", "Create one to start supervising an agent.")),
                    )
                })
                .children(sessions.into_iter().map(|session| {
                    let id = session.id.clone();
                    let attention = root
                        .states
                        .get(&session.id)
                        .map(|state| state.attention.clone())
                        .unwrap_or_default();
                    let tone = match attention.as_str() {
                        "needs_you" => Theme::WARNING,
                        "working" => Theme::ACCENT,
                        "done" => Theme::SUCCESS,
                        _ => Theme::TEXT_GHOST,
                    };
                    let project = root
                        .projects
                        .iter()
                        .find(|project| project.id == session.project_id)
                        .map(|project| project.label().to_string())
                        .unwrap_or_default();
                    let updated = format::age(session.time_updated);
                    let tokens = format::compact(session.tokens.total());
                    let cost = format::money(session.cost);
                    let directory = format::shorten(&session.directory, 58);
                    div()
                        .id(SharedString::from(format!("sessions-row-{id}")))
                        .px(px(28.))
                        .h(px(56.))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .border_b_1()
                        .border_color(Theme::BORDER_FAINT)
                        .cursor_pointer()
                        .hover(|style| style.bg(Theme::SURFACE))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_session(id.clone(), cx);
                        }))
                        .child(crate::kit::dot(tone, 6.))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(Type::BODY_LG)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(Theme::TEXT)
                                        .truncate()
                                        .child(session.label().to_string()),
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
                                .w(px(120.))
                                .text_size(Type::LABEL)
                                .text_color(Theme::TEXT_FAINT)
                                .truncate()
                                .child(project),
                        )
                        .child(
                            div()
                                .w(px(70.))
                                .text_size(px(11.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_FAINT)
                                .text_right()
                                .child(format!("{tokens}t")),
                        )
                        .child(
                            div()
                                .w(px(60.))
                                .text_size(px(11.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_FAINT)
                                .text_right()
                                .child(cost),
                        )
                        .child(
                            div()
                                .w(px(40.))
                                .text_size(px(10.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_GHOST)
                                .text_right()
                                .child(updated),
                        )
                        .child(icon("chevron-right", 13., Theme::TEXT_GHOST))
                })),
        )
        .into_any_element()
}
