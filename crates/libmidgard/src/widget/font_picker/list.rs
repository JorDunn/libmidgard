//! The rows of a [`font_picker`](super::font_picker). One widget draws them
//! all, and shapes the names in view only: a system can have a thousand
//! families.

use std::cell::{Cell, RefCell};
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
    seen: Rc<Cell<Option<Seen>>>,
    rest: Look,
    highlighted: Look,
}

/// How much of the highlighted row a frame showed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Seen {
    Whole,
    /// At least half of it, so its name can be read.
    Part,
    Hidden,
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
    /// The matches that it was one of. With others, the row holds another
    /// family.
    matches: Rc<[usize]>,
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
        seen: Rc<Cell<Option<Seen>>>,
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
            seen,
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
        let press = |finger| {
            row.map(|row| Press {
                row,
                matches: self.matches.clone(),
                finger,
            })
        };
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(row) = row.filter(|row| self.cursor != Some(*row)) {
                    shell.publish(Act::Point(row));
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.pressed = press(None);
                if row.is_some() {
                    shell.capture_event();
                }
            }
            // Not captured, so that the finger can also scroll the list.
            Event::Touch(touch::Event::FingerPressed { id, position }) => {
                state.pressed = press(Some((*id, *position)));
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
                let finger = match event {
                    Event::Touch(touch::Event::FingerLifted { id, .. }) => Some(*id),
                    _ => None,
                };
                let ends = |press: &mut Press| press.finger.map(|(id, _)| id) == finger;
                if let Some(press) = state.pressed.take_if(ends) {
                    if row == Some(press.row) && Rc::ptr_eq(&press.matches, &self.matches) {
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
            if self.cursor == Some(row) {
                let shown = place.intersection(viewport).map_or(0.0, |seen| seen.height);
                self.seen.set(Some(if shown >= self.row - 0.5 {
                    Seen::Whole
                } else if shown >= self.row / 2.0 {
                    Seen::Part
                } else {
                    Seen::Hidden
                }));
            }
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
/// the popover changes. A widget cannot scroll the scrollable that it is in, so
/// this one is round it.
pub(super) struct Follow {
    pub(super) popover: Element<'static, Act>,
    pub(super) row: usize,
    pub(super) row_height: f32,
    /// Another number means that the highlight moved.
    pub(super) moves: u64,
    /// Where the popover is too low for the search field and a row, show the
    /// row.
    pub(super) to_rows: bool,
    pub(super) seen: Rc<Cell<Option<Seen>>>,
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
        vec![Tree::new(&self.popover)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.popover));
    }

    fn size(&self) -> Size<Length> {
        self.popover.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let popover = &mut tree.children[0];
        let node = self
            .popover
            .as_widget_mut()
            .layout(popover, renderer, limits);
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
                to_rows: self.to_rows,
                inside: false,
            };
            let layout = Layout::new(&node);
            self.popover
                .as_widget_mut()
                .operate(popover, layout, renderer, &mut show);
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
        let popover = &mut tree.children[0];
        self.popover
            .as_widget_mut()
            .operate(popover, layout, renderer, operation);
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
        let popover = &mut tree.children[0];
        self.popover.as_widget_mut().update(
            popover, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        let popover = &tree.children[0];
        self.popover
            .as_widget()
            .mouse_interaction(popover, layout, cursor, viewport, renderer)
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
        // The list says more, if it is drawn at all.
        self.seen.set(Some(Seen::Hidden));
        let popover = &tree.children[0];
        self.popover
            .as_widget()
            .draw(popover, renderer, theme, style, layout, cursor, viewport);
    }
}

/// Scrolls the popover to its field or its rows, and the rows in it just far
/// enough to show one.
struct ShowRow {
    top: f32,
    height: f32,
    to_rows: bool,
    /// The scrollable of the popover has been there; the next is of the rows.
    inside: bool,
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
        if !std::mem::replace(&mut self.inside, true) {
            // To one end or the other.
            let all = content_bounds.height;
            let y = if self.to_rows { all } else { -all };
            state.scroll_by(AbsoluteOffset { x: 0.0, y }, bounds, content_bounds);
            return;
        }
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
