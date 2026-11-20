//! Composer: prompt input, model/agent controls, queue and run controls.

use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, IntoElement, SharedString};

use crate::app::Root;
use crate::kit::{badge, icon, Button, ButtonVariant, IconButton};
use crate::theme::{alpha, Theme, Type, FONT_MONO};
use crate::views::format;

pub fn composer(root: &mut Root, cx: &mut Context<Root>) -> impl IntoElement {
    let has_text = !root.composer.read(cx).is_empty();
    let busy = root.busy;
    let model = root.model_label();
    let provider = root.model_provider();
    let agent = root.agent_label();
    let supervised = !root.never_ask();
    let queue = root.queue.clone();
    let queued_count = queue.len();

    div()
        .w_full()
        .flex_none()
        .border_t_1()
        .border_color(Theme::BORDER_SOFT)
        .bg(Theme::BG)
        .px(px(22.))
        .pt(px(10.))
        .pb(px(14.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .w_full()
                .max_w(px(760.))
                .mx_auto()
                .flex()
                .flex_col()
                .gap(px(6.))
                .when(queued_count > 0, |element| {
                    element.child(queue_strip(root, queue, cx))
                })
                .child(
                    div()
                        .w_full()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Theme::BORDER)
                        .bg(Theme::SURFACE)
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .child(
                            div()
                                .px(px(4.))
                                .pt(px(2.))
                                .child(root.composer.clone()),
                        )
                        .child(
                            div()
                                .px(px(10.))
                                .pb(px(9.))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.))
                                        .child(
                                            div()
                                                .id("composer-model")
                                                .h(px(26.))
                                                .px(px(7.))
                                                .flex()
                                                .items_center()
                                                .gap(px(6.))
                                                .rounded(px(4.))
                                                .cursor_pointer()
                                                .hover(|style| style.bg(Theme::SURFACE_2))
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                                                        let models = this.models.clone();
                                                        let mut items = Vec::new();
                                                        for model in &models {
                                                            items.push(
                                                                crate::views::MenuItem::new(
                                                                    format!("model:{}/{}", model.provider_id, model.model_id),
                                                                    model.label().to_string(),
                                                                )
                                                                .icon("sparkle")
                                                                .detail(format!(
                                                                    "{} · {}",
                                                                    format::provider_label(&model.provider_id),
                                                                    model.model_id
                                                                ))
                                                                .checked(
                                                                    this.model.as_deref()
                                                                        == Some(format!("{}/{}", model.provider_id, model.model_id).as_str()),
                                                                ),
                                                            );
                                                        }
                                                        if items.is_empty() {
                                                            items.push(
                                                                crate::views::MenuItem::new("noop", "No models available")
                                                                    .disabled(true),
                                                            );
                                                        }
                                                        this.open_menu(event.position, items, cx);
                                                    }),
                                                )
                                                .child(crate::kit::dot(Theme::ACCENT, 5.))
                                                .child(
                                                    div()
                                                        .text_size(Type::BODY_SM)
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(Theme::TEXT_DIM)
                                                        .child(model),
                                                )
                                                .child(icon("chevron-down", 10., Theme::TEXT_GHOST)),
                                        )
                                        .child(
                                            div()
                                                .id("composer-agent")
                                                .h(px(26.))
                                                .px(px(7.))
                                                .flex()
                                                .items_center()
                                                .gap(px(6.))
                                                .rounded(px(4.))
                                                .cursor_pointer()
                                                .hover(|style| style.bg(Theme::SURFACE_2))
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                                                        let agents = this.agents.clone();
                                                        let mut items = Vec::new();
                                                        for agent in agents.iter().filter(|agent| agent.mode == "primary") {
                                                            items.push(
                                                                crate::views::MenuItem::new(
                                                                    format!("agent:{}", agent.name),
                                                                    agent.name.clone(),
                                                                )
                                                                .icon("zap")
                                                                .detail(format::shorten(&agent.description, 52))
                                                                .checked(this.agent.as_deref() == Some(agent.name.as_str())),
                                                            );
                                                        }
                                                        if items.is_empty() {
                                                            items.push(
                                                                crate::views::MenuItem::new("noop", "No agents available")
                                                                    .disabled(true),
                                                            );
                                                        }
                                                        this.open_menu(event.position, items, cx);
                                                    }),
                                                )
                                                .child(icon("zap", 11., Theme::TEXT_FAINT))
                                                .child(
                                                    div()
                                                        .text_size(Type::BODY_SM)
                                                        .text_color(Theme::TEXT_DIM)
                                                        .child(agent),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("composer-mode")
                                                .h(px(26.))
                                                .px(px(7.))
                                                .flex()
                                                .items_center()
                                                .gap(px(5.))
                                                .rounded(px(4.))
                                                .cursor_pointer()
                                                .hover(|style| style.bg(Theme::SURFACE_2))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.navigate(crate::app::View::Settings, cx);
                                                    this.settings_section = crate::app::SettingsSection::Permissions;
                                                    cx.notify();
                                                }))
                                                .child(icon(
                                                    if supervised { "shield" } else { "zap" },
                                                    11.,
                                                    if supervised { Theme::TEXT_FAINT } else { Theme::WARNING },
                                                ))
                                                .child(
                                                    div()
                                                        .text_size(Type::BODY_SM)
                                                        .text_color(if supervised { Theme::TEXT_FAINT } else { Theme::WARNING })
                                                        .child(if supervised { "Supervised" } else { "Auto-approve" }),
                                                ),
                                        )
                                        .child(
                                            IconButton::new("composer-add", "plus")
                                                .small()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.open_palette(cx);
                                                }))
                                                .tooltip("Commands"),
                                        ),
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
                                                .text_color(Theme::TEXT_GHOST)
                                                .child(if busy {
                                                    "ENTER · queue for the next safe boundary"
                                                } else {
                                                    "ENTER · send   ⇧ENTER · line"
                                                }),
                                        )
                                        .when(queued_count > 0, |element| {
                                            element.child(badge(
                                                format!("{queued_count} QUEUED"),
                                                Theme::TEXT_FAINT,
                                                Theme::SURFACE_2,
                                            ))
                                        })
                                        .when(busy, |element| {
                                            element.child(
                                                Button::new("stop-run", "Stop")
                                                    .icon("stop")
                                                    .variant(ButtonVariant::Danger)
                                                    .small()
                                                    .on_click(cx.listener(|this, _, _, cx| this.stop_run(cx))),
                                            )
                                        })
                                        .child(
                                            Button::new(
                                                "send",
                                                if busy { "Queue" } else { "Send" },
                                            )
                                            .icon("arrow-up")
                                            .variant(if has_text { ButtonVariant::Primary } else { ButtonVariant::Secondary })
                                            .disabled(!has_text)
                                            .small()
                                            .on_click(cx.listener(|this, _, _, cx| this.send_message(cx))),
                                        ),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(2.))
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
                                        .child(provider.to_uppercase()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .font_family(FONT_MONO)
                                        .text_color(Theme::TEXT_GHOST)
                                        .child(format::shorten(
                                            root.current
                                                .as_ref()
                                                .map(|session| session.directory.as_str())
                                                .unwrap_or_default(),
                                            52,
                                        )),
                                ),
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
                                        .text_color(Theme::TEXT_GHOST)
                                        .child(if cfg!(target_os = "macos") { "⌘K COMMANDS" } else { "CTRL K COMMANDS" }),
                                ),
                        ),
                ),
        )
}

