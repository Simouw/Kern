//! Command palette: fuzzy-ish command and session launcher (Linear mechanics).

use gpui::prelude::*;
use gpui::{div, px, Context, IntoElement, SharedString};

use crate::app::Root;
use crate::kit::{icon, kbd};
use crate::theme::{Theme, Type, FONT_MONO};

pub fn overlay(root: &mut Root, cx: &mut Context<Root>) -> gpui::AnyElement {
    let items = root.palette_items();
    let selected = root.palette_selected();
    let query = root.palette.as_ref().map(|palette| palette.query.clone());
    let count = items.len();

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
        .justify_center()
        .pt(px(86.))
        .key_context("Palette")
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, _, _, cx| this.dismiss(cx)),
        )
        .on_action(cx.listener(|this, _: &crate::views::PaletteDown, _, cx| {
            this.palette_move(1, cx);
        }))
        .on_action(cx.listener(|this, _: &crate::views::PaletteUp, _, cx| {
            this.palette_move(-1, cx);
        }))
        .on_action(cx.listener(|this, _: &crate::views::CloseOverlay, _, cx| this.dismiss(cx)))
        .child(
            div()
                .id("palette-panel")
                .w(px(620.))
                .max_h(px(520.))
                .rounded(px(10.))
                .border_1()
                .border_color(Theme::BORDER)
                .bg(Theme::SURFACE)
                .shadow_lg()
                .flex()
                .flex_col()
                .overflow_hidden()
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .h(px(52.))
                        .px(px(12.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .border_b_1()
                        .border_color(Theme::BORDER_SOFT)
                        .child(div().flex_1().min_w(px(0.)).h_full().children(query))
                        .child(kbd("esc")),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h(px(0.))
                        .max_h(px(420.))
                        .id("palette-vscroll-1")
                        .overflow_y_scroll()
                        .py(px(4.))
                        .when(items.is_empty(), |element| {
                            element.child(
                                div()
                                    .px(px(14.))
                                    .py(px(16.))
                                    .text_size(Type::BODY_SM)
                                    .text_color(Theme::TEXT_FAINT)
                                    .child("No matching commands."),
                            )
                        })
                        .children(items.into_iter().enumerate().map(|(index, item)| {
                            let active = index == selected;
                            let id = item.id.clone();
                            div()
                                .id(SharedString::from(format!("palette-item-{}", item.id)))
                                .mx(px(6.))
                                .px(px(10.))
                                .h(px(38.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .rounded(px(5.))
                                .when(active, |element| element.bg(Theme::SURFACE_3))
                                .cursor_pointer()
                                .when(!active, |element| {
                                    element.hover(|style| style.bg(Theme::SURFACE_2))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.run_palette(id.clone(), cx);
                                }))
                                .child(icon(
                                    item.icon,
                                    14.,
                                    if active {
                                        Theme::TEXT
                                    } else {
                                        Theme::TEXT_FAINT
                                    },
                                ))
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
                                                .text_color(if active {
                                                    Theme::TEXT
                                                } else {
                                                    Theme::TEXT_DIM
                                                })
                                                .truncate()
                                                .child(item.title),
                                        )
                                        .child(
                                            div()
                                                .text_size(Type::LABEL)
                                                .text_color(Theme::TEXT_FAINT)
                                                .truncate()
                                                .child(item.subtitle),
                                        ),
                                )
                                .children(item.shortcut.map(|shortcut| {
                                    div()
                                        .text_size(px(10.))
                                        .font_family(FONT_MONO)
                                        .text_color(Theme::TEXT_GHOST)
                                        .child(shortcut)
                                }))
                        })),
                )
                .child(
                    div()
                        .h(px(34.))
                        .px(px(12.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .border_t_1()
                        .border_color(Theme::BORDER_SOFT)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(hint("↑↓", "move"))
                                .child(hint("↵", "run"))
                                .child(hint("esc", "close")),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_GHOST)
                                .child(format!("{count} RESULTS")),
                        ),
                ),
        )
        .into_any_element()
}

fn hint(key: &'static str, label: &'static str) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(10.))
                .font_family(FONT_MONO)
                .text_color(Theme::TEXT_FAINT)
                .child(key),
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(Theme::TEXT_GHOST)
                .child(label),
        )
}
