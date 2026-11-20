//! The turn ledger: prose, grouped tool activity, approvals and turn footers.
//!
//! Interaction mechanics follow the reference research in
//! `docs/GPUI_MIGRATION.md`: activity is grouped and summarised (Cline tool
//! groups), approval decisions are lifted out of transcript order (Onlook),
//! rows keep a single line until expanded (GitButler density), and the turn
//! footer is the review boundary.

use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, FontWeight, IntoElement, SharedString};

use crate::app::{Detail, Root, Surface};
use crate::backend::dto::{Part, TimelineItem};
use crate::kit::{badge, icon, micro, Button, ButtonVariant};
use crate::theme::{alpha, Theme, Type, FONT_DISPLAY, FONT_MONO};
use crate::views::format;
use crate::views::session::diff_stats;

#[derive(Clone)]
struct Turn {
    id: String,
    user: Option<TimelineItem>,
    assistants: Vec<TimelineItem>,
}

#[derive(Clone)]
enum GroupItem {
    File {
        path: String,
        add: u32,
        del: u32,
    },
    Command {
        command: String,
        output: Option<String>,
        exit: Option<i32>,
    },
    Tool {
        name: String,
        title: String,
    },
}

#[derive(Clone)]
struct ToolGroup {
    key: String,
    mode: &'static str,
    label: String,
    items: Vec<GroupItem>,
    duration_ms: i64,
}

#[derive(Clone)]
enum Row {
    Prose {
        text: String,
    },
    Thought {
        key: String,
        text: String,
        ms: Option<i64>,
    },
    Group(ToolGroup),
    Error {
        text: String,
    },
}

pub fn timeline(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    let items = root.timeline.clone();
    let detail = root.detail;
    let permission = root.permission.clone();
    let busy = root.busy;
    let open_groups = root.groups_open.clone();
    let session_id = root.current.as_ref().map(|session| session.id.clone());
    let turns = build_turns(&items);
    let turn_count = turns.len();

    let mut container = div()
        .flex_1()
        .min_h(px(0.))
        .id("timeline-vscroll-1")
        .overflow_y_scroll()
        .track_scroll(&root.timeline_scroll)
        .px(px(22.))
        .pt(px(18.))
        .pb(px(24.));

    if turns.is_empty() {
        container = container.child(
            div()
                .max_w(px(680.))
                .mx_auto()
                .py(px(80.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(14.))
                .child(
                    div()
                        .font_family(FONT_DISPLAY)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(22.))
                        .text_color(Theme::TEXT_DIM)
                        .child("A clean page"),
                )
                .child(
                    div()
                        .text_size(Type::BODY_SM)
                        .text_color(Theme::TEXT_FAINT)
                        .text_center()
                        .max_w(px(420.))
                        .child("The agent has not run yet. Describe a change, a test to fix, or ask for a review."),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(super::composer::suggestion(
                            "Explain the auth flow",
                            cx.listener(|this, _, _, cx| this.insert_prompt("Explain the auth flow end to end.", cx)),
                        ))
                        .child(super::composer::suggestion(
                            "Find the flaky test",
                            cx.listener(|this, _, _, cx| this.insert_prompt("Find the flaky test and fix the root cause.", cx)),
                        )),
                ),
        );
    }

    for (index, turn) in turns.iter().enumerate() {
        let rows = build_rows(turn);
        let stats = turn_stats(turn);
        let last = index + 1 == turn_count;
        container = container.child(turn_view(
            root,
            cx,
            turn,
            index,
            rows,
            stats,
            last,
            detail,
            busy,
            &open_groups,
            if last { permission.clone() } else { None },
            session_id.clone(),
        ));
    }

    container.into_any_element()
}

fn build_turns(items: &[TimelineItem]) -> Vec<Turn> {
    let mut turns: Vec<Turn> = Vec::new();
    for item in items {
        if item.message.role == "user" {
            turns.push(Turn {
                id: item.message.id.clone(),
                user: Some(item.clone()),
                assistants: Vec::new(),
            });
            continue;
        }
        if item.message.role != "assistant" {
            continue;
        }
        if let Some(last) = turns.last_mut() {
            last.assistants.push(item.clone());
        } else {
            turns.push(Turn {
                id: item.message.id.clone(),
                user: None,
                assistants: vec![item.clone()],
            });
        }
    }
    turns
}

fn classify(tool: &str) -> &'static str {
    match tool {
        "read" | "glob" | "grep" | "list" | "webfetch" | "websearch" | "skill" => "explore",
        "write" | "edit" | "patch" | "apply_patch" | "multiedit" => "edit",
        "shell" | "bash" | "execute" => "run",
        _ => "tool",
    }
}

