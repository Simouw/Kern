//! A multiline text editor for GPUI.
//!
//! Structurally derived from GPUI's `examples/input.rs` (Apache-2.0, Zed
//! Industries) — the `Element` + `EntityInputHandler` contract for a text field
//! is not public API sugar, so it is reused and extended for wrapped, multiline
//! content with scrolling. Selection painting and multiline cursor movement are
//! original.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    actions, div, fill, point, px, size, App, Bounds, ClipboardItem, CursorStyle, Element,
    ElementId, ElementInputHandler, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    GlobalElementId, Hsla, IntoElement, KeyBinding, LayoutId, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Render, ShapedLine, SharedString, Style,
    TextAlign, TextRun, TextStyle, UTF16Selection, UnderlineStyle, Window, WrappedLine,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::theme::{alpha, Theme, FONT_MONO, FONT_SANS};

actions!(
    editor,
    [
        Backspace,
        Delete,
        Left,
        Right,
        Up,
        Down,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
        Enter,
        Escape,
        ShowCharacterPalette,
    ]
);

#[derive(Clone, Debug)]
pub enum EditorEvent {
    Submit,
    Escape,
    Changed(SharedString),
}

pub struct Editor {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    multiline: bool,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    is_selecting: bool,
    pub font_size: Pixels,
    pub line_height: Pixels,
    pub padding: Pixels,
    pub min_height: Pixels,
    pub max_height: Pixels,
    /// Grows with content between `min_height` and `max_height`.
    pub auto_grow: bool,
    pub monospace: bool,
    /// When false, Enter inserts a newline and Cmd/Ctrl+Enter submits.
    pub submit_on_enter: bool,
    content_height: Pixels,
    scroll: Pixels,
    crouch: usize,
    last_bounds: Option<Bounds<Pixels>>,
    last_wrapped: Vec<WrappedLine>,
    paragraph_starts: Vec<usize>,
}

