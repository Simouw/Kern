//! Popover menu: anchored, keyboard-dismissable, no arbitrary restyling.

use gpui::prelude::*;
use gpui::{div, px, Context, IntoElement, SharedString};

use crate::app::Root;
use crate::kit::icon;
use crate::theme::{alpha, Theme, Type, FONT_MONO};

pub fn overlay(root: &mut Root, cx: &mut Context<Root>) -> gpui::AnyElement {
    let (anchor, items, selected) = match root.menu.as_ref() {
        Some(menu) => (menu.anchor, menu.items.clone(), menu.selected),
        None => return div().into_any_element(),
    };
    div()
        .absolute()
        .inset_0()
        .key_context("Overlay")
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.menu = None;
                cx.notify();
            }),
        )
        .on_action(cx.listener(|this, _: &crate::views::CloseOverlay, _, cx| this.dismiss(cx)))
        .child(
            div()
                .absolute()
                .left(anchor.x)
                .top(anchor.y)
                .w(px(248.))
                .py(px(4.))
                .rounded(px(8.))
                .border_1()
                .border_color(Theme::BORDER)
                .bg(Theme::SURFACE_2)
                .shadow_lg()
                .flex()
                .flex_col()
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .children(items.into_iter().enumerate().map(|(index, item)| {
                    let active = index == selected;
                    let id = item.id.clone();
                    let disabled = item.disabled;
                    div()
                        .id(SharedString::from(format!("menu-item-{id}")))
                        .mx(px(4.))
                        .px(px(8.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .rounded(px(4.))
                        .when(item.separator_before, |element| {
                            element
                                .mt(px(4.))
                                .border_t_1()
                                .border_color(Theme::BORDER_SOFT)
                                .pt(px(4.))
                        })
                        .when(active, |element| element.bg(Theme::SURFACE_3))
                        .when(!active && !disabled, |element| {
                            element.hover(|style| style.bg(alpha(Theme::SURFACE_3, 0.7)))
                        })
                        .when(!disabled, |element| element.cursor_pointer())
                        .when(disabled, |element| element.opacity(0.4))
                        .when(!disabled, |element| {
                            element.on_click(cx.listener(move |this, _, _, cx| {
                                this.menu_action(id.clone(), cx);
                            }))
                        })
                        .children(item.icon.map(|name| {
                            icon(
                                name,
                                13.,
                                if item.danger {
                                    Theme::DANGER
                                } else {
                                    Theme::TEXT_FAINT
                                },
                            )
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .flex()
                                .flex_col()
                                .gap(px(0.))
                                .child(
                                    div()
                                        .text_size(Type::BODY_SM)
                                        .text_color(if item.danger {
                                            Theme::DANGER
                                        } else {
                                            Theme::TEXT
                                        })
                                        .truncate()
                                        .child(item.label.clone()),
                                )
                                .children(item.detail.clone().map(|detail| {
                                    div()
                                        .text_size(px(9.))
                                        .font_family(FONT_MONO)
                                        .text_color(Theme::TEXT_GHOST)
                                        .truncate()
                                        .child(detail)
                                })),
                        )
                        .when(item.checked, |element| {
                            element.child(icon("check", 12., Theme::ACCENT))
                        })
                        .children(item.shortcut.map(|shortcut| {
                            div()
                                .text_size(px(9.))
                                .font_family(FONT_MONO)
                                .text_color(Theme::TEXT_GHOST)
                                .child(shortcut)
                        }))
                })),
        )
        .into_any_element()
}