fn tool_path(part: &Part) -> Option<String> {
    part.input
        .as_ref()
        .and_then(|input| {
            input
                .get("path")
                .or_else(|| input.get("file"))
                .or_else(|| input.get("filename"))
        })
        .and_then(|value| value.as_str())
        .map(str::to_owned)
        .or_else(|| part.title.clone())
}

fn tool_command(part: &Part) -> String {
    part.input
        .as_ref()
        .and_then(|input| input.get("command").or_else(|| input.get("cmd")))
        .and_then(|value| value.as_str())
        .map(str::to_owned)
        .or_else(|| part.title.clone())
        .unwrap_or_default()
}

fn exit_code(output: &str) -> Option<i32> {
    output.lines().rev().find_map(|line| {
        let line = line.trim();
        line.strip_prefix("[exit ")
            .and_then(|rest| rest.trim_end_matches(']').trim().parse::<i32>().ok())
    })
}

fn build_rows(turn: &Turn) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut group: Option<ToolGroup> = None;
    let mut group_index = 0;

    let flush = |group: &mut Option<ToolGroup>, rows: &mut Vec<Row>| {
        if let Some(mut group) = group.take() {
            group.label = group_label(&group);
            rows.push(Row::Group(group));
        }
    };

    for assistant in &turn.assistants {
        for part in &assistant.parts {
            match part.kind.as_str() {
                "text" => {
                    let text = part.text.clone().unwrap_or_default();
                    if text.trim().is_empty() {
                        continue;
                    }
                    flush(&mut group, &mut rows);
                    rows.push(Row::Prose { text });
                }
                "reasoning" => {
                    let text = part.text.clone().unwrap_or_default();
                    if text.trim().is_empty() {
                        continue;
                    }
                    flush(&mut group, &mut rows);
                    let ms = match (part.time_start, part.time_end) {
                        (Some(start), Some(end)) => Some(end - start),
                        _ => None,
                    };
                    rows.push(Row::Thought {
                        key: part
                            .id
                            .clone()
                            .unwrap_or_else(|| format!("{}-thought-{}", turn.id, rows.len())),
                        text,
                        ms,
                    });
                }
                "error" => {
                    flush(&mut group, &mut rows);
                    rows.push(Row::Error {
                        text: part
                            .text
                            .clone()
                            .or_else(|| part.error.clone())
                            .or_else(|| part.reason.clone())
                            .unwrap_or_else(|| "Agent error".into()),
                    });
                }
                "tool" => {
                    let tool = part.tool.clone().unwrap_or_else(|| "tool".into());
                    let mode = classify(&tool);
                    let needs_new = group
                        .as_ref()
                        .map(|group| group.mode != mode)
                        .unwrap_or(true);
                    if needs_new {
                        flush(&mut group, &mut rows);
                        group_index += 1;
                        group = Some(ToolGroup {
                            key: format!("{}-group-{}", turn.id, group_index),
                            mode,
                            label: String::new(),
                            items: Vec::new(),
                            duration_ms: 0,
                        });
                    }
                    if let (Some(start), Some(end)) = (part.time_start, part.time_end) {
                        if let Some(group) = group.as_mut() {
                            group.duration_ms += (end - start).max(0);
                        }
                    }
                    let item = match mode {
                        "edit" => {
                            let (add, del) = diff_stats(part.output.as_deref().unwrap_or_default());
                            GroupItem::File {
                                path: tool_path(part).unwrap_or_else(|| tool.clone()),
                                add,
                                del,
                            }
                        }
                        "run" => {
                            let output = part.output.clone();
                            GroupItem::Command {
                                command: tool_command(part),
                                exit: output.as_deref().and_then(exit_code),
                                output,
                            }
                        }
                        _ => GroupItem::Tool {
                            name: tool.clone(),
                            title: tool_path(part)
                                .or_else(|| {
                                    part.input.as_ref().and_then(|input| {
                                        input
                                            .get("pattern")
                                            .or_else(|| input.get("query"))
                                            .and_then(|value| value.as_str())
                                            .map(str::to_owned)
                                    })
                                })
                                .or_else(|| part.title.clone())
                                .unwrap_or_else(|| tool.clone()),
                        },
                    };
                    if let Some(group) = group.as_mut() {
                        group.items.push(item);
                    }
                }
                _ => {}
            }
        }
    }
    flush(&mut group, &mut rows);
    rows
}

