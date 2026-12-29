//! The part of a directory view that scrolls: the built items, each in its
//! place, in a space that is as high as all of them.

use std::collections::HashMap;

use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{layout, mouse, renderer, Clipboard, Layout, Shell, Widget};
use iced::{Element, Event, Length, Rectangle, Size};

use super::geometry::Geometry;

/// A run of items, the first of them at `first`.
pub(super) struct Items<'a, M> {
    pub(super) geometry: Geometry,
    /// The room for all the items, built or not.
    pub(super) size: Size,
    pub(super) first: usize,
    /// Each item with a key. The state of an item, such as a button that is
    /// held down, goes with its key when the run or the order changes.
    pub(super) built: Vec<(u64, Element<'a, M>)>,
}

/// The keys of the trees.
#[derive(Default)]
struct Keys(Vec<u64>);

impl<M> Items<'_, M> {
    fn keys(&self) -> Vec<u64> {
        self.built.iter().map(|(key, _)| *key).collect()
    }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Items<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Keys>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Keys(self.keys()))
    }

    fn children(&self) -> Vec<Tree> {
        self.built.iter().map(|(_, item)| Tree::new(item)).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let keys = std::mem::replace(tree.state.downcast_mut(), Keys(self.keys()));
        let old = std::mem::take(&mut tree.children);
        let mut old: HashMap<u64, Tree> = keys.0.into_iter().zip(old).collect();
        tree.children = (self.built.iter())
            .map(|(key, item)| match old.remove(key) {
                Some(mut tree) => {
                    tree.diff(item);
                    tree
                }
                None => Tree::new(item),
            })
            .collect();
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.size.width.into(), self.size.height.into())
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        _limits: &layout::Limits,
    ) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, self.geometry.item);
        let items = (self.built.iter_mut().zip(&mut tree.children))
            .zip(self.first..)
            .map(|(((_, item), tree), place)| {
                item.as_widget_mut()
                    .layout(tree, renderer, &limits)
                    .move_to(self.geometry.corner(place))
            })
            .collect();
        layout::Node::with_children(self.size, items)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |operation| {
            for (((_, item), tree), layout) in (self.built.iter_mut())
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                item.as_widget_mut()
                    .operate(tree, layout, renderer, operation);
            }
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
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        for (((_, item), tree), layout) in (self.built.iter_mut())
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            item.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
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
        (self.built.iter().zip(&tree.children))
            .zip(layout.children())
            .map(|(((_, item), tree), layout)| {
                item.as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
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
        for (((_, item), tree), layout) in (self.built.iter())
            .zip(&tree.children)
            .zip(layout.children())
        {
            if layout.bounds().intersects(viewport) {
                item.as_widget()
                    .draw(tree, renderer, theme, style, layout, cursor, viewport);
            }
        }
    }
}
