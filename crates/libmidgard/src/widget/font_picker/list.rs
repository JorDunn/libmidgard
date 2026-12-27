//! The rows of a [`font_picker`](super::font_picker). One widget draws them
//! all, and shapes the names in view only: a system can have a thousand
//! families.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use iced::advanced::svg::{Renderer as _, Svg};
use iced::advanced::text::Renderer as _;
use iced::advanced::widget::operation::scrollable::AbsoluteOffset;
use iced::advanced::widget::operation::Scrollable;
use iced::advanced::widget::{tree, Id, Operation, Tree};
use iced::advanced::{
    layout, mouse, renderer, text, Clipboard, Layout, Renderer as _, Shell, Widget,
};
use iced::widget::button;
use iced::{touch, Element, Event, Fill, Length, Point, Rectangle, Shrink, Size, Vector};
use midgard_theme::{Chrome, Theme, TypeRole, PADDINGS};

use super::Act;
use crate::convert::font;
use crate::fonts::FontFamilies;
use crate::icon::{picture, Icon};
use crate::style;
use crate::widget::focus::step;
use crate::widget::tab_bar::{one_line, TitleState};

type Name = TitleState<<iced::Renderer as text::Renderer>::Paragraph>;

pub(super) struct List {
    families: FontFamilies,
    matches: Rc<[usize]>,
    /// The highlighted match.
    cursor: Option<usize>,
    /// The family that the app uses, by its place in `families`.
    current: Option<usize>,
    font: iced::Font,
    size: f32,
    row: f32,
    /// At both ends of a row.
    pad: f32,
    gap: f32,
    glyph: f32,
    /// How far a finger can move in a tap.
    tolerance: f32,
    rest: Look,
    highlighted: Look,
}

/// A row, and the check mark of the current family in it.
struct Look {
    row: button::Style,
    check: Svg,
}

/// The names that were in view in the last frame, by their row, and the press.
#[derive(Default)]
pub(super) struct State {
    pub(super) names: RefCell<BTreeMap<usize, Name>>,
    pressed: Option<Press>,
}

struct Press {
    row: usize,
    /// Where a finger went down in the window, if it was a finger.
    finger: Option<(touch::Finger, Point)>,
}

impl List {
    pub(super) fn new(
        t: &Theme,
        cx: Chrome,
        families: FontFamilies,
        matches: Rc<[usize]>,
        cursor: Option<usize>,
        current: Option<usize>,
    ) -> Self {
        let look = |highlighted: bool| {
            let style = style::button::list_row(t, cx, highlighted, false);
            // Only the look of the button matters here, not iced's theme.
            let row = style(&iced::Theme::Dark, button::Status::Active);
            let check = picture(t, Icon::Check, row.text_color);
            Look { row, check }
        };
        Self {
            families,
            matches,
            cursor,
            current,
            font: font(t, TypeRole::Body),
            size: t.typography.role(TypeRole::Body).size,
            row: t.sizes.list_row_touch,
            pad: PADDINGS.strip[1],
            gap: t.sizes.pill_gap,
            glyph: t.sizes.icon_row,
            tolerance: t.sizes.tap_tolerance,
            rest: look(false),
            highlighted: look(true),
        }
    }

    /// The row at `cursor`.
    fn row_at(&self, layout: Layout<'_>, cursor: mouse::Cursor) -> Option<usize> {
        let at = cursor.position_in(layout.bounds())?;
        let row = (at.y / self.row) as usize;
        (row < self.matches.len()).then_some(row)
    }

    /// The rows that `viewport` shows, in part or in whole.
    fn in_view(&self, layout: Layout<'_>, viewport: &Rectangle) -> Range<usize> {
        let Some(seen) = layout.bounds().intersection(viewport) else {
            return 0..0;
        };
        let top = seen.y - layout.bounds().y;
        let first = (top / self.row) as usize;
        let end = ((top + seen.height) / self.row).ceil() as usize;
        first..end.min(self.matches.len())
    }
}