fn group_label(group: &ToolGroup) -> String {
    match group.mode {
        "edit" => {
            let add: u32 = group
                .items
                .iter()
                .map(|item| match item {
                    GroupItem::File { add, .. } => *add,
                    _ => 0,
                })
                .sum();
            let del: u32 = group
                .items
                .iter()
                .map(|item| match item {
                    GroupItem::File { del, .. } => *del,
                    _ => 0,
                })
                .sum();
            format!(
                "Changed {} file{} +{add} −{del}",
                group.items.len(),
                if group.items.len() == 1 { "" } else { "s" }
            )
        }
        "run" => {
            if let Some(GroupItem::Command { command, .. }) = group.items.first() {
                if group.items.len() == 1 {
                    return format!(
                        "Ran {}",
                        format::shorten(command.lines().next().unwrap_or(command), 64)
                    );
                }
            }
            format!("Ran {} commands", group.items.len())
        }
        "explore" => {
            let files = group
                .items
                .iter()
                .filter(|item| matches!(item, GroupItem::Tool { name, .. } if name == "read"))
                .count();
            let searches = group
                .items
                .iter()
                .filter(|item| matches!(item, GroupItem::Tool { name, .. } if name != "read"))
                .count();
            match (files, searches) {
                (0, searches) => format!(
                    "Searched · {searches} quer{}",
                    if searches == 1 { "y" } else { "ies" }
                ),
                (files, 0) => format!("Explored {files} file{}", if files == 1 { "" } else { "s" }),
                (files, searches) => format!(
                    "Explored {files} file{} · {searches} search{}",
                    if files == 1 { "" } else { "s" },
                    if searches == 1 { "" } else { "es" }
                ),
            }
        }
        _ => format!("Used {} tools", group.items.len()),
    }
}

#[derive(Clone, Copy, Default)]
struct TurnStats {
    add: u32,
    del: u32,
    files: u32,
    commands: u32,
    failed: bool,
    test_passed: bool,
    test_failed: bool,
    started: i64,
    ended: i64,
    cost: f64,
    tokens: u64,
}

fn turn_stats(turn: &Turn) -> TurnStats {
    let mut stats = TurnStats::default();
    if let Some(user) = turn.user.as_ref() {
        stats.started = user.message.time_created;
        stats.ended = user.message.time_created;
    }
    for assistant in &turn.assistants {
        stats.started = if stats.started == 0 {
            assistant.message.time_created
        } else {
            stats.started.min(assistant.message.time_created)
        };
        stats.ended = stats.ended.max(
            assistant
                .message
                .time_updated
                .unwrap_or(assistant.message.time_created),
        );
        for part in &assistant.parts {
            stats.ended = stats
                .ended
                .max(part.time_updated.or(part.time_end).unwrap_or(0));
            match part.kind.as_str() {
                "step-finish" => {
                    stats.cost += part.cost.unwrap_or(0.);
                    stats.tokens += part
                        .tokens
                        .as_ref()
                        .map(|tokens| tokens.input + tokens.output)
                        .unwrap_or(0);
                }
                "tool" => {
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
                        let command = tool_command(part);
                        if let Some(code) = part.output.as_deref().and_then(exit_code) {
                            if code != 0 {
                                stats.failed = true;
                                if command.contains("test") || command.contains("spec") {
                                    stats.test_failed = true;
                                }
                            } else if command.contains("test") || command.contains("spec") {
                                stats.test_passed = true;
                            }
                        }
                    }
                    if part.status.as_deref() == Some("error") {
                        stats.failed = true;
                    }
                }
                _ => {}
            }
        }
    }
    stats
}

