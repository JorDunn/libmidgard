//! The frame of the menu of a [`pick_list`](super::pick_list): the stop that
//! holds the focus while the menu is open, its ring, and the scrolling to the
//! highlighted row.

use std::cell::Cell;
use std::rc::Rc;

use iced::advanced::widget::operation::scrollable::AbsoluteOffset;
use iced::advanced::widget::operation::{Focusable, Scrollable};
use iced::advanced::widget::{tree, Id, Operation, Tree};
use iced::advanced::{layout, mouse, renderer, Clipboard, Layout, Renderer as _, Shell, Widget};
use iced::{window, Border, Element, Event, Length, Rectangle, Size, Vector};

use super::Act;
use crate::widget::focus::step;

pub(super) struct Frame {
    pub(super) menu: Element<'static, Act>,
    pub(super) ring: Border,
    /// How many rows there are.
    pub(super) rows: usize,
    /// The highlighted row.
    pub(super) row: Option<usize>,
    pub(super) row_height: f32,
    /// Another number means that the highlight moved.
    pub(super) moves: u64,
    /// Set to whether all of the highlighted row is in view.
    pub(super) seen: Rc<Cell<bool>>,
}

#[derive(Default)]
struct State {
    focused: bool,
    /// The move and the height of the menu that it has scrolled for.
    done: (u64, f32),
}

impl Focusable for State {
    fn is_focused(&self) -> bool {
        self.focused
    }

    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Frame {
    /// The part of the menu that the rows scroll in, and how far they are
    /// scrolled.
    fn rows_view(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        scroll_to: Option<usize>,
    ) -> Option<(Rectangle, f32)> {
        let mut view = View {
            to: scroll_to.map(|row| (row as f32 * self.row_height, self.row_height)),
            seen: None,
        };
        self.menu
            .as_widget_mut()
            .operate(tree, layout, renderer, &mut view);
        view.seen
    }
}

/// Looks at the scrollable of the rows, after it has scrolled just far enough
/// to show the row at `to`, its top and height.
struct View {
    to: Option<(f32, f32)>,
    seen: Option<(Rectangle, f32)>,
}

/// The row at `top`, as it shows in `view`.
fn placed(view: Rectangle, scrolled: f32, top: f32, height: f32) -> Rectangle {
    Rectangle {
        y: view.y + top - scrolled,
        height,
        ..view
    }
}

impl Operation for View {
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
        if let Some((top, height)) = self.to {
            let y = step(bounds, placed(bounds, translation.y, top, height));
            if y != 0.0 {
                state.scroll_by(AbsoluteOffset { x: 0.0, y }, bounds, content_bounds);
            }
        }
        self.seen = Some((bounds, translation.y));
    }
}

impl Widget<Act, iced::Theme, iced::Renderer> for Frame {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.menu)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.menu));
    }

    fn size(&self) -> Size<Length> {
        self.menu.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let node = self
            .menu
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let state = tree.state.downcast_mut::<State>();
        let now = (self.moves, node.size().height);
        if state.done != now {
            state.done = now;
            let (child, row) = (&mut tree.children[0], self.row);
            self.rows_view(child, Layout::new(&node), renderer, row);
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
        operation.focusable(None, layout.bounds(), tree.state.downcast_mut::<State>());
        operation.traverse(&mut |operation| {
            self.menu
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, operation);
        });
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
        let menu = &mut tree.children[0];
        self.menu.as_widget_mut().update(
            menu, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        match event {
            // Only a pointer that moves takes the highlight: the rows also move
            // under one that rests, when the keyboard scrolls them.
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some((view, scrolled)) = self.rows_view(menu, layout, renderer, None) {
                    if let Some(at) = cursor.position_over(view) {
                        let row = ((at.y - view.y + scrolled) / self.row_height) as usize;
                        if row < self.rows {
                            shell.publish(Act::Point(row));
                        }
                    }
                }
            }
            // The wheel and the scrollbar move the rows; a frame follows each
            // move.
            Event::Window(window::Event::RedrawRequested(_)) => {
                if let Some(row) = self.row {
                    if let Some((view, scrolled)) = self.rows_view(menu, layout, renderer, None) {
                        let top = row as f32 * self.row_height;
                        let row = placed(view, scrolled, top, self.row_height);
                        self.seen.set(step(view, row) == 0.0);
                    }
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.menu.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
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
        let menu = &tree.children[0];
        self.menu
            .as_widget()
            .draw(menu, renderer, theme, style, layout, cursor, viewport);
        if tree.state.downcast_ref::<State>().focused {
            // A layer of its own, or the rows could cover the ring.
            renderer.with_layer(layout.bounds(), |renderer| {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: layout.bounds(),
                        border: self.ring,
                        ..renderer::Quad::default()
                    },
                    iced::Color::TRANSPARENT,
                );
            });
        }
    }
}
