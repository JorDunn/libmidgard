//! What a [`search_field`](super::search_field) does when its clear button is
//! pressed: the focus goes to the field. The button goes away with the press,
//! and a view function can return no `Task`, so a widget does it.

use std::cell::Cell;

use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::{tree, Id, Operation, Tree};
use iced::advanced::{layout, mouse, renderer, Clipboard, Layout, Shell, Widget};
use iced::keyboard::{self, key::Named, Key};
use iced::{Element, Event, Length, Rectangle, Size};

#[cfg(test)]
mod tests;

/// `layers` with the field as their first focusable widget. A `None` from them
/// is a press of the clear button: it sends `on_clear` and focuses the field.
pub(super) fn clearable<'a, M: Clone + 'a>(
    layers: impl Into<Element<'a, Option<M>>>,
    on_clear: Option<M>,
) -> Element<'a, M> {
    Element::new(Clearable {
        layers: layers.into(),
        on_clear,
    })
}

struct Clearable<'a, M> {
    layers: Element<'a, Option<M>>,
    on_clear: Option<M>,
}

/// The key that pressed the clear button and is still down. Its repeats must
/// not reach the field, or a held Space would type in it.
#[derive(Default)]
struct Held(Option<Named>);

/// Focuses the first focusable widget, and takes the focus from the others.
#[derive(Default)]
struct FocusFirst {
    done: bool,
}

impl Operation for FocusFirst {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if std::mem::replace(&mut self.done, true) {
            state.unfocus();
        } else {
            state.focus();
        }
    }
}

impl<M: Clone> Widget<M, iced::Theme, iced::Renderer> for Clearable<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Held>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Held::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.layers)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.layers));
    }

    fn size(&self) -> Size<Length> {
        self.layers.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.layers
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.layers
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let held = tree.state.downcast_mut::<Held>();
        let mut pressed = None;
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(key),
                repeat,
                ..
            }) => {
                if *repeat && held.0 == Some(*key) {
                    shell.capture_event();
                    return;
                }
                held.0 = None;
                pressed = Some(*key);
            }
            Event::Keyboard(keyboard::Event::KeyReleased {
                key: Key::Named(key),
                ..
            }) if held.0 == Some(*key) => held.0 = None,
            _ => {}
        }

        let mut messages = Vec::new();
        let mut layers = Shell::new(&mut messages);
        self.layers.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            &mut layers,
            viewport,
        );
        let cleared = Cell::new(false);
        let on_clear = &self.on_clear;
        shell.merge(layers, |message| {
            message.unwrap_or_else(|| {
                cleared.set(true);
                on_clear
                    .clone()
                    .expect("only the clear button says nothing")
            })
        });
        if cleared.get() {
            self.layers.as_widget_mut().operate(
                &mut tree.children[0],
                layout,
                renderer,
                &mut FocusFirst::default(),
            );
            tree.state.downcast_mut::<Held>().0 = pressed;
            shell.request_redraw();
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
        self.layers.as_widget().mouse_interaction(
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
        self.layers.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}