#[allow(clippy::too_many_arguments)]
fn turn_view(
    root: &mut Root,
    cx: &mut Context<Root>,
    turn: &Turn,
    index: usize,
    rows: Vec<Row>,
    stats: TurnStats,
    last: bool,
    detail: Detail,
    busy: bool,
    open_groups: &std::collections::HashSet<String>,
    permission: Option<crate::backend::dto::PendingApproval>,
    session_id: Option<String>,
) -> AnyElement {
    let _ = root;
    let user_text = turn
        .user
        .as_ref()
        .map(|user| {
            user.parts
                .iter()
                .filter(|part| part.kind == "text")
                .filter_map(|part| part.text.clone())
                .collect::<Vec<_>>()
                .join("\n\n")
        })
        .unwrap_or_default();
    let user_time = turn
        .user
        .as_ref()
        .map(|user| format::clock(user.message.time_created))
        .unwrap_or_default();
    let turn_number = index + 1;

    let mut element = div()
        .w_full()
        .max_w(px(760.))
        .mx_auto()
        .pb(px(30.))
        .flex()
        .flex_col()
        .gap(px(12.));

    element = element.child(
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(10.))
                    .font_family(FONT_MONO)
                    .text_color(Theme::TEXT_GHOST)
                    .child(format!("TURN {turn_number}")),
            )
            .child(div().w(px(1.)).h(px(10.)).bg(Theme::BORDER_SOFT))
            .child(
                div()
                    .text_size(px(10.))
                    .font_family(FONT_MONO)
                    .text_color(Theme::TEXT_GHOST)
                    .child(if turn.user.is_some() {
                        format!("YOU · {user_time}")
                    } else {
                        "AGENT".into()
                    }),
            ),
    );

    if !user_text.trim().is_empty() {
        element = element.child(
            div()
                .w_full()
                .text_size(Type::BODY_LG)
                .line_height(px(22.))
                .text_color(Theme::TEXT)
                .whitespace_normal()
                .child(user_text.trim().to_string()),
        );
    }

    for row in rows {
        element = element.child(match row {
            Row::Prose { text, .. } => prose(&text, cx),
            Row::Thought { key, text, ms } => thought_row(key, text, ms, detail, open_groups, cx),
            Row::Group(group) => group_row(group, detail, open_groups, cx),
            Row::Error { text } => error_row(text),
        });
    }

    if let Some(permission) = permission {
        element = element.child(approval_card(permission, cx));
    }

    if busy && last && last_tool_running(turn) {
        element = element.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(super::session::small_meta("WORKING")),
        );
    }

    element = element.child(turn_footer(stats, turn_number, session_id, detail, cx));
    element.into_any_element()
}

fn last_tool_running(turn: &Turn) -> bool {
    for assistant in turn.assistants.iter().rev() {
        for part in assistant.parts.iter().rev() {
            if part.kind == "tool" {
                return part.status.as_deref() == Some("running");
            }
            if part.kind == "text"
                && part
                    .text
                    .as_deref()
                    .map(str::trim)
                    .map(|t| !t.is_empty())
                    .unwrap_or(false)
            {
                continue;
            }
        }
    }
    false
}

fn prose(text: &str, cx: &mut Context<Root>) -> AnyElement {
    let mut blocks: Vec<AnyElement> = Vec::new();
    let mut paragraph: Vec<&str> = Vec::new();
    let mut in_code = false;
    let mut code_language = String::new();
    let mut code: Vec<&str> = Vec::new();

    let flush_paragraph = |paragraph: &mut Vec<&str>, blocks: &mut Vec<AnyElement>| {
        if paragraph.is_empty() {
            return;
        }
        let text = paragraph.join("\n");
        paragraph.clear();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        blocks.push(
            div()
                .w_full()
                .text_size(Type::BODY_LG)
                .line_height(px(22.))
                .text_color(Theme::TEXT_DIM)
                .whitespace_normal()
                .child(clean_inline(trimmed))
                .into_any_element(),
        );
    };

    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            if in_code {
                blocks.push(code_block(&code_language, &code.join("\n"), cx));
                code.clear();
                code_language.clear();
                in_code = false;
            } else {
                flush_paragraph(&mut paragraph, &mut blocks);
                in_code = true;
                code_language = line
                    .trim_start()
                    .trim_start_matches("```")
                    .trim()
                    .to_string();
            }
            continue;
        }
        if in_code {
            code.push(line);
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            flush_paragraph(&mut paragraph, &mut blocks);
            continue;
        }
        if let Some(heading) = trimmed.strip_prefix("### ") {
            flush_paragraph(&mut paragraph, &mut blocks);
            blocks.push(
                div()
                    .mt(px(4.))
                    .text_size(Type::BODY_LG)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Theme::TEXT)
                    .child(clean_inline(heading))
                    .into_any_element(),
            );
            continue;
        }
        if let Some(heading) = trimmed
            .strip_prefix("## ")
            .or_else(|| trimmed.strip_prefix("# "))
        {
            flush_paragraph(&mut paragraph, &mut blocks);
            blocks.push(
                div()
                    .mt(px(6.))
                    .font_family(FONT_DISPLAY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(17.))
                    .text_color(Theme::TEXT)
                    .child(clean_inline(heading))
                    .into_any_element(),
            );
            continue;
        }
        if let Some(quote) = trimmed.strip_prefix("> ") {
            flush_paragraph(&mut paragraph, &mut blocks);
            blocks.push(
                div()
                    .pl(px(10.))
                    .border_l_2()
                    .border_color(Theme::BORDER)
                    .text_size(Type::BODY)
                    .text_color(Theme::TEXT_FAINT)
                    .child(clean_inline(quote))
                    .into_any_element(),
            );
            continue;
        }
        if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("+ "))
        {
            flush_paragraph(&mut paragraph, &mut blocks);
            blocks.push(
                div()
                    .flex()
                    .gap(px(8.))
                    .pl(px(2.))
                    .child(
                        div()
                            .mt(px(8.))
                            .size(px(4.))
                            .rounded(px(2.))
                            .bg(Theme::TEXT_GHOST),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(Type::BODY)
                            .line_height(px(21.))
                            .text_color(Theme::TEXT_DIM)
                            .whitespace_normal()
                            .child(clean_inline(item)),
                    )
                    .into_any_element(),
            );
            continue;
        }
        if let Some((number, rest)) = numbered_item(trimmed) {
            flush_paragraph(&mut paragraph, &mut blocks);
            blocks.push(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(16.))
                            .text_size(px(10.))
                            .font_family(FONT_MONO)
                            .text_color(Theme::TEXT_GHOST)
                            .child(format!("{number}.")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(Type::BODY)
                            .line_height(px(21.))
                            .text_color(Theme::TEXT_DIM)
                            .whitespace_normal()
                            .child(clean_inline(rest)),
                    )
                    .into_any_element(),
            );
            continue;
        }
        paragraph.push(line);
    }
    if in_code {
        blocks.push(code_block(&code_language, &code.join("\n"), cx));
    }
    flush_paragraph(&mut paragraph, &mut blocks);
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(blocks)
        .into_any_element()
}

