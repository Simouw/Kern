//! Modal dialogs: create, rename, deny-with-instruction, delete.

use gpui::prelude::*;
use gpui::{div, px, Context, FontWeight, IntoElement};

use crate::app::{DialogKind, Root};
use crate::kit::{icon, Button, ButtonVariant};
use crate::theme::{Theme, Type, FONT_DISPLAY};

pub fn overlay(root: &mut Root, cx: &mut Context<Root>) -> gpui::AnyElement {
    let Some(dialog) = root.dialog.as_ref() else {
        return div().into_any_element();
    };
    let title = dialog.title.clone();
    let body = dialog.body.clone();
    let confirm = dialog.confirm.clone();
    let danger = dialog.danger;
    let input = dialog.input.clone();
    let kind = dialog.kind;
    let error = dialog.error.clone();

    div()
        .absolute()
        .inset_0()
        .bg(gpui::Hsla {
            h: 0.,
            s: 0.,
            l: 0.,
            a: 0.45,
        })
        .flex()
        .items_center()
        .justify_center()
        .key_context("Overlay")
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, _, _, cx| this.dismiss(cx)),
        )
        .on_action(cx.listener(|this, _: &crate::views::CloseOverlay, _, cx| this.dismiss(cx)))
        .child(
            div()
                .id("dialog")
                .w(px(460.))
                .rounded(px(10.))
                .border_1()
                .border_color(Theme::BORDER)
                .bg(Theme::SURFACE)
                .shadow_lg()
                .p(px(18.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family(FONT_DISPLAY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(18.))
                                .text_color(Theme::TEXT)
                                .child(title),
                        )
                        .child(
                            div()
                                .id("dialog-close")
                                .size(px(22.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(4.))
                                .cursor_pointer()
                                .hover(|style| style.bg(Theme::SURFACE_2))
                                .on_click(cx.listener(|this, _, _, cx| this.dismiss(cx)))
                                .child(icon("close", 12., Theme::TEXT_FAINT)),
                        ),
                )
                .child(
                    div()
                        .text_size(Type::BODY_SM)
                        .text_color(Theme::TEXT_FAINT)
                        .child(body),
                )
                .when(kind != DialogKind::Delete, |element| {
                    element.child(
                        div()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(Theme::BORDER)
                            .bg(Theme::SURFACE_INSET)
                            .px(px(2.))
                            .child(input),
                    )
                })
                .when_some(error, |element, error| {
                    element.child(
                        div()
                            .text_size(Type::LABEL)
                            .text_color(Theme::DANGER)
                            .child(error),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            Button::new("dialog-cancel", "Cancel")
                                .variant(ButtonVariant::Ghost)
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| this.dismiss(cx))),
                        )
                        .child(
                            Button::new("dialog-confirm", confirm)
                                .variant(if danger {
                                    ButtonVariant::Danger
                                } else {
                                    ButtonVariant::Primary
                                })
                                .icon(if danger { "alert" } else { "check" })
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| this.confirm_dialog(cx))),
                        ),
                ),
        )
        .into_any_element()
}
