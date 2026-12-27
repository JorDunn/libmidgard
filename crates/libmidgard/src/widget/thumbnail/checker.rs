//! The checker behind an image with see-through parts.

use iced::advanced::widget::Tree;
use iced::advanced::{layout, mouse, renderer, Layout, Renderer as _, Widget};
use iced::{Color, Fill, Length, Point, Rectangle, Size};
use midgard_theme::{Chrome, Theme};

use super::FIT;
use crate::convert::ColorExt;

/// The most squares along a side, so that a large box stays cheap to draw.
const MOST: f32 = 32.0;

/// Every second square of a checker, where the image lies in the box. The ground
/// of the box is the other tone.
pub(super) struct Checker {
    image: Size,
    tone: Color,
    /// The least side of a square.
    side: f32,
    /// The corners of the box. iced cannot cut a square to them, so there are
    /// no squares there.
    radius: f32,
}

impl Checker {
    pub(super) fn new(t: &Theme, cx: Chrome, image: Size<u32>) -> Self {
        Self {
            image: Size::new(image.width as f32, image.height as f32),
            tone: t.ground(cx).fill.strong.into_iced(),
            side: t.sizes.pill_gap,
            radius: t.geometry.radius.tile,
        }
    }

    pub(super) fn squares(&self, bounds: Rectangle) -> impl Iterator<Item = Rectangle> {
        let size = FIT.fit(self.image, bounds.size());
        let center = bounds.center();
        let corner = Point::new(center.x - size.width / 2.0, center.y - size.height / 2.0);
        let image = Rectangle::new(corner, size);
        let side = self.side.max(size.width.max(size.height) / MOST);
        let radius = self.radius;
        let in_corner = move |square: &Rectangle| {
            let near = |start: f32, length: f32, from: f32, whole: f32| {
                start < from + radius || start + length > from + whole - radius
            };
            near(square.x, square.width, bounds.x, bounds.width)
                && near(square.y, square.height, bounds.y, bounds.height)
        };
        let count = |length: f32| (length / side).ceil() as u32;
        let (columns, rows) = (count(size.width), count(size.height));
        (0..rows)
            .flat_map(move |y| (y % 2..columns).step_by(2).map(move |x| (x, y)))
            .filter_map(move |(x, y)| {
                let at = Point::new(corner.x + x as f32 * side, corner.y + y as f32 * side);
                Rectangle::new(at, Size::new(side, side)).intersection(&image)
            })
            .filter(move |square| !in_corner(square))
    }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Checker {
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        for bounds in self.squares(layout.bounds()) {
            if bounds.intersects(viewport) {
                let quad = renderer::Quad {
                    bounds,
                    ..renderer::Quad::default()
                };
                renderer.fill_quad(quad, self.tone);
            }
        }
    }
}
