//! [`Still`], for the disabled text fields: iced's `text_input` without
//! `on_input` still takes the focus, from a press and from the Tab key, and
//! shows no ring for it.

use iced::advanced::widget::{tree, Tree};
use iced::advanced::{layout, mouse, renderer, Layout, Widget};
use iced::{Element, Length, Rectangle, Size};

/// A widget that is only drawn.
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
}
