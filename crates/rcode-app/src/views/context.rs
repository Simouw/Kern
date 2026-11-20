//! Contextual panel: the list that belongs to the current mode.

use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, IntoElement, MouseButton, SharedString};

use crate::app::{InboxFilter, Root, SettingsSection, View};
use crate::backend::dto::{InboxEntry, Session};
use crate::kit::{badge, icon, micro, Button, IconButton};
use crate::theme::{alpha, Theme, Type, FONT_MONO};
use crate::views::chrome::{empty_state, section_header};
use crate::views::{format, MenuItem};

pub fn panel(root: &mut Root, cx: &mut Context<Root>) -> impl IntoElement {
    div()
        .w(Theme::CONTEXT)
        .flex_none()
        .h_full()
        .flex()
        .flex_col()
        .bg(Theme::SIDE)
        .border_r_1()
        .border_color(Theme::BORDER_SOFT)
        .overflow_hidden()
        .child(match root.view {
            View::Inbox => inbox_panel(root, cx).into_any_element(),
            View::Sessions | View::Session => sessions_panel(root, cx).into_any_element(),
            View::Git => git_panel(root, cx).into_any_element(),
            View::Settings => settings_panel(root, cx).into_any_element(),
            View::Preview => preview_panel(root, cx).into_any_element(),
        })
}

// ------------------------------------------------------------------- inbox

fn inbox_panel(root: &mut Root, cx: &mut Context<Root>) -> impl IntoElement {
    let (needs, working, done) = root.inbox_groups();
    let filter = root.inbox_filter;
    let total = needs.len() + working.len() + done.len();
    let current = root.current.as_ref().map(|session| session.id.clone());
    let mut body = div()
        .flex_1()
        .min_h(gpui::px(0.))
        .id("context-vscroll-1")
        .overflow_y_scroll()
        .pb(gpui::px(8.));

    match filter {
        InboxFilter::Needs => {
            body = body.child(group("NEEDS YOU", &needs, &current, cx));
            if !working.is_empty() {
                body = body.child(group("WORKING", &working, &current, cx));
            }
        }
        InboxFilter::All => {
            body = body
                .child(group("NEEDS YOU", &needs, &current, cx))
                .child(group("WORKING", &working, &current, cx))
                .child(group("DONE", &done, &current, cx));
        }
        InboxFilter::Done => {
            body = body.child(group("DONE", &done, &current, cx));
        }
    }

    div()
        .flex()
        .flex_col()
        .size_full()
        .child(
            div()
                .px(px(12.))
                .pt(px(14.))
                .pb(px(10.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family(crate::theme::FONT_DISPLAY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(18.))
                                .text_color(Theme::TEXT)
                                .child("Inbox"),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_GHOST)
                                .child(format!("{total} SESSIONS")),
                        ),
                )
                .child(
                    div().flex().items_center().gap(px(2.)).children(
                        [InboxFilter::Needs, InboxFilter::All, InboxFilter::Done]
                            .into_iter()
                            .map(|option| {
                                let active = option == filter;
                                div()
                                    .id(SharedString::from(format!(
                                        "inbox-filter-{}",
                                        option.label()
                                    )))
                                    .h(px(24.))
                                    .px(px(8.))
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
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.inbox_filter = option;
                                        cx.notify();
                                    }))
                                    .child(option.label())
                            }),
                    ),
                )
                .child(
                    Button::new("inbox-new", "New session")
                        .icon("plus")
                        .variant(crate::kit::ButtonVariant::Primary)
                        .small()
                        .full_width()
                        .on_click(cx.listener(|this, _, _, cx| this.open_new_session_dialog(cx))),
                ),
        )
        .child(div().h(px(1.)).bg(Theme::BORDER_SOFT))
        .child(body)
}

fn group(
    label: &'static str,
    entries: &[InboxEntry],
    current: &Option<String>,
    cx: &mut Context<Root>,
) -> impl IntoElement {
    let count = entries.len();
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(12.))
                .pt(px(14.))
                .pb(px(6.))
                .flex()
                .items_center()
                .justify_between()
                .child(micro(label, Theme::TEXT_FAINT))
                .child(
                    div()
                        .text_size(px(10.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .child(count.to_string()),
                ),
        )
        .when(count == 0, |element| {
            element.child(
                div()
                    .px(px(12.))
                    .py(px(10.))
                    .text_size(Type::BODY_SM)
                    .text_color(Theme::TEXT_GHOST)
                    .child("Nothing waiting."),
            )
        })
        .children(entries.iter().map(|entry| inbox_row(entry, current, cx)))
}

