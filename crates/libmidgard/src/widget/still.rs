//! [`Still`], for the disabled text fields: iced's `text_input` without
//! `on_input` still takes the focus, from a press and from the Tab key, and
//! shows no ring for it.

#[cfg(test)]
mod tests;

use iced::advanced::widget::{tree, Tree};
use iced::advanced::{layout, mouse, renderer, Clipboard, Layout, Shell, Widget};
use iced::{touch, Element, Event, Length, Rectangle, Size};

/// A widget that is only drawn: what it holds gets no events and no operations.
///
/// It captures a press on it, so that a `stack!` does not hand the press to
/// the layer under it. Releases, the wheel and the pointer's moves go on.
///
/// Its tree is not that of the field, so a field that had the focus when it
/// became disabled has lost it when it is enabled again.
pub(super) struct Still<'a, M>(pub(super) Element<'a, M>);

struct StillTag;

impl<M> Widget<M, iced::Theme, iced::Renderer> for Still<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<StillTag>()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.0)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.0));
    }

    fn size(&self) -> Size<Length> {
        self.0.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.0
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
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
        self.0.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        // The presses that a layer can listen to. Not a `mouse_interaction`
        // instead: iced_layershell shows `Idle` as the busy cursor.
        let press = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left | mouse::Button::Right | mouse::Button::Middle
            )) | Event::Touch(touch::Event::FingerPressed { .. })
        );
        if press && cursor.is_over(layout.bounds()) {
            shell.capture_event();
        }
    }
}