fn queue_strip(
    root: &mut Root,
    queue: Vec<crate::backend::dto::QueueEntry>,
    cx: &mut Context<Root>,
) -> impl IntoElement {
    let _ = root;
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .px(px(2.))
                .text_size(px(9.))
                .font_family(FONT_MONO)
                .text_color(Theme::TEXT_GHOST)
                .child(format!("QUEUE · {}", queue.len())),
        )
        .children(queue.into_iter().map(|entry| {
            let id = entry.id.clone();
            let id_resume = entry.id.clone();
            let text = entry.texts.first().cloned().unwrap_or_default();
            div()
                .w_full()
                .h(px(28.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(4.))
                .bg(Theme::SURFACE)
                .border_1()
                .border_color(Theme::BORDER_SOFT)
                .child(icon("clock", 11., Theme::TEXT_GHOST))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(Type::BODY_SM)
                        .text_color(Theme::TEXT_DIM)
                        .truncate()
                        .child(format::shorten(&text, 110)),
                )
                .when(entry.steer, |element| {
                    element.child(badge("STEER", Theme::ACCENT, alpha(Theme::ACCENT, 0.12)))
                })
                .child(
                    div()
                        .id(SharedString::from(format!("queue-send-{id_resume}")))
                        .px(px(5.))
                        .text_size(px(9.))
                        .font_family(FONT_MONO)
                        .text_color(Theme::TEXT_FAINT)
                        .cursor_pointer()
                        .hover(|style| style.text_color(Theme::TEXT))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.resume_queue(id_resume.clone(), cx);
                        }))
                        .child("SEND NOW"),
                )
                .child(
                    IconButton::new(format!("queue-delete-{id}"), "close")
                        .size(px(20.), 10.)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.delete_queue(id.clone(), cx);
                        }))
                        .tooltip("Remove"),
                )
        }))
}

/// Inline prompt suggestion, used by the empty transcript.
pub fn suggestion(
    text: &'static str,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("suggestion-{text}")))
        .h(px(30.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(5.))
        .border_1()
        .border_color(Theme::BORDER_SOFT)
        .bg(Theme::SURFACE)
        .cursor_pointer()
        .hover(|style| style.bg(Theme::SURFACE_2))
        .on_click(on_click)
        .child(
            div()
                .text_size(Type::BODY_SM)
                .text_color(Theme::TEXT_DIM)
                .child(text),
        )
        .child(icon("arrow-right", 12., Theme::TEXT_GHOST))
}
