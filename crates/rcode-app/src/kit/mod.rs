#![allow(dead_code)] // The kit is a library surface; some variants are exercised by future screens.

//! R-Code's GPUI component kit.
//!
//! The visual language is R-Code's own (carbon surfaces, hairlines, one mustard
//! signal). The mechanics — hover/focus/active resolution, control heights,
//! keyboard-first lists, menu behaviour — follow the reference implementations
//! documented in `docs/GPUI_MIGRATION.md`.

pub mod editor;

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    div, px, svg, AnimationExt, AnyElement, App, ClickEvent, Div, ElementId, FontWeight, Hsla,
    IntoElement, MouseButton, Pixels, SharedString, Window,
};

use crate::assets;
use crate::theme::{alpha, Theme, Type, FONT_DISPLAY, FONT_SANS};

/// Element ids are strings; this keeps call sites terse while staying unique.
pub fn id(value: impl Into<SharedString>) -> ElementId {
    ElementId::Name(value.into())
}

pub fn icon(name: &str, size: f32, color: impl Into<Hsla>) -> impl IntoElement {
    svg()
        .path(assets::icon_path(name))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// Uppercase technical micro-label used throughout the control room.
pub fn micro(text: impl Into<SharedString>, color: impl Into<Hsla>) -> impl IntoElement {
    div()
        .text_size(Type::MICRO)
        .font_family(FONT_SANS)
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .line_height(px(14.))
        .child(text.into())
}

pub fn label(
    text: impl Into<SharedString>,
    size: Pixels,
    color: impl Into<Hsla>,
) -> impl IntoElement {
    div()
        .text_size(size)
        .font_family(FONT_SANS)
        .text_color(color)
        .child(text.into())
}

pub fn display(
    text: impl Into<SharedString>,
    size: Pixels,
    color: impl Into<Hsla>,
) -> impl IntoElement {
    div()
        .font_family(FONT_DISPLAY)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(size)
        .text_color(color)
        .line_height(size * 1.12)
        .child(text.into())
}

pub fn mono(
    text: impl Into<SharedString>,
    size: Pixels,
    color: impl Into<Hsla>,
) -> impl IntoElement {
    div()
        .font_family(crate::theme::FONT_MONO)
        .text_size(size)
        .text_color(color)
        .child(text.into())
}

pub fn kbd(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .h(px(18.))
        .min_w(px(18.))
        .px(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(Theme::BORDER_SOFT)
        .bg(Theme::SURFACE)
        .font_family(crate::theme::FONT_MONO)
        .text_size(px(10.))
        .text_color(Theme::TEXT_FAINT)
        .child(text.into())
}

pub fn dot(color: Hsla, size: f32) -> impl IntoElement {
    div().size(px(size)).flex_none().rounded(px(size)).bg(color)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Quiet,
    Danger,
    Soft,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    Md,
    Lg,
}

impl ButtonSize {
    fn height(self) -> Pixels {
        match self {
            ButtonSize::Sm => Theme::CONTROL_SM,
            ButtonSize::Md => Theme::CONTROL_MD,
            ButtonSize::Lg => Theme::CONTROL_LG,
        }
    }
    fn padding(self) -> Pixels {
        match self {
            ButtonSize::Sm => px(8.),
            ButtonSize::Md => px(10.),
            ButtonSize::Lg => px(12.),
        }
    }
    fn text(self) -> Pixels {
        match self {
            ButtonSize::Sm | ButtonSize::Md => Type::BODY_SM,
            ButtonSize::Lg => Type::BODY,
        }
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub struct Button {
    element_id: ElementId,
    text: SharedString,
    icon_name: Option<&'static str>,
    trailing_icon: Option<&'static str>,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: bool,
    loading: bool,
    full_width: bool,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(element_id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            element_id: id(element_id),
            text: text.into(),
            icon_name: None,
            trailing_icon: None,
            variant: ButtonVariant::Secondary,
            size: ButtonSize::Md,
            disabled: false,
            loading: false,
            full_width: false,
            on_click: None,
        }
    }

    pub fn icon(mut self, name: &'static str) -> Self {
        self.icon_name = Some(name);
        self
    }

    pub fn trailing_icon(mut self, name: &'static str) -> Self {
        self.trailing_icon = Some(name);
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn small(mut self) -> Self {
        self.size = ButtonSize::Sm;
        self
    }

    pub fn large(mut self) -> Self {
        self.size = ButtonSize::Lg;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl IntoElement for Button {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        let (bg, fg, border, hover): (Hsla, Hsla, Option<Hsla>, Hsla) = match self.variant {
            ButtonVariant::Primary => (
                Theme::SOLID,
                Theme::ON_SOLID,
                None,
                Hsla {
                    h: 0.1429,
                    s: 0.2,
                    l: 0.98,
                    a: 1.0,
                },
            ),
            ButtonVariant::Secondary => (
                Theme::SURFACE,
                Theme::TEXT,
                Some(Theme::BORDER),
                Theme::SURFACE_2,
            ),
            ButtonVariant::Ghost => (Theme::BG, Theme::TEXT_DIM, None, Theme::SURFACE_2),
            ButtonVariant::Quiet => (
                alpha(Theme::SURFACE_2, 0.0),
                Theme::TEXT_FAINT,
                None,
                alpha(Theme::SURFACE_2, 0.9),
            ),
            ButtonVariant::Danger => (
                alpha(Theme::DANGER, 0.12),
                Theme::DANGER,
                Some(alpha(Theme::DANGER, 0.25)),
                alpha(Theme::DANGER, 0.18),
            ),
            ButtonVariant::Soft => (
                alpha(Theme::ACCENT, 0.1),
                Theme::ACCENT,
                Some(alpha(Theme::ACCENT, 0.2)),
                alpha(Theme::ACCENT, 0.16),
            ),
        };

        let text = self.text.clone();
        let mut element = div()
            .id(self.element_id)
            .h(self.size.height())
            .px(self.size.padding())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .rounded(px(6.))
            .bg(bg)
            .text_size(self.size.text())
            .font_family(FONT_SANS)
            .font_weight(FontWeight::MEDIUM)
            .text_color(if self.disabled || self.loading {
                Theme::TEXT_FAINT
            } else {
                fg
            })
            .border_1()
            .border_color(border.unwrap_or(bg))
            .when(self.full_width, |element| element.w_full())
            .when(
                self.on_click.is_some() && !self.disabled && !self.loading,
                |element| {
                    element
                        .cursor_pointer()
                        .hover(move |style| style.bg(hover))
                        .active(|style| style.bg(Theme::SURFACE_3))
                },
            );

        if let Some(icon_name) = self.icon_name {
            element = element.child(icon(
                icon_name,
                if self.size == ButtonSize::Sm {
                    13.
                } else {
                    14.
                },
                if self.disabled || self.loading {
                    Theme::TEXT_FAINT
                } else {
                    fg
                },
            ));
        }

        if self.loading {
            element = element.child(Spinner::new(12., fg));
        }

        element = element.child(
            div()
                .text_size(Type::BODY_SM)
                .font_weight(FontWeight::MEDIUM)
                .child(text),
        );

        if let Some(icon_name) = self.trailing_icon {
            element = element.child(icon(icon_name, 13., Theme::TEXT_FAINT));
        }

        if let Some(handler) = self.on_click.clone() {
            if !self.disabled && !self.loading {
                element = element.on_click(move |event, window, cx| handler(event, window, cx));
            }
        }

        element.into_any_element()
    }
}

/// Square icon-only button. Same geometry as Zed's `IconButton`: 24/28/32px.
pub struct IconButton {
    element_id: ElementId,
    name: &'static str,
    size: Pixels,
    icon_size: f32,
    color: Option<Hsla>,
    selected: bool,
    disabled: bool,
    tooltip: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl IconButton {
    pub fn new(element_id: impl Into<SharedString>, name: &'static str) -> Self {
        Self {
            element_id: id(element_id),
            name,
            size: Theme::CONTROL_MD,
            icon_size: 15.,
            color: None,
            selected: false,
            disabled: false,
            tooltip: None,
            on_click: None,
        }
    }

    pub fn small(mut self) -> Self {
        self.size = px(24.);
        self.icon_size = 13.;
        self
    }

    pub fn size(mut self, size: Pixels, icon_size: f32) -> Self {
        self.size = size;
        self.icon_size = icon_size;
        self
    }

    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl IntoElement for IconButton {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        let interactive = self.on_click.is_some() && !self.disabled;
        let foreground = self.color.unwrap_or(if self.selected {
            Theme::TEXT
        } else {
            Theme::TEXT_FAINT
        });
        let mut element = div()
            .id(self.element_id)
            .size(self.size)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .bg(if self.selected {
                Theme::SURFACE_2
            } else {
                Theme::BG
            })
            .when(interactive, |element| {
                element
                    .cursor_pointer()
                    .hover(|style| style.bg(Theme::SURFACE_2))
                    .when(self.selected, |element| element.bg(Theme::SURFACE_2))
            })
            .when(self.disabled, |element| element.opacity(0.45))
            .child(icon(self.name, self.icon_size, foreground));
        if let Some(handler) = self.on_click {
            if interactive {
                element = element.on_click(move |event, window, cx| handler(event, window, cx));
            }
        }
        if let Some(tooltip) = self.tooltip {
            element = element.tooltip(text_tooltip(tooltip));
        }
        element.into_any_element()
    }
}

pub struct Spinner {
    size: f32,
    color: Hsla,
}

impl Spinner {
    pub fn new(size: f32, color: impl Into<Hsla>) -> Self {
        Self {
            size,
            color: color.into(),
        }
    }
}

impl IntoElement for Spinner {
    type Element = AnyElement;
    fn into_element(self) -> AnyElement {
        use std::time::Duration;
        gpui::svg()
            .path(assets::icon_path("refresh"))
            .size(px(self.size))
            .text_color(self.color)
            .flex_none()
            .with_animation(
                "r-code-spinner",
                gpui::Animation::new(Duration::from_millis(900)).repeat(),
                |svg, delta| {
                    svg.with_transformation(gpui::Transformation::rotate(gpui::percentage(delta)))
                },
            )
            .into_any_element()
    }
}

/// Pill for counts and statuses. R-Code never uses pills for ordinary actions.
pub fn badge(text: impl Into<SharedString>, fg: Hsla, bg: Hsla) -> impl IntoElement {
    div()
        .h(px(18.))
        .px(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(999.))
        .bg(bg)
        .text_size(px(10.))
        .font_family(crate::theme::FONT_MONO)
        .text_color(fg)
        .child(text.into())
}

pub fn divider() -> impl IntoElement {
    div().h(px(1.)).w_full().bg(Theme::BORDER_SOFT)
}

pub fn section_label(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .px(px(12.))
        .pt(px(14.))
        .pb(px(6.))
        .text_size(Type::MICRO)
        .font_family(FONT_SANS)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Theme::TEXT_FAINT)
        .child(text.into())
}

/// Thin meter used for context usage and quota.
pub fn meter(fraction: f32, color: Hsla) -> impl IntoElement {
    let fraction = fraction.clamp(0.0, 1.0);
    div()
        .h(px(3.))
        .w_full()
        .rounded(px(999.))
        .bg(Theme::SURFACE_3)
        .child(
            div()
                .h_full()
                .w(gpui::relative(fraction))
                .rounded(px(999.))
                .bg(color),
        )
}

pub fn key_value_row(
    key: impl Into<SharedString>,
    value: impl Into<SharedString>,
    tone: Option<Hsla>,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .h(px(24.))
        .child(
            div()
                .text_size(Type::LABEL)
                .text_color(Theme::TEXT_FAINT)
                .child(key.into()),
        )
        .child(
            div()
                .text_size(Type::BODY_SM)
                .text_color(tone.unwrap_or(Theme::TEXT_DIM))
                .font_family(crate::theme::FONT_MONO)
                .child(value.into()),
        )
}

/// Clickable list row with keyboard-visible selected state.
pub struct Row {
    element_id: ElementId,
    selected: bool,
    on_click: Option<ClickHandler>,
    child: Option<AnyElement>,
    padding: Pixels,
    height: Option<Pixels>,
}

impl Row {
    pub fn new(element_id: impl Into<SharedString>) -> Self {
        Self {
            element_id: id(element_id),
            selected: false,
            on_click: None,
            child: None,
            padding: px(10.),
            height: None,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn padding(mut self, padding: Pixels) -> Self {
        self.padding = padding;
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.child = Some(child.into_any_element());
        self
    }
}

impl IntoElement for Row {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        let selected = self.selected;
        let mut element = div()
            .id(self.element_id)
            .w_full()
            .px(self.padding)
            .when_some(self.height, |element, height| element.h(height))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(5.))
            .bg(if selected {
                Theme::SURFACE_2
            } else {
                Theme::BG
            })
            .when(!selected, |element| {
                element.hover(|style| style.bg(alpha(Theme::SURFACE_2, 0.55)))
            })
            .when(self.on_click.is_some(), |element| element.cursor_pointer());

        if let Some(child) = self.child {
            element = element.child(child);
        }
        if let Some(handler) = self.on_click {
            element = element.on_click(move |event, window, cx| handler(event, window, cx));
        }
        element.into_any_element()
    }
}

/// Text tooltip body used by `.tooltip(..)`.
pub struct TooltipText(pub SharedString);

impl gpui::Render for TooltipText {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.))
            .py(px(5.))
            .rounded(px(5.))
            .border_1()
            .border_color(Theme::BORDER)
            .bg(Theme::SURFACE_3)
            .text_size(Type::BODY_SM)
            .text_color(Theme::TEXT_DIM)
            .child(self.0.clone())
    }
}

pub fn text_tooltip(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView + 'static {
    let text = text.into();
    move |_window, cx| cx.new(|_| TooltipText(text.clone())).into()
}

/// Modal backdrop + centered panel. Returns a full-window layer.
pub fn layer(child: impl IntoElement) -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(Hsla {
            h: 0.,
            s: 0.,
            l: 0.,
            a: 0.55,
        })
        .child(child)
}

/// Blur-free translucent scrim used behind menus (click to dismiss).
pub fn scrim(element_id: impl Into<SharedString>) -> gpui::Stateful<Div> {
    div().id(id(element_id)).absolute().inset_0().bg(Hsla {
        h: 0.,
        s: 0.,
        l: 0.,
        a: 0.001,
    })
}

pub fn divider_vertical() -> impl IntoElement {
    div()
        .w(px(1.))
        .h(px(16.))
        .bg(Theme::BORDER_SOFT)
        .flex_none()
}

pub fn centered_text(
    text: impl Into<SharedString>,
    color: impl Into<Hsla>,
    size: Pixels,
) -> impl IntoElement {
    div().text_size(size).text_color(color).child(text.into())
}

pub fn on_secondary_click(
    handler: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        if event.button == MouseButton::Right {
            handler(event, window, cx);
        }
    }
}