fn inbox_row(
    entry: &InboxEntry,
    current: &Option<String>,
    cx: &mut Context<Root>,
) -> impl IntoElement {
    let session = entry.session.clone();
    let session_id = session.id.clone();
    let selected = current.as_deref() == Some(session_id.as_str());
    let attention = entry.state.attention.clone();
    let tone = match attention.as_str() {
        "needs_you" => Theme::WARNING,
        "working" => Theme::ACCENT,
        "done" => Theme::SUCCESS,
        _ => Theme::TEXT_FAINT,
    };
    let project = entry
        .project
        .as_ref()
        .map(|project| project.label().to_string())
        .unwrap_or_default();
    let age = format::age(entry.state.updated.max(session.time_updated));
    let queued = entry.queued;
    let pending = entry.pending.clone();
    let meta = if let Some(pending) = pending.as_ref() {
        format!("{} · {project}", format::shorten(&pending.title, 38))
    } else if attention == "working" {
        entry
            .state
            .current_action
            .clone()
            .map(|action| format::shorten(&action, 46))
            .unwrap_or_else(|| format!("Working · {project}"))
    } else {
        format!("{project} · {age}")
    };

    div()
        .id(SharedString::from(format!("inbox-row-{session_id}")))
        .relative()
        .mx(px(6.))
        .px(px(8.))
        .py(px(8.))
        .flex()
        .gap(px(8.))
        .rounded(px(5.))
        .when(selected, |element| element.bg(Theme::SURFACE_2))
        .when(!selected, |element| {
            element.hover(|style| style.bg(alpha(Theme::SURFACE_2, 0.55)))
        })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.open_session(session_id.clone(), cx);
        }))
        .child(div().mt(px(5.)).child(crate::kit::dot(tone, 6.)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(Type::BODY)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if selected {
                                    Theme::TEXT
                                } else {
                                    Theme::TEXT_DIM
                                })
                                .truncate()
                                .child(session.label().to_string()),
                        )
                        .children(queued.gt(&0).then(|| {
                            badge(
                                format!("{queued} QUEUED"),
                                Theme::TEXT_FAINT,
                                Theme::SURFACE_3,
                            )
                        })),
                )
                .child(
                    div()
                        .text_size(Type::LABEL)
                        .text_color(if attention == "needs_you" {
                            Theme::WARNING
                        } else {
                            Theme::TEXT_FAINT
                        })
                        .truncate()
                        .child(meta),
                ),
        )
}

// ---------------------------------------------------------------- sessions

fn sessions_panel(root: &mut Root, cx: &mut Context<Root>) -> impl IntoElement {
    let sessions = root.filtered_sessions();
    let current = root.current.as_ref().map(|session| session.id.clone());
    let project_filter = root.ui.project_filter.clone();
    let projects = root.projects.clone();
    let project_label = project_filter
        .as_ref()
        .map(|id| root.project_name(id))
        .unwrap_or_else(|| "All projects".into());

    div()
        .flex()
        .flex_col()
        .size_full()
        .child(
            div()
                .px(px(12.))
                .pt(px(14.))
                .pb(px(10.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family(crate::theme::FONT_DISPLAY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(18.))
                                .child("Sessions"),
                        )
                        .child(
                            IconButton::new("sessions-new", "plus")
                                .small()
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open_new_session_dialog(cx)),
                                )
                                .tooltip("New session"),
                        ),
                )
                .child(
                    div()
                        .h(px(32.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .rounded(px(6.))
                        .bg(Theme::SURFACE)
                        .border_1()
                        .border_color(Theme::BORDER_SOFT)
                        .child(icon("search", 13., Theme::TEXT_FAINT))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .h_full()
                                .child(root.session_search.clone()),
                        ),
                )
                .child(
                    div()
                        .id("project-filter")
                        .h(px(28.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .rounded(px(4.))
                        .cursor_pointer()
                        .hover(|style| style.bg(Theme::SURFACE_2))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                                let mut items = vec![
                                    MenuItem::new("project:all", "All projects").icon("folder")
                                ];
                                for project in &projects {
                                    items.push(
                                        MenuItem::new(
                                            format!("project:{}", project.id),
                                            project.label().to_string(),
                                        )
                                        .icon("folder")
                                        .detail(project.worktree.clone()),
                                    );
                                }
                                this.open_menu(event.position, items, cx);
                            }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(icon("folder", 12., Theme::TEXT_FAINT))
                                .child(
                                    div()
                                        .text_size(Type::BODY_SM)
                                        .text_color(Theme::TEXT_DIM)
                                        .child(project_label),
                                ),
                        )
                        .child(icon("chevron-down", 12., Theme::TEXT_FAINT)),
                ),
        )
        .child(div().h(px(1.)).bg(Theme::BORDER_SOFT))
        .child(
            div()
                .flex_1()
                .min_h(px(0.))
                .id("context-vscroll-2")
                .overflow_y_scroll()
                .py(px(6.))
                .when(sessions.is_empty(), |element| {
                    element.child(
                        div()
                            .p(px(16.))
                            .text_size(Type::BODY_SM)
                            .text_color(Theme::TEXT_GHOST)
                            .child("No sessions in this project."),
                    )
                })
                .children(
                    sessions
                        .into_iter()
                        .map(|session| session_row(root, session, current.clone(), cx)),
                ),
        )
        .child(div().h(px(1.)).bg(Theme::BORDER_SOFT))
        .child(
            div()
                .p(px(10.))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(10.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .child(format!("{} TOTAL", root.sessions.len())),
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .child(if cfg!(target_os = "macos") {
                            "⌘K COMMANDS"
                        } else {
                            "CTRL K COMMANDS"
                        }),
                ),
        )
}