fn numbered_item(line: &str) -> Option<(usize, &str)> {
    let dot = line.find(". ")?;
    let number = &line[..dot];
    if number.len() > 2 || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((number.parse().ok()?, &line[dot + 2..]))
}

/// Strips the lightweight inline markers that GPUI cannot style without a
/// styled-text run, keeping the text readable. Documented deviation.
fn clean_inline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '`' {
            continue;
        }
        if ch == '*' {
            if let Some('*') = chars.peek() {
                chars.next();
            }
            continue;
        }
        out.push(ch);
    }
    out
}

fn code_block(language: &str, code: &str, cx: &mut Context<Root>) -> AnyElement {
    let body = code.trim_end_matches('\n').to_string();
    let copy_body = body.clone();
    div()
        .rounded(px(6.))
        .border_1()
        .border_color(Theme::BORDER_SOFT)
        .bg(Theme::SURFACE_INSET)
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(26.))
                .px(px(10.))
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(Theme::BORDER_SOFT)
                .child(
                    div()
                        .text_size(px(9.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .child(if language.is_empty() {
                            "CODE".into()
                        } else {
                            language.to_uppercase()
                        }),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("copy-{}", body.len())))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .cursor_pointer()
                        .text_size(px(9.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .hover(|style| style.text_color(Theme::TEXT_DIM))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                copy_body.clone(),
                            ));
                            this.notify("Copied", cx);
                        }))
                        .child(icon("copy", 10., Theme::TEXT_GHOST))
                        .child("COPY"),
                ),
        )
        .child(
            div()
                .px(px(10.))
                .py(px(8.))
                .font_family(FONT_MONO)
                .text_size(px(12.))
                .line_height(px(19.))
                .text_color(Theme::TEXT_DIM)
                .child(body),
        )
        .into_any_element()
}

fn thought_row(
    key: String,
    text: String,
    ms: Option<i64>,
    detail: Detail,
    open_groups: &std::collections::HashSet<String>,
    cx: &mut Context<Root>,
) -> AnyElement {
    let open = detail == Detail::Full || open_groups.contains(&key);
    let label = match ms {
        Some(ms) if ms > 0 => format!("Thought for {}", format::duration(0, ms)),
        _ => "Thought".to_string(),
    };
    let toggle_key = key.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .id(SharedString::from(format!("thought-{key}")))
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_group(&toggle_key, cx);
                }))
                .child(icon(
                    if open {
                        "chevron-down"
                    } else {
                        "chevron-right"
                    },
                    11.,
                    Theme::TEXT_GHOST,
                ))
                .child(icon("sparkle", 12., Theme::TEXT_GHOST))
                .child(
                    div()
                        .text_size(Type::LABEL)
                        .text_color(Theme::TEXT_FAINT)
                        .child(label),
                ),
        )
        .when(open, |element| {
            element.child(
                div()
                    .pl(px(24.))
                    .w_full()
                    .text_size(Type::BODY_SM)
                    .line_height(px(19.))
                    .text_color(Theme::TEXT_FAINT)
                    .whitespace_normal()
                    .child(text),
            )
        })
        .into_any_element()
}

