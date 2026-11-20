//! Preview: Studio lifecycle and the browser boundary.

use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, FontWeight, IntoElement};

use crate::app::Root;
use crate::kit::{badge, icon, micro, Button, ButtonVariant};
use crate::theme::{alpha, Theme, Type, FONT_DISPLAY, FONT_MONO};
use crate::views::chrome::empty_state;
use crate::views::format;

pub fn stage(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    if root.current.is_none() {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(Theme::BG)
            .child(empty_state(
                "Preview needs a session",
                "Open a session, then start its Studio preview to inspect the running app.",
            ))
            .into_any_element();
    }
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
                .items_end()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(micro("PREVIEW", Theme::TEXT_FAINT))
                        .child(
                            div()
                                .font_family(FONT_DISPLAY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(26.))
                                .child("See the work running"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            Button::new("preview-open-top", "Open in browser")
                                .icon("external")
                                .variant(ButtonVariant::Secondary)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open_preview_external(cx)),
                                ),
                        )
                        .child(
                            Button::new("preview-start-top", "Start preview")
                                .icon("play")
                                .variant(ButtonVariant::Primary)
                                .on_click(cx.listener(|this, _, _, cx| this.studio_start(cx))),
                        ),
                ),
        )
        .child(div().h(px(1.)).bg(Theme::BORDER_SOFT))
        .child(
            div()
                .flex_1()
                .min_h(px(0.))
                .id("preview-vscroll-1")
                .overflow_y_scroll()
                .child(
                    div()
                        .max_w(px(760.))
                        .mx_auto()
                        .px(px(28.))
                        .py(px(22.))
                        .child(surface(root, cx)),
                ),
        )
        .into_any_element()
}

pub fn surface(root: &mut Root, cx: &mut Context<Root>) -> AnyElement {
    let studio = root.studio.clone();
    let url = root.preview_url.clone();
    let session = root.current.clone();
    let running = studio
        .as_ref()
        .map(|studio| studio.running)
        .unwrap_or(false);
    let command = studio.as_ref().and_then(|studio| studio.command.clone());
    let error = studio
        .as_ref()
        .and_then(|studio| studio.error.clone())
        .or_else(|| root.preview_error.clone());

    div()
        .flex_1()
        .min_h(px(0.))
        .id("preview-vscroll-2").overflow_y_scroll()
        .p(px(22.))
        .child(
            div()
                .max_w(px(720.))
                .mx_auto()
                .flex()
                .flex_col()
                .gap(px(18.))
                .child(
                    div()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Theme::BORDER_SOFT)
                        .bg(Theme::SIDE)
                        .p(px(18.))
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(icon("eye", 15., if running { Theme::SUCCESS } else { Theme::TEXT_FAINT }))
                                        .child(
                                            div()
                                                .text_size(Type::BODY_LG)
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(Theme::TEXT)
                                                .child(if running { "Preview running" } else { "Preview stopped" }),
                                        )
                                        .child(badge(
                                            if running { "LIVE" } else { "IDLE" },
                                            if running { Theme::SUCCESS } else { Theme::TEXT_FAINT },
                                            if running { alpha(Theme::SUCCESS, 0.1) } else { Theme::SURFACE },
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .when(running, |element| {
                                            element.child(
                                                Button::new("preview-stop", "Stop")
                                                    .icon("stop")
                                                    .variant(ButtonVariant::Ghost)
                                                    .small()
                                                    .on_click(cx.listener(|this, _, _, cx| this.studio_stop(cx))),
                                            )
                                        })
                                        .child(
                                            Button::new("preview-restart", if running { "Restart" } else { "Start" })
                                                .icon("play")
                                                .variant(ButtonVariant::Primary)
                                                .small()
                                                .on_click(cx.listener(|this, _, _, cx| this.studio_start(cx))),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .text_size(Type::BODY_SM)
                                .text_color(Theme::TEXT_FAINT)
                                .child(if running {
                                    "The dev server is bound to loopback. Use the browser window to inspect the app, then describe changes in the transcript."
                                } else {
                                    "Start the preview to run the project's dev command. R-Code reports the URL and keeps the server local."
                                }),
                        )
                        .when_some(command, |element, command| {
                            element.child(
                                div()
                                    .rounded(px(5.))
                                    .bg(Theme::SURFACE_INSET)
                                    .border_1()
                                    .border_color(Theme::BORDER_SOFT)
                                    .px(px(10.))
                                    .py(px(8.))
                                    .font_family(FONT_MONO)
                                    .text_size(Type::BODY_SM)
                                    .text_color(Theme::TEXT_DIM)
                                    .child(command),
                            )
                        })
                        .when_some(url.clone(), |element, url| {
                            element.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .text_size(px(11.))
                                            .font_family(FONT_MONO)
                                            .text_color(Theme::ACCENT)
                                            .truncate()
                                            .child(url),
                                    )
                                    .child(
                                        Button::new("preview-open", "Open")
                                            .icon("external")
                                            .variant(ButtonVariant::Secondary)
                                            .small()
                                            .on_click(cx.listener(|this, _, _, cx| this.open_preview_external(cx))),
                                    ),
                            )
                        })
                        .when_some(error, |element, error| {
                            element.child(
                                div()
                                    .rounded(px(5.))
                                    .border_1()
                                    .border_color(alpha(Theme::DANGER, 0.35))
                                    .bg(alpha(Theme::DANGER, 0.06))
                                    .px(px(10.))
                                    .py(px(8.))
                                    .text_size(Type::BODY_SM)
                                    .text_color(Theme::DANGER)
                                    .child(error),
                            )
                        }),
                )
                .child(
                    div()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Theme::BORDER_SOFT)
                        .bg(Theme::SURFACE)
                        .p(px(18.))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(micro("WHY A BROWSER", Theme::TEXT_FAINT))
                        .child(
                            div()
                                .text_size(Type::BODY_SM)
                                .text_color(Theme::TEXT_DIM)
                                .child("GPUI renders native widgets; it has no embedded browser engine. R-Code preserves the preview capability by running the project's dev server and opening it in the system browser, instead of shipping a second Chromium. Selection and annotations remain available through Studio tooling in the transcript."),
                        ),
                )
                .when_some(session, |element, session| {
                    element.child(
                        div()
                            .rounded(px(8.))
                            .border_1()
                            .border_color(Theme::BORDER_SOFT)
                            .bg(Theme::SIDE)
                            .p(px(18.))
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(micro("SESSION", Theme::TEXT_FAINT))
                            .child(
                                div()
                                    .text_size(Type::BODY)
                                    .text_color(Theme::TEXT_DIM)
                                    .child(session.label().to_string()),
                            )
                            .child(
                                div()
                                    .text_size(Type::LABEL)
                                    .font_family(FONT_MONO)
                                    .text_color(Theme::TEXT_FAINT)
                                    .child(format::shorten(&session.directory, 72)),
                            ),
                    )
                }),
        )
        .into_any_element()
}