fn session_row(
    root: &mut Root,
    session: Session,
    current: Option<String>,
    cx: &mut Context<Root>,
) -> impl IntoElement {
    let selected = current.as_deref() == Some(session.id.as_str());
    let session_id = session.id.clone();
    let state = root.states.get(&session.id).cloned();
    let attention = state
        .as_ref()
        .map(|state| state.attention.clone())
        .unwrap_or_default();
    let tone = match attention.as_str() {
        "needs_you" => Theme::WARNING,
        "working" => Theme::ACCENT,
        "done" => Theme::SUCCESS,
        _ => Theme::TEXT_GHOST,
    };
    let age = format::age(session.time_updated);
    let directory = session.directory.clone();
    let project = root
        .projects
        .iter()
        .find(|project| project.id == session.project_id)
        .map(|project| project.label().to_string());

    div()
        .id(SharedString::from(format!("session-row-{session_id}")))
        .mx(px(6.))
        .px(px(8.))
        .py(px(7.))
        .flex()
        .gap(px(8.))
        .rounded(px(5.))
        .when(selected, |element| element.bg(Theme::SURFACE_2))
        .when(!selected, |element| {
            element.hover(|style| style.bg(alpha(Theme::SURFACE_2, 0.5)))
        })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _event, _, cx| {
            this.open_session(session_id.clone(), cx);
        }))
        .child(div().mt(px(5.)).child(crate::kit::dot(tone, 5.)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(Type::BODY)
                                .text_color(if selected {
                                    Theme::TEXT
                                } else {
                                    Theme::TEXT_DIM
                                })
                                .truncate()
                                .child(session.label().to_string()),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_GHOST)
                                .flex_none()
                                .child(age),
                        ),
                )
                .child(
                    div()
                        .text_size(Type::LABEL)
                        .text_color(Theme::TEXT_FAINT)
                        .truncate()
                        .child(match (project, session.agent.clone()) {
                            (Some(project), Some(agent)) => format!("{project} · {agent}"),
                            (Some(project), None) => project,
                            (None, Some(agent)) => agent,
                            (None, None) => format::shorten(&directory, 34),
                        }),
                ),
        )
}

// ------------------------------------------------------------------- git