fn group_row(
    group: ToolGroup,
    detail: Detail,
    open_groups: &std::collections::HashSet<String>,
    cx: &mut Context<Root>,
) -> AnyElement {
    let open = detail != Detail::Compact
        && (group.items.len() == 1 || open_groups.contains(&group.key))
        || detail == Detail::Full
        || open_groups.contains(&group.key);
    let failed_exit = group.items.iter().find_map(|item| match item {
        GroupItem::Command {
            exit: Some(code), ..
        } if *code != 0 => Some(*code),
        _ => None,
    });
    let icon_name = match group.mode {
        "edit" => "diff",
        "run" => "terminal",
        "explore" => "search",
        _ => "zap",
    };
    let key = group.key.clone();
    let duration = group.duration_ms;
    let items = group.items.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .id(SharedString::from(format!("group-{}", group.key)))
                .flex()
                .items_center()
                .gap(px(7.))
                .h(px(26.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_group(&key, cx);
                }))
                .child(icon(
                    if open {
                        "chevron-down"
                    } else {
                        "chevron-right"
                    },
                    11.,
                    Theme::TEXT_GHOST,
                ))
                .child(icon(icon_name, 13., Theme::TEXT_FAINT))
                .child(
                    div()
                        .text_size(Type::BODY_SM)
                        .text_color(Theme::TEXT_DIM)
                        .child(group.label.clone()),
                )
                .when_some(failed_exit, |element, code| {
                    element.child(badge(
                        format!("exit {code}"),
                        Theme::DANGER,
                        alpha(Theme::DANGER, 0.1),
                    ))
                })
                .when(duration > 0, |element| {
                    element.child(
                        div()
                            .text_size(px(10.))
                            .font_family(FONT_MONO)
                            .text_color(Theme::TEXT_GHOST)
                            .child(format::duration(0, duration)),
                    )
                }),
        )
        .when(open, |element| {
            element.child(div().pl(px(18.)).flex().flex_col().gap(px(3.)).children(
                items.into_iter().enumerate().map(|(_index, item)| {
                    match item {
                        GroupItem::File { path, add, del } => div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .h(px(24.))
                            .child(icon("file", 12., Theme::TEXT_GHOST))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_size(Type::BODY_SM)
                                    .font_family(FONT_MONO)
                                    .text_color(Theme::TEXT_DIM)
                                    .truncate()
                                    .child(path),
                            )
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
                            )
                            .into_any_element(),
                        GroupItem::Command {
                            command,
                            output,
                            exit,
                        } => {
                            let has_output = output
                                .as_ref()
                                .map(|o| !o.trim().is_empty())
                                .unwrap_or(false);
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .py(px(2.))
                                .child(
                                    div()
                                        .flex()
                                        .items_start()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .font_family(FONT_MONO)
                                                .text_color(Theme::ACCENT)
                                                .child("$"),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.))
                                                .text_size(Type::BODY_SM)
                                                .font_family(FONT_MONO)
                                                .text_color(Theme::TEXT_DIM)
                                                .child(format::shorten(
                                                    command.lines().next().unwrap_or_default(),
                                                    120,
                                                )),
                                        )
                                        .when_some(exit, |element, code| {
                                            element.child(badge(
                                                format!("{code}"),
                                                if code == 0 {
                                                    Theme::SUCCESS
                                                } else {
                                                    Theme::DANGER
                                                },
                                                Theme::SURFACE,
                                            ))
                                        }),
                                )
                                .when(has_output && detail != Detail::Compact, |element| {
                                    element.child(
                                        div()
                                            .mt(px(2.))
                                            .ml(px(14.))
                                            .px(px(10.))
                                            .py(px(7.))
                                            .rounded(px(4.))
                                            .bg(Theme::SURFACE_INSET)
                                            .font_family(FONT_MONO)
                                            .text_size(px(11.))
                                            .line_height(px(17.))
                                            .text_color(Theme::TEXT_FAINT)
                                            .child(output_head(
                                                output.as_deref().unwrap_or_default(),
                                                14,
                                            )),
                                    )
                                })
                                .into_any_element()
                        }
                        GroupItem::Tool { name, title } => div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .h(px(24.))
                            .child(icon("search", 11., Theme::TEXT_GHOST))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_size(Type::BODY_SM)
                                    .text_color(Theme::TEXT_FAINT)
                                    .truncate()
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .font_family(FONT_MONO)
                                    .text_color(Theme::TEXT_GHOST)
                                    .child(name.to_uppercase()),
                            )
                            .into_any_element(),
                    }
                }),
            ))
        })
        .into_any_element()
}

