//! [`AtLeast`], for [`footer_strip`](super::footer_strip): iced's container has
//! a height, but no least height.

use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{layout, mouse, overlay, renderer, Clipboard, Layout, Shell, Widget};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector};

/// A widget of `height`, with its content in the middle, that is taller when
/// the content is.
///
/// Taller content has `gap` above and below it. Content that fills the height
/// gets `height`, and does not make the widget taller.
pub(super) struct AtLeast<'a, M> {
    pub content: Element<'a, M>,
    pub height: f32,
    pub gap: f32,
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for AtLeast<'_, M> {
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.content.as_widget().size().width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let fills = self.content.as_widget().size().height.fill_factor() != 0;
        let most = if fills {
            limits.max().height.min(self.height)
        } else {
            (limits.max().height - 2.0 * self.gap).max(self.height)
        };
        let inner =
            layout::Limits::with_compression(Size::ZERO, Size::new(limits.max().width, most), {
                let outer = limits.compression();
                Size::new(outer.width, !fills)
            });
        let node = self.content.as_widget_mut().layout(tree, renderer, &inner);
        let content = node.size();
        let height = if content.height > self.height {
            content.height + 2.0 * self.gap
        } else {
            self.height
        };
        let height = height.min(limits.max().height);
        let y = ((height - content.height) / 2.0).max(0.0);
        layout::Node::with_children(
            Size::new(content.width, height),
            vec![node.move_to(Point::new(0.0, y))],
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout.child(0), renderer, operation);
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
        self.content.as_widget_mut().update(
            tree,
            event,
            layout.child(0),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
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
        self.content.as_widget().mouse_interaction(
            tree,
            layout.child(0),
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
        self.content.as_widget().draw(
            tree,
            renderer,
            theme,
            style,
            layout.child(0),
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout.child(0), renderer, viewport, translation)
    }
}