impl Editor {
    pub fn new(cx: &mut App) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: SharedString::default(),
            placeholder: SharedString::default(),
            multiline: false,
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            is_selecting: false,
            font_size: px(14.),
            line_height: px(21.),
            padding: px(8.),
            min_height: px(32.),
            max_height: px(240.),
            auto_grow: false,
            monospace: false,
            submit_on_enter: true,
            content_height: px(32.),
            scroll: Pixels::ZERO,
            crouch: 0,
            last_bounds: None,
            last_wrapped: Vec::new(),
            paragraph_starts: Vec::new(),
        }
    }

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    pub fn font_size(mut self, size: Pixels) -> Self {
        self.font_size = size;
        self.line_height = size * 1.5;
        self
    }

    pub fn line_height(mut self, height: Pixels) -> Self {
        self.line_height = height;
        self
    }

    pub fn padding(mut self, padding: Pixels) -> Self {
        self.padding = padding;
        self
    }

    pub fn min_height(mut self, height: Pixels) -> Self {
        self.min_height = height;
        self
    }

    pub fn max_height(mut self, height: Pixels) -> Self {
        self.max_height = height;
        self
    }

    pub fn auto_grow(mut self, min: Pixels, max: Pixels) -> Self {
        self.auto_grow = true;
        self.min_height = min;
        self.max_height = max;
        self
    }

    pub fn monospace(mut self, monospace: bool) -> Self {
        self.monospace = monospace;
        self
    }

    pub fn submit_on_enter(mut self, submit: bool) -> Self {
        self.submit_on_enter = submit;
        self
    }

    pub fn text(&self) -> &str {
        &self.content
    }

    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.content = text.into();
        self.selected_range = self.content.len()..self.content.len();
        self.selection_reversed = false;
        self.marked_range = None;
        self.scroll = Pixels::ZERO;
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set_text("", cx);
    }

    pub fn is_empty(&self) -> bool {
        self.content.trim().is_empty()
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus_handle.clone()
    }

    pub fn selected_range(&self) -> Range<usize> {
        self.selected_range.clone()
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        self.crouch = 0;
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        cx.notify();
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(index, _)| (index < offset).then_some(index))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(index, _)| (index > offset).then_some(index))
            .unwrap_or(self.content.len())
    }

    fn paragraph_range(&self, paragraph: usize) -> Range<usize> {
        let start = *self
            .paragraph_starts
            .get(paragraph)
            .unwrap_or(&self.content.len());
        let end = self
            .paragraph_starts
            .get(paragraph + 1)
            .map(|next| next.saturating_sub(1))
            .unwrap_or(self.content.len());
        start..end
    }

    fn paragraph_for(&self, offset: usize) -> usize {
        match self.paragraph_starts.binary_search(&offset) {
            Ok(index) => index,
            Err(index) => index.saturating_sub(1),
        }
    }

    fn x_for_offset(&self, offset: usize) -> Pixels {
        let paragraph = self.paragraph_for(offset);
        let Some(line) = self.last_wrapped.get(paragraph) else {
            return Pixels::ZERO;
        };
        let range = self.paragraph_range(paragraph);
        let local = offset.saturating_sub(range.start).min(line.len());
        line.position_for_index(local, self.line_height)
            .map(|point| point.x)
            .unwrap_or_else(|| line.width())
    }

    fn y_for_offset(&self, offset: usize) -> Pixels {
        let paragraph = self.paragraph_for(offset);
        let mut y = Pixels::ZERO;
        for line in self.last_wrapped.iter().take(paragraph) {
            y += line.size(self.line_height).height;
        }
        let Some(line) = self.last_wrapped.get(paragraph) else {
            return y;
        };
        let range = self.paragraph_range(paragraph);
        let local = offset.saturating_sub(range.start).min(line.len());
        y + line
            .position_for_index(local, self.line_height)
            .map(|point| point.y)
            .unwrap_or(Pixels::ZERO)
    }

    fn column_for_offset(&self, offset: usize) -> usize {
        let paragraph = self.paragraph_for(offset);
        let range = self.paragraph_range(paragraph);
        self.content[range.start..offset.min(range.end)]
            .graphemes(true)
            .count()
    }

    fn offset_for_column(&self, paragraph: usize, column: usize) -> usize {
        let range = self.paragraph_range(paragraph);
        let text = &self.content[range.clone()];
        let mut count = 0;
        for (index, _) in text.grapheme_indices(true) {
            if count == column {
                return range.start + index;
            }
            count += 1;
        }
        range.end
    }

    fn vertical(&mut self, delta: isize, cx: &mut Context<Self>) {
        if !self.multiline {
            return;
        }
        let offset = self.cursor_offset();
        let current = self.paragraph_for(offset);
        let column = self.column_for_offset(offset);
        let target = current
            .saturating_add_signed(delta)
            .min(self.paragraph_starts.len().saturating_sub(1));
        if target == current {
            return;
        }
        let target_offset = self.offset_for_column(target, column);
        self.move_to(target_offset, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let offset = self.cursor_offset();
            if offset == 0 {
                return;
            }
            self.select_to(self.previous_boundary(offset), cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let offset = self.cursor_offset();
            self.select_to(self.next_boundary(offset), cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.start, cx);
        }
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.end, cx);
        }
    }

    fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        self.vertical(-1, cx);
    }

    fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        self.vertical(1, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), cx);
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), cx);
    }

    fn select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        let offset = self.cursor_offset();
        let column = self.column_for_offset(offset);
        let paragraph = self.paragraph_for(offset);
        if paragraph == 0 {
            self.select_to(0, cx);
            return;
        }
        let target = self.offset_for_column(paragraph - 1, column);
        self.select_to(target, cx);
    }

    fn select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        let offset = self.cursor_offset();
        let column = self.column_for_offset(offset);
        let paragraph = self.paragraph_for(offset);
        if paragraph + 1 >= self.paragraph_starts.len() {
            self.select_to(self.content.len(), cx);
            return;
        }
        let target = self.offset_for_column(paragraph + 1, column);
        self.select_to(target, cx);
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.selected_range = 0..self.content.len();
        self.selection_reversed = false;
        cx.notify();
    }

    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        let paragraph = self.paragraph_for(self.cursor_offset());
        let start = self.paragraph_range(paragraph).start;
        self.move_to(start, cx);
    }

    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        let paragraph = self.paragraph_for(self.cursor_offset());
        let end = self.paragraph_range(paragraph).end;
        self.move_to(end, cx);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let text = if self.multiline {
                text.replace("\r\n", "\n")
            } else {
                text.replace(['\n', '\r'], " ")
            };
            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline && !self.submit_on_enter {
            self.replace_text_in_range(None, "\n", window, cx);
        } else {
            cx.emit(EditorEvent::Submit);
        }
    }

    fn escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(EditorEvent::Escape);
    }

    fn show_character_palette(
        &mut self,
        _: &ShowCharacterPalette,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.show_character_palette();
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.is_selecting = true;
        let index = self.index_for_mouse_position(event.position);
        if event.modifiers.shift {
            self.select_to(index, cx);
        } else {
            self.move_to(index, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_selecting {
            let index = self.index_for_mouse_position(event.position);
            self.select_to(index, cx);
        }
    }

    fn index_for_mouse_position(&self, position: gpui::Point<Pixels>) -> usize {
        let Some(bounds) = self.last_bounds.as_ref() else {
            return 0;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        let local_y = position.y - bounds.top() - self.padding + self.scroll;
        let mut y = Pixels::ZERO;
        for (index, line) in self.last_wrapped.iter().enumerate() {
            let height = line.size(self.line_height).height;
            if local_y < y + height || index + 1 == self.last_wrapped.len() {
                let inside = (local_y - y).max(Pixels::ZERO);
                let x = position.x - bounds.left() - self.padding;
                let candidate =
                    match line.closest_index_for_position(point(x, inside), self.line_height) {
                        Ok(index) => index,
                        Err(index) => index,
                    };
                let range = self.paragraph_range(index);
                return (range.start + candidate.min(range.end - range.start))
                    .min(self.content.len());
            }
            y += height;
        }
        self.content.len()
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    fn clamp_range(&self, range: Range<usize>) -> Range<usize> {
        let len = self.content.len();
        let mut start = range.start.min(len);
        let mut end = range.end.min(len);
        while start > 0 && !self.content.is_char_boundary(start) {
            start -= 1;
        }
        while end > 0 && end < len && !self.content.is_char_boundary(end) {
            end -= 1;
        }
        if end < start {
            end = start;
        }
        start..end
    }

    fn refresh_paragraphs(&mut self) {
        self.paragraph_starts.clear();
        self.paragraph_starts.push(0);
        for (index, byte) in self.content.bytes().enumerate() {
            if byte == b'\n' {
                self.paragraph_starts.push(index + 1);
            }
        }
    }
}

impl EventEmitter<EditorEvent> for Editor {}

impl Focusable for Editor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for Editor {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        self.paragraph_starts.clear();
        self.refresh_paragraphs();
        cx.emit(EditorEvent::Changed(self.content.clone()));
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        self.marked_range = if new_text.is_empty() {
            None
        } else {
            Some(range.start..range.start + new_text.len())
        };
        self.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .map(|new_range| new_range.start + range.start..new_range.end + range.start)
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.paragraph_starts.clear();
        self.refresh_paragraphs();
        cx.emit(EditorEvent::Changed(self.content.clone()));
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        let start = point(
            bounds.left() + self.padding + self.x_for_offset(range.start),
            bounds.top() + self.padding + self.y_for_offset(range.start),
        );
        let end = point(
            bounds.left() + self.padding + self.x_for_offset(range.end),
            bounds.top() + self.padding + self.y_for_offset(range.end) + self.line_height,
        );
        Some(Bounds::from_corners(start, end))
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let bounds = self.last_bounds?;
        let local = bounds.localize(&point)?;
        let index = self.index_for_mouse_position(point);
        let _ = local;
        Some(self.offset_to_utf16(index))
    }
}

struct PrepaintState {
    wrapped: Vec<WrappedLine>,
    cursor: Option<PaintQuad>,
    selections: Vec<PaintQuad>,
    content_height: Pixels,
    scroll: Pixels,
}

struct EditorElement {
    editor: gpui::Entity<Editor>,
}

impl IntoElement for EditorElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for EditorElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let editor = self.editor.read(cx);
        let height = if editor.auto_grow {
            editor
                .content_height
                .clamp(editor.min_height, editor.max_height)
        } else {
            editor.min_height
        };
        let mut style = Style::default();
        style.size.width = gpui::relative(1.).into();
        style.size.height = height.into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let editor = self.editor.read(cx);
        let font_size = editor.font_size;
        let line_height = editor.line_height;
        let padding = editor.padding;
        let content = editor.content.clone();
        let selected_range = editor.selected_range.clone();
        let cursor_offset = editor.cursor_offset();
        let marked_range = editor.marked_range.clone();
        let placeholder = editor.placeholder.clone();
        let multiline = editor.multiline;
        let monospace = editor.monospace;
        let focused = editor.focus_handle.is_focused(window);

        let base_color: Hsla = Theme::TEXT;
        let (display_text, text_color) = if content.is_empty() {
            (placeholder.clone(), Theme::TEXT_FAINT)
        } else {
            (content.clone(), base_color)
        };
        let font_family = if monospace { FONT_MONO } else { FONT_SANS };
        let style = TextStyle {
            font_family: font_family.into(),
            font_size: font_size.into(),
            color: text_color,
            line_height: line_height.into(),
            ..Default::default()
        };
        let font = style.font();

        let run = TextRun {
            len: display_text.len(),
            font,
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs: Vec<TextRun> = if let Some(marked) = marked_range.as_ref() {
            vec![
                TextRun {
                    len: marked.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked.end - marked.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len().saturating_sub(marked.end),
                    ..run.clone()
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };

        let wrap_width = if multiline {
            Some(bounds.size.width - padding * 2.)
        } else {
            None
        };

        let wrapped = if display_text.is_empty() {
            Vec::new()
        } else {
            window
                .text_system()
                .shape_text(display_text.clone(), font_size, &runs, wrap_width, None)
                .map(|lines| lines.into_iter().collect::<Vec<_>>())
                .unwrap_or_default()
        };

        let mut content_height = padding * 2.;
        for line in &wrapped {
            content_height += line.size(line_height).height;
        }
        if wrapped.is_empty() {
            content_height += line_height;
        }

        let max_scroll = (content_height - bounds.size.height).max(Pixels::ZERO);
        let mut scroll = editor.scroll;
        if content.is_empty() {
            scroll = Pixels::ZERO;
        } else {
            // Keep the cursor in view.
            let mut y = Pixels::ZERO;
            let paragraph_starts = &editor.paragraph_starts;
            let paragraph = match paragraph_starts.binary_search(&cursor_offset) {
                Ok(index) => index,
                Err(index) => index.saturating_sub(1),
            };
            for line in wrapped.iter().take(paragraph) {
                y += line.size(line_height).height;
            }
            if let Some(line) = wrapped.get(paragraph) {
                let range_start = *paragraph_starts.get(paragraph).unwrap_or(&0);
                let range_end = paragraph_starts
                    .get(paragraph + 1)
                    .map(|next| next.saturating_sub(1))
                    .unwrap_or(cursor_offset.max(range_start));
                let local = cursor_offset
                    .saturating_sub(range_start)
                    .min(range_end - range_start);
                if let Some(position) = line.position_for_index(local, line_height) {
                    y += position.y;
                }
            }
            let cursor_top = y;
            let cursor_bottom = y + line_height;
            let visible_top = scroll;
            let visible_bottom = scroll + bounds.size.height - padding * 2.;
            if cursor_top < visible_top {
                scroll = cursor_top;
            } else if cursor_bottom > visible_bottom {
                scroll = cursor_bottom - (bounds.size.height - padding * 2.);
            }
            scroll = scroll.max(Pixels::ZERO).min(max_scroll);
        }

        // Build selection rectangles (paragraph by paragraph, visual row by row).
        let mut selections = Vec::new();
        let selection_start = selected_range.start.min(selected_range.end);
        let selection_end = selected_range.end.max(selected_range.start);
        if selection_end > selection_start {
            for (index, line) in wrapped.iter().enumerate() {
                let range = if let Some(next) = editor.paragraph_starts.get(index + 1) {
                    *editor.paragraph_starts.get(index).unwrap_or(&0)..next.saturating_sub(1)
                } else {
                    *editor.paragraph_starts.get(index).unwrap_or(&0)..content.len()
                };
                let start = selection_start.max(range.start);
                let end = selection_end.min(range.end);
                if start >= end {
                    continue;
                }
                let mut y = Pixels::ZERO;
                for previous in wrapped.iter().take(index) {
                    y += previous.size(line_height).height;
                }
                let local_start = start - range.start;
                let local_end = end - range.start;
                let line_height_px = line.size(line_height).height;
                let rows = (line_height_px / line_height).round().max(1.) as usize;
                for row in 0..rows {
                    let row_y = line_height * row as f32 + line_height * 0.5;
                    let row_start =
                        match line.closest_index_for_position(point(px(-1.), row_y), line_height) {
                            Ok(index) | Err(index) => index,
                        };
                    let row_end = match line.closest_index_for_position(
                        point(bounds.size.width + px(40.), row_y),
                        line_height,
                    ) {
                        Ok(index) | Err(index) => index,
                    };
                    let from = local_start.max(row_start);
                    let to = local_end.min(row_end);
                    if from >= to {
                        continue;
                    }
                    let x1 = line
                        .position_for_index(from, line_height)
                        .map(|p| p.x)
                        .unwrap_or(Pixels::ZERO);
                    let x2 = line
                        .position_for_index(to, line_height)
                        .map(|p| p.x)
                        .unwrap_or(Pixels::ZERO);
                    selections.push(fill(
                        Bounds::new(
                            point(
                                bounds.left() + padding + x1,
                                bounds.top() + padding + y - scroll + line_height * row as f32,
                            ),
                            size((x2 - x1).max(px(1.)), line_height),
                        ),
                        alpha(Theme::ACCENT, 0.22),
                    ));
                }
            }
        }

        // Cursor.
        let mut cursor = None;
        if focused && content == display_text {
            let x = if content.is_empty() {
                Pixels::ZERO
            } else {
                let paragraph = match editor.paragraph_starts.binary_search(&cursor_offset) {
                    Ok(index) => index,
                    Err(index) => index.saturating_sub(1),
                };
                let line = wrapped.get(paragraph);
                let range_start = *editor.paragraph_starts.get(paragraph).unwrap_or(&0);
                line.and_then(|line| {
                    let local = cursor_offset.saturating_sub(range_start).min(line.len());
                    line.position_for_index(local, line_height).map(|p| p.x)
                })
                .unwrap_or(Pixels::ZERO)
            };
            let mut y = Pixels::ZERO;
            for line in wrapped.iter().take(
                match editor.paragraph_starts.binary_search(&cursor_offset) {
                    Ok(index) => index,
                    Err(index) => index.saturating_sub(1),
                },
            ) {
                y += line.size(line_height).height;
            }
            if let Some(paragraph) = editor.paragraph_starts.binary_search(&cursor_offset).ok() {
                // Cursor sits at the start of a paragraph.
                let _ = paragraph;
            }
            cursor = Some(fill(
                Bounds::new(
                    point(
                        bounds.left() + padding + x,
                        bounds.top() + padding + y - scroll,
                    ),
                    size(px(1.5), line_height),
                ),
                Theme::ACCENT,
            ));
        }

        self.editor.update(cx, |editor, cx| {
            editor.last_bounds = Some(bounds);
            editor.last_wrapped = wrapped.clone();
            editor.scroll = scroll;
            if editor.auto_grow && (editor.content_height - content_height).abs() > px(0.5) {
                editor.content_height = content_height;
                cx.notify();
            }
        });

        PrepaintState {
            wrapped,
            cursor,
            selections,
            content_height,
            scroll,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.editor.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.editor.clone()),
            cx,
        );

        for selection in prepaint.selections.drain(..) {
            window.paint_quad(selection);
        }

        let padding = self.editor.read(cx).padding;
        let line_height = self.editor.read(cx).line_height;
        let mut y = bounds.top() + padding - prepaint.scroll;
        let origin_x = bounds.left() + padding;
        for line in &prepaint.wrapped {
            let height = line.size(line_height).height;
            let _ = line.paint(
                point(origin_x, y),
                line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
            y += height;
        }

        if let Some(cursor) = prepaint.cursor.take() {
            window.paint_quad(cursor);
        }
    }
}

impl Render for Editor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("editor-surface")
            .size_full()
            .overflow_hidden()
            .key_context("Editor")
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::enter))
            .on_action(cx.listener(Self::escape))
            .on_action(cx.listener(Self::show_character_palette))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .child(EditorElement {
                editor: cx.entity(),
            })
    }
}