fn output_head(output: &str, lines: usize) -> String {
    let collected: Vec<&str> = output.lines().take(lines).collect();
    let mut text = collected.join("\n");
    if output.lines().count() > lines {
        text.push_str("\n…");
    }
    text
}

fn error_row(text: String) -> AnyElement {
    div()
        .rounded(px(6.))
        .border_1()
        .border_color(alpha(Theme::DANGER, 0.35))
        .bg(alpha(Theme::DANGER, 0.06))
        .px(px(12.))
        .py(px(9.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(micro("AGENT ERROR", Theme::DANGER))
        .child(
            div()
                .text_size(Type::BODY_SM)
                .text_color(Theme::TEXT_DIM)
                .child(text),
        )
        .into_any_element()
}

fn approval_card(
    permission: crate::backend::dto::PendingApproval,
    cx: &mut Context<Root>,
) -> AnyElement {
    let permission_id_allow = permission.id.clone();
    let permission_id_deny = permission.id.clone();
    let kind = permission.permission.clone();
    let pattern = permission.pattern.clone();
    let title = permission.title.clone();
    let subject = if pattern.is_empty() {
        title.clone()
    } else {
        pattern.clone()
    };
    div()
        .rounded(px(8.))
        .border_1()
        .border_color(alpha(Theme::WARNING, 0.4))
        .bg(alpha(Theme::WARNING, 0.05))
        .p(px(14.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon("shield", 14., Theme::WARNING))
                .child(micro("APPROVAL NEEDED", Theme::WARNING))
                .child(badge(
                    format!("RISK · {}", kind.to_uppercase()),
                    Theme::WARNING,
                    alpha(Theme::WARNING, 0.12),
                )),
        )
        .child(
            div()
                .rounded(px(5.))
                .bg(Theme::SURFACE_INSET)
                .border_1()
                .border_color(Theme::BORDER_SOFT)
                .px(px(10.))
                .py(px(8.))
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(10.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .child("REQUESTED"),
                )
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(Type::BODY_SM)
                        .text_color(Theme::TEXT)
                        .child(subject),
                ),
        )
        .when(!title.is_empty() && !pattern.is_empty(), |element| {
            element.child(
                div()
                    .text_size(Type::LABEL)
                    .text_color(Theme::TEXT_FAINT)
                    .child(title),
            )
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(Type::LABEL)
                        .text_color(Theme::TEXT_GHOST)
                        .child("The run is paused until you decide."),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            Button::new("approve-once", "Allow once")
                                .icon("check")
                                .variant(ButtonVariant::Primary)
                                .small()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.reply_permission(permission_id_allow.clone(), true, cx);
                                })),
                        )
                        .child(
                            Button::new("approve-deny", "Deny")
                                .variant(ButtonVariant::Ghost)
                                .small()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_deny_dialog(permission_id_deny.clone(), cx);
                                })),
                        ),
                ),
        )
        .into_any_element()
}