fn git_panel(root: &mut Root, cx: &mut Context<Root>) -> impl IntoElement {
    let status = root.git.status.clone();
    let files = status
        .as_ref()
        .map(|status| status.files.clone())
        .unwrap_or_default();
    let selected = root.git.selected.clone();
    let path = root.git.path.clone();
    let projects = root.projects.clone();
    let repo_label = status
        .as_ref()
        .and_then(|status| status.root.clone())
        .map(|root| format::basename(&root).to_string())
        .unwrap_or_else(|| {
            if path.is_empty() {
                "No repository".into()
            } else {
                format::basename(&path).to_string()
            }
        });
    let branch = status
        .as_ref()
        .and_then(|status| status.branch.clone())
        .unwrap_or_else(|| "—".into());

    let staged: Vec<_> = files.iter().filter(|file| file.staged).cloned().collect();
    let unstaged: Vec<_> = files.iter().filter(|file| !file.staged).cloned().collect();
    let is_repo = status
        .as_ref()
        .map(|status| status.is_repo)
        .unwrap_or(false);

    div()
        .flex()
        .flex_col()
        .size_full()
        .child(
            div()
                .px(px(12.))
                .pt(px(14.))
                .pb(px(10.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family(crate::theme::FONT_DISPLAY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(18.))
                                .child("Git"),
                        )
                        .child(
                            IconButton::new("git-refresh", "refresh")
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| this.load_git(cx)))
                                .tooltip("Refresh"),
                        ),
                )
                .child(
                    div()
                        .id("git-repo")
                        .h(px(30.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .rounded(px(4.))
                        .cursor_pointer()
                        .hover(|style| style.bg(Theme::SURFACE_2))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                                let mut items = Vec::new();
                                for project in &projects {
                                    items.push(
                                        MenuItem::new(
                                            format!("directory:{}", project.worktree),
                                            project.label().to_string(),
                                        )
                                        .icon("folder")
                                        .detail(project.worktree.clone()),
                                    );
                                }
                                if items.is_empty() {
                                    items.push(
                                        MenuItem::new("noop", "No projects yet").disabled(true),
                                    );
                                }
                                this.open_menu(event.position, items, cx);
                            }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .min_w(px(0.))
                                .child(icon("folder", 12., Theme::TEXT_FAINT))
                                .child(
                                    div()
                                        .text_size(Type::BODY_SM)
                                        .text_color(Theme::TEXT_DIM)
                                        .truncate()
                                        .child(repo_label),
                                ),
                        )
                        .child(icon("chevron-down", 12., Theme::TEXT_FAINT)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(icon("branch", 12., Theme::TEXT_FAINT))
                        .child(
                            div()
                                .text_size(Type::BODY_SM)
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_DIM)
                                .child(branch),
                        )
                        .when_some(
                            status.as_ref().filter(|status| status.ahead > 0),
                            |element, status| {
                                element.child(badge(
                                    format!("↑{}", status.ahead),
                                    Theme::SUCCESS,
                                    alpha(Theme::SUCCESS, 0.1),
                                ))
                            },
                        )
                        .when_some(
                            status.as_ref().filter(|status| status.behind > 0),
                            |element, status| {
                                element.child(badge(
                                    format!("↓{}", status.behind),
                                    Theme::WARNING,
                                    alpha(Theme::WARNING, 0.1),
                                ))
                            },
                        ),
                ),
        )
        .child(div().h(px(1.)).bg(Theme::BORDER_SOFT))
        .child(
            div()
                .flex_1()
                .min_h(px(0.))
                .id("context-vscroll-3")
                .overflow_y_scroll()
                .when(!is_repo, |element| {
                    element.child(
                        div()
                            .p(px(16.))
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(Type::BODY_SM)
                                    .text_color(Theme::TEXT_DIM)
                                    .child("Not a git repository."),
                            )
                            .child(
                                div()
                                    .text_size(Type::LABEL)
                                    .text_color(Theme::TEXT_GHOST)
                                    .child(format::shorten(&path, 48)),
                            ),
                    )
                })
                .when(is_repo, |element| {
                    element
                        .child(file_group("STAGED", &staged, &selected, true, cx))
                        .child(file_group("CHANGES", &unstaged, &selected, false, cx))
                })
                .when(is_repo && files.is_empty(), |element| {
                    element.child(
                        div()
                            .p(px(16.))
                            .text_size(Type::BODY_SM)
                            .text_color(Theme::TEXT_FAINT)
                            .child("Working tree clean."),
                    )
                }),
        )
}

fn file_group(
    label: &'static str,
    files: &[crate::backend::dto::GitFile],
    selected: &Option<String>,
    staged: bool,
    cx: &mut Context<Root>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .child(section_header(
            label,
            Some(SharedString::from(if files.is_empty() {
                "—".to_string()
            } else {
                files.len().to_string()
            })),
        ))
        .children(files.iter().map(|file| {
            let path = file.path.clone();
            let path_for_click = path.clone();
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
                "R" => Theme::INFO,
                _ => Theme::WARNING,
            };
            div()
                .id(SharedString::from(format!("git-file-{staged}-{path}")))
                .mx(px(6.))
                .px(px(8.))
                .h(px(28.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(4.))
                .when(active, |element| element.bg(Theme::SURFACE_2))
                .when(!active, |element| {
                    element.hover(|style| style.bg(alpha(Theme::SURFACE_2, 0.5)))
                })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.git.selected = Some(path_for_click.clone());
                    this.load_git_diff(cx);
                    cx.notify();
                }))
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
                        .text_color(if active { Theme::TEXT } else { Theme::TEXT_DIM })
                        .truncate()
                        .child(path.clone()),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("git-stage-{staged}-{path}")))
                        .px(px(5.))
                        .h(px(18.))
                        .flex()
                        .items_center()
                        .rounded(px(3.))
                        .text_size(px(9.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .cursor_pointer()
                        .hover(|style| style.bg(Theme::SURFACE_3).text_color(Theme::TEXT_DIM))
                        .on_click({
                            let path = path.clone();
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.git_stage(path.clone(), staged, cx);
                            })
                        })
                        .child(if staged { "UNSTAGE" } else { "STAGE" }),
                )
        }))
}