/// Key bindings for editors. Registered once at startup.
pub fn key_bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("backspace", Backspace, Some("Editor")),
        KeyBinding::new("delete", Delete, Some("Editor")),
        KeyBinding::new("left", Left, Some("Editor")),
        KeyBinding::new("right", Right, Some("Editor")),
        KeyBinding::new("up", Up, Some("Editor")),
        KeyBinding::new("down", Down, Some("Editor")),
        KeyBinding::new("shift-left", SelectLeft, Some("Editor")),
        KeyBinding::new("shift-right", SelectRight, Some("Editor")),
        KeyBinding::new("shift-up", SelectUp, Some("Editor")),
        KeyBinding::new("shift-down", SelectDown, Some("Editor")),
        KeyBinding::new("secondary-a", SelectAll, Some("Editor")),
        KeyBinding::new("secondary-a", SelectAll, Some("Editor")),
        KeyBinding::new("secondary-v", Paste, Some("Editor")),
        KeyBinding::new("secondary-v", Paste, Some("Editor")),
        KeyBinding::new("secondary-c", Copy, Some("Editor")),
        KeyBinding::new("secondary-c", Copy, Some("Editor")),
        KeyBinding::new("secondary-x", Cut, Some("Editor")),
        KeyBinding::new("secondary-x", Cut, Some("Editor")),
        KeyBinding::new("home", Home, Some("Editor")),
        KeyBinding::new("end", End, Some("Editor")),
        KeyBinding::new("enter", Enter, Some("Editor")),
        KeyBinding::new("shift-enter", Enter, Some("Editor")),
        KeyBinding::new("escape", Escape, Some("Editor")),
        KeyBinding::new("secondary-alt-space", ShowCharacterPalette, Some("Editor")),
    ]
}

/// Helper for single-line fields: the shaped line used for hit-testing.
pub fn single_line_x(line: &ShapedLine, index: usize) -> Pixels {
    line.x_for_index(index)
}

/// Mono label used inside editors' surrounding chrome.
pub fn chrome_label(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_size(px(10.))
        .font_family(FONT_MONO)
        .text_color(Theme::TEXT_FAINT)
        .child(text.into())
}