fn turn_footer(
    stats: TurnStats,
    turn_number: usize,
    session_id: Option<String>,
    _detail: Detail,
    cx: &mut Context<Root>,
) -> AnyElement {
    let duration = format::duration(stats.started, stats.ended);
    let test_label = if stats.test_failed {
        Some(("tests failed", Theme::DANGER))
    } else if stats.test_passed {
        Some(("tests passed", Theme::SUCCESS))
    } else {
        None
    };
    div()
        .mt(px(2.))
        .pt(px(10.))
        .border_t_1()
        .border_color(Theme::BORDER_FAINT)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(10.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_GHOST)
                        .child(format!("TURN {turn_number} · {duration}")),
                )
                .when(stats.files > 0, |element| {
                    element.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .font_family(FONT_MONO)
                                    .text_color(Theme::TEXT_FAINT)
                                    .child(format!("{}F", stats.files)),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .font_family(FONT_MONO)
                                    .text_color(Theme::SUCCESS)
                                    .child(format!("+{}", stats.add)),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .font_family(FONT_MONO)
                                    .text_color(Theme::DANGER)
                                    .child(format!("−{}", stats.del)),
                            ),
                    )
                })
                .when(stats.commands > 0, |element| {
                    element.child(
                        div()
                            .text_size(px(10.))
                            .font_family(FONT_MONO)
                            .text_color(Theme::TEXT_FAINT)
                            .child(format!("{} CMD", stats.commands)),
                    )
                })
                .when_some(test_label, |element, (label, tone)| {
                    element.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child(icon(
                                if tone == Theme::SUCCESS {
                                    "check-circle"
                                } else {
                                    "x-circle"
                                },
                                11.,
                                tone,
                            ))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .font_family(FONT_MONO)
                                    .text_color(tone)
                                    .child(label),
                            ),
                    )
                })
                .when(stats.cost > 0., |element| {
                    element.child(
                        div()
                            .text_size(px(10.))
                            .font_family(FONT_MONO)
                            .text_color(Theme::TEXT_GHOST)
                            .child(format::money(stats.cost)),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .id(SharedString::from(format!("review-turn-{turn_number}")))
                        .text_size(Type::LABEL)
                        .text_color(Theme::TEXT_FAINT)
                        .cursor_pointer()
                        .hover(|style| style.text_color(Theme::TEXT))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.surface = Surface::Changes;
                            if let Some(session) = this.current.clone() {
                                this.set_git_path(session.directory, cx);
                            }
                            cx.notify();
                        }))
                        .child(if stats.files > 0 {
                            "Review changes"
                        } else {
                            "Inspect turn"
                        }),
                )
                .when(session_id.is_some() && stats.files > 0, |element| {
                    element.child(
                        div()
                            .id(SharedString::from(format!("copy-turn-{turn_number}")))
                            .text_size(Type::LABEL)
                            .text_color(Theme::TEXT_GHOST)
                            .cursor_pointer()
                            .hover(|style| style.text_color(Theme::TEXT_DIM))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let text = this
                                    .timeline
                                    .iter()
                                    .flat_map(|item| item.parts.iter())
                                    .filter(|part| part.kind == "text")
                                    .filter_map(|part| part.text.clone())
                                    .collect::<Vec<_>>()
                                    .join("\n\n");
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                                this.notify("Transcript copied", cx);
                            }))
                            .child("Copy"),
                    )
                }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::dto::{Message, Part};

    fn part(kind: &str, tool: Option<&str>, text: Option<&str>) -> Part {
        Part {
            id: Some(format!("p-{kind}-{tool:?}")),
            kind: kind.into(),
            tool: tool.map(str::to_owned),
            text: text.map(str::to_owned),
            ..Default::default()
        }
    }

    fn item(role: &str, seq: u64, parts: Vec<Part>) -> TimelineItem {
        TimelineItem {
            message: Message {
                id: format!("m-{role}-{seq}"),
                role: role.into(),
                seq,
                session_id: "ses_test".into(),
                ..Default::default()
            },
            parts,
        }
    }

    #[test]
    fn turns_start_at_user_messages_and_group_assistants() {
        let items = vec![
            item("user", 1, vec![part("text", None, Some("fix it"))]),
            item("assistant", 2, vec![part("text", None, Some("working"))]),
            item("assistant", 3, vec![part("text", None, Some("done"))]),
            item("user", 4, vec![part("text", None, Some("again"))]),
            item("assistant", 5, vec![]),
        ];
        let turns = build_turns(&items);
        assert_eq!(turns.len(), 2);
        assert_eq!(turns[0].assistants.len(), 2);
        assert_eq!(turns[1].user.as_ref().unwrap().message.seq, 4);
    }

    #[test]
    fn consecutive_tools_of_the_same_class_collapse() {
        let turn = Turn {
            id: "t".into(),
            user: None,
            assistants: vec![item(
                "assistant",
                1,
                vec![
                    part("tool", Some("read"), None),
                    part("tool", Some("grep"), None),
                    part("tool", Some("shell"), None),
                ],
            )],
        };
        let rows = build_rows(&turn);
        assert_eq!(
            rows.len(),
            2,
            "explore tools collapse, shell starts a new group"
        );
        match &rows[0] {
            Row::Group(group) => {
                assert_eq!(group.mode, "explore");
                assert_eq!(group.items.len(), 2);
            }
            _ => panic!("expected an explore group"),
        }
    }

    #[test]
    fn diff_stats_ignore_file_headers() {
        assert_eq!(diff_stats("+++ b/x\n--- a/x\n+one\n-two\n"), (1, 1));
    }
}