// -------------------------------------------------------------- settings

fn settings_panel(root: &mut Root, cx: &mut Context<Root>) -> impl IntoElement {
    let active = root.settings_section;
    div()
        .flex()
        .flex_col()
        .size_full()
        .child(
            div().px(px(12.)).pt(px(14.)).pb(px(10.)).child(
                div()
                    .font_family(crate::theme::FONT_DISPLAY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(18.))
                    .child("Settings"),
            ),
        )
        .child(div().h(px(1.)).bg(Theme::BORDER_SOFT))
        .child(
            div()
                .flex_1()
                .min_h(px(0.))
                .id("context-vscroll-4")
                .overflow_y_scroll()
                .py(px(8.))
                .children(SettingsSection::ALL.into_iter().map(|section| {
                    let selected = section == active;
                    div()
                        .id(SharedString::from(format!("settings-{}", section.label())))
                        .mx(px(6.))
                        .px(px(8.))
                        .h(px(32.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .rounded(px(5.))
                        .when(selected, |element| element.bg(Theme::SURFACE_2))
                        .when(!selected, |element| {
                            element.hover(|style| style.bg(alpha(Theme::SURFACE_2, 0.5)))
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.settings_section = section;
                            cx.notify();
                        }))
                        .child(icon(
                            section.icon(),
                            14.,
                            if selected {
                                Theme::TEXT
                            } else {
                                Theme::TEXT_FAINT
                            },
                        ))
                        .child(
                            div()
                                .text_size(Type::BODY)
                                .text_color(if selected {
                                    Theme::TEXT
                                } else {
                                    Theme::TEXT_DIM
                                })
                                .child(section.label()),
                        )
                })),
        )
}

// --------------------------------------------------------------- preview

fn preview_panel(root: &mut Root, cx: &mut Context<Root>) -> impl IntoElement {
    let Some(session) = root.current.clone() else {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(empty_state(
                "No session",
                "Open a session to preview its workspace.",
            ));
    };
    let studio = root.studio.clone();
    let url = root.preview_url.clone();
    div()
        .flex()
        .flex_col()
        .size_full()
        .child(
            div()
                .px(px(12.))
                .pt(px(14.))
                .pb(px(10.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .font_family(crate::theme::FONT_DISPLAY)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(18.))
                        .child("Preview"),
                )
                .child(
                    div()
                        .text_size(Type::LABEL)
                        .text_color(Theme::TEXT_FAINT)
                        .truncate()
                        .child(format::shorten(&session.directory, 42)),
                ),
        )
        .child(div().h(px(1.)).bg(Theme::BORDER_SOFT))
        .child(
            div()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    Button::new("preview-start", if studio.as_ref().map(|s| s.running).unwrap_or(false) {
                        "Restart preview"
                    } else {
                        "Start preview"
                    })
                    .icon("play")
                    .variant(crate::kit::ButtonVariant::Secondary)
                    .small()
                    .full_width()
                    .on_click(cx.listener(|this, _, _, cx| this.studio_start(cx))),
                )
                .child(
                    Button::new("preview-browser", "Open in browser")
                        .icon("external")
                        .variant(crate::kit::ButtonVariant::Ghost)
                        .small()
                        .full_width()
                        .on_click(cx.listener(|this, _, _, cx| this.open_preview_external(cx))),
                )
                .child(
                    div()
                        .text_size(Type::LABEL)
                        .text_color(Theme::TEXT_GHOST)
                        .child(url.unwrap_or_else(|| "No preview URL yet.".into())),
                )
                .child(
                    div()
                        .mt(px(4.))
                        .p(px(10.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(Theme::BORDER_SOFT)
                        .bg(Theme::SURFACE)
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .child(micro("NATIVE PREVIEW", Theme::TEXT_FAINT))
                        .child(
                            div()
                                .text_size(Type::LABEL)
                                .text_color(Theme::TEXT_FAINT)
                                .child("GPUI has no embedded browser. The preview server is started and opened in your browser; annotations stay in the transcript."),
                        ),
                ),
        )
}