impl Widget<Act, iced::Theme, iced::Renderer> for List {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Fill, Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let height = self.matches.len() as f32 * self.row;
        layout::Node::new(Size::new(limits.max().width, height))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Act>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let row = self.row_at(layout, cursor);
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(row) = row.filter(|row| self.cursor != Some(*row)) {
                    shell.publish(Act::Point(row));
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.pressed = row.map(|row| Press { row, finger: None });
                if row.is_some() {
                    shell.capture_event();
                }
            }
            // Not captured, so that the finger can also scroll the list.
            Event::Touch(touch::Event::FingerPressed { id, position }) => {
                state.pressed = row.map(|row| Press {
                    row,
                    finger: Some((*id, *position)),
                });
            }
            Event::Touch(touch::Event::FingerMoved { id, position }) => {
                let scrolls = state.pressed.as_ref().is_some_and(|press| {
                    press.finger.is_some_and(|(finger, start)| {
                        finger == *id && start.distance(*position) > self.tolerance
                    })
                });
                if scrolls {
                    state.pressed = None;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                if let Some(press) = state.pressed.take() {
                    if row == Some(press.row) {
                        shell.publish(Act::Choose(press.row));
                        shell.capture_event();
                    }
                }
            }
            Event::Touch(touch::Event::FingerLost { .. }) => state.pressed = None,
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if self.row_at(layout, cursor).is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let in_view = self.in_view(layout, viewport);
        let mut names = tree.state.downcast_ref::<State>().names.borrow_mut();
        names.retain(|row, _| in_view.contains(row));
        for row in in_view {
            let family = self.matches[row];
            let look = if self.cursor == Some(row) {
                &self.highlighted
            } else {
                &self.rest
            };
            let place = Rectangle {
                y: bounds.y + row as f32 * self.row,
                height: self.row,
                ..bounds
            };
            if let Some(fill) = look.row.background {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: place,
                        border: look.row.border,
                        ..renderer::Quad::default()
                    },
                    fill,
                );
            }

            let mut end = place.x + place.width - self.pad;
            if self.current == Some(family) {
                end -= self.glyph;
                let square = Size::new(self.glyph, self.glyph);
                let corner = Point::new(end, place.center_y() - self.glyph / 2.0);
                let mark = Rectangle::new(corner, square);
                renderer.draw_svg(look.check.clone(), mark, mark);
                end -= self.gap;
            }

            let start = place.x + self.pad;
            let room = (end - start).max(0.0);
            let name = names.entry(row).or_default();
            let text = one_line(self.families.name(family).into());
            let size = name.fit(&text, self.font, self.size, 0.0, room);
            let at = Point::new(start, place.y + (self.row - size.height) / 2.0);
            let clip = Rectangle {
                x: start,
                width: room,
                ..place
            };
            if let Some(clip) = clip.intersection(viewport) {
                renderer.fill_paragraph(name.shown().raw(), at, look.row.text_color, clip);
            }
        }
    }
}

/// Scrolls the rows to the highlighted one when it moves, or when the height of
/// the list changes. A widget cannot scroll the scrollable that it is in, so
/// this one is round it.
pub(super) struct Follow {
    pub(super) page: Element<'static, Act>,
    pub(super) row: usize,
    pub(super) row_height: f32,
    /// Another number means that the highlight moved.
    pub(super) moves: u64,
}

/// What [`Follow`] has scrolled for.
#[derive(Default)]
struct Done {
    moves: u64,
    height: f32,
}

impl Widget<Act, iced::Theme, iced::Renderer> for Follow {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Done>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Done::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.page)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.page));
    }

    fn size(&self) -> Size<Length> {
        self.page.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let page = &mut tree.children[0];
        let node = self.page.as_widget_mut().layout(page, renderer, limits);
        let done = tree.state.downcast_mut::<Done>();
        let height = node.size().height;
        if done.moves != self.moves || done.height != height {
            *done = Done {
                moves: self.moves,
                height,
            };
            let mut show = ShowRow {
                top: self.row as f32 * self.row_height,
                height: self.row_height,
            };
            let layout = Layout::new(&node);
            self.page
                .as_widget_mut()
                .operate(page, layout, renderer, &mut show);
        }
        node
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let page = &mut tree.children[0];
        self.page
            .as_widget_mut()
            .operate(page, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Act>,
        viewport: &Rectangle,
    ) {
        let page = &mut tree.children[0];
        self.page.as_widget_mut().update(
            page, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let page = &tree.children[0];
        self.page
            .as_widget()
            .mouse_interaction(page, layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let page = &tree.children[0];
        self.page
            .as_widget()
            .draw(page, renderer, theme, style, layout, cursor, viewport);
    }
}

/// Scrolls just far enough to show a row.
struct ShowRow {
    top: f32,
    height: f32,
}

impl Operation for ShowRow {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        let row = Rectangle {
            y: bounds.y + self.top - translation.y,
            height: self.height,
            ..bounds
        };
        let y = step(bounds, row);
        if y != 0.0 {
            state.scroll_by(AbsoluteOffset { x: 0.0, y }, bounds, content_bounds);
        }
    }
}
