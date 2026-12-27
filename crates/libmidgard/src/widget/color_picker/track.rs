//! What the picker draws itself: the three parts that choose a color by eye,
//! and the swatch.
//!
//! The colors in the pictures are the content, not roles. They are painted as
//! opaque cells with the color worked out here, never as a gradient or with a
//! translucent layer: a GPU eases between the stops of a gradient, and
//! renderers blend in different color spaces. A point then has just the color
//! that it chooses.

use iced::advanced::widget::{tree, Tree};
use iced::advanced::{layout, mouse, renderer, Clipboard, Layout, Renderer as _, Shell, Widget};
use iced::{touch, Background, Border, Element, Event, Fill, Length};
use iced::{Point, Rectangle, Size};
use midgard_theme::{Chrome, Color, Theme};

use super::{Act, Hsv, Part};
use crate::convert::ColorExt;
use crate::style::slider::HANDLE_SIZE;

/// The width of a painted column of a strip.
const COLUMN: f32 = 2.0;

/// The most levels of 255 by which the value of one row of cells in the area
/// differs from the next. A step this small does not show.
const STEP: f32 = 3.0;

/// The roles and shapes of the pictures.
#[derive(Debug, Clone, Copy)]
pub(super) struct Look {
    /// The two tones of the checker under a translucent color. Opaque.
    tones: [Color; 2],
    /// What the popover is filled with.
    ground: Color,
    line: Color,
    line_width: f32,
    radius: f32,
    knob: f32,
    mark: Color,
    mark_width: f32,
}

impl Look {
    pub fn new(t: &Theme, cx: Chrome) -> Self {
        let g = t.ground(cx);
        let stroke = t.geometry.stroke;
        let ground = g.surface.raised.over(g.surface.base);
        Self {
            tones: [ground, g.rule.strong.over(ground)],
            ground,
            line: g.control.border,
            line_width: stroke.control_border.max(stroke.hairline),
            radius: t.geometry.radius.tile,
            knob: t.geometry.radius.knob,
            mark: g.text.primary,
            mark_width: stroke.ring,
        }
    }

    fn outline(&self, bounds: Rectangle, radius: f32, renderer: &mut iced::Renderer) {
        let border = Border {
            color: self.line.into_iced(),
            width: self.line_width,
            radius: radius.into(),
        };
        fill(renderer, bounds, border, iced::Color::TRANSPARENT);
    }

    /// Rounds the corners of a picture: covers them with the ground.
    fn frame(&self, picture: Rectangle, renderer: &mut iced::Renderer) {
        let radius = self.radius.min(picture.height / 2.0);
        // The corner of a square sticks out of its circle by 0.41 of the radius.
        let width = (radius * 0.5).ceil();
        let cover = Border {
            color: self.ground.into_iced(),
            width,
            radius: (radius + width).into(),
        };
        fill(
            renderer,
            picture.expand(width),
            cover,
            iced::Color::TRANSPARENT,
        );
        self.outline(picture, radius, renderer);
    }

    /// The mark at the chosen place. Its two rings are the ground and its text
    /// color, so that one of them shows on any color.
    fn mark(&self, center: Point, color: Color, renderer: &mut iced::Renderer) {
        let size = f32::from(HANDLE_SIZE);
        let bounds = Rectangle::new(
            Point::new(center.x - size / 2.0, center.y - size / 2.0),
            Size::new(size, size),
        );
        let outer = self.knob.min(size / 2.0);
        let mut ring = |inset: f32, color: Color| {
            let border = Border::default().rounded((outer - inset).max(0.0));
            fill(renderer, bounds.shrink(inset), border, color.into_iced());
        };
        ring(0.0, self.mark);
        ring(self.line_width, self.ground);
        ring(self.line_width + self.mark_width, color);
    }
}

fn fill(
    renderer: &mut iced::Renderer,
    bounds: Rectangle,
    border: Border,
    background: impl Into<Background>,
) {
    renderer.fill_quad(
        renderer::Quad {
            bounds,
            border,
            ..renderer::Quad::default()
        },
        background,
    );
}

/// How far along `length` a place is. The mark stays inside the picture, so
/// the ends are half a mark in.
fn share(at: f32, length: f32) -> f32 {
    let size = f32::from(HANDLE_SIZE);
    ((at - size / 2.0) / (length - size).max(1.0)).clamp(0.0, 1.0)
}

/// The place that [`share`] gives `share` for.
fn place(share: f32, length: f32) -> f32 {
    let size = f32::from(HANDLE_SIZE);
    size / 2.0 + share * (length - size).max(0.0)
}

/// The side of a cell of an area whose side is `length`: whole points, as large
/// as [`STEP`] allows.
fn cell(length: f32) -> f32 {
    let travel = length - f32::from(HANDLE_SIZE);
    (travel * STEP / 255.0).floor().max(1.0)
}

/// One part that chooses by eye: the saturation and value area, the hue strip
/// or the alpha strip.
pub(super) struct Track {
    pub part: Part,
    pub look: Look,
    pub hsv: Hsv,
    pub alpha: u8,
    /// Space round the picture that still belongs to the part.
    pub pad: f32,
}

#[derive(Default)]
struct Dragging(bool);

impl Track {
    fn act(&self, layout: Layout<'_>, at: Point) -> Act {
        let picture = layout.bounds().shrink(self.pad);
        Act::Point(
            self.part,
            share(at.x - picture.x, picture.width),
            share(at.y - picture.y, picture.height),
        )
    }

    /// The saturation and value area: a grid of cells, each with the color
    /// that its middle chooses.
    fn area(&self, picture: Rectangle, renderer: &mut iced::Renderer) {
        let side = cell(picture.width);
        let mut y = 0.0;
        while y < picture.height {
            let v = 1.0 - share(y + side / 2.0, picture.height);
            let mut x = 0.0;
            while x < picture.width {
                let s = share(x + side / 2.0, picture.width);
                // One point into the next cells, which are drawn over it, or a
                // gap could show between them at a fractional scale.
                let bounds = Rectangle {
                    x: picture.x + x,
                    y: picture.y + y,
                    width: (side + 1.0).min(picture.width - x),
                    height: (side + 1.0).min(picture.height - y),
                };
                let color = Hsv { s, v, ..self.hsv }.color(255).into_iced();
                fill(renderer, bounds, Border::default(), color);
                x += side;
            }
            y += side;
        }
    }

    fn column(&self, picture: Rectangle, x: f32, renderer: &mut iced::Renderer) {
        let along = share(x + COLUMN / 2.0, picture.width);
        // One pixel more than the column, under the next one, or a gap could
        // show between them at a fractional scale.
        let column = Rectangle {
            x: picture.x + x,
            width: (COLUMN + 1.0).min(picture.width - x),
            ..picture
        };
        match self.part {
            // Drawn by `area`.
            Part::Shade => {}
            Part::Hue => {
                let color = pure(along).into_iced();
                fill(renderer, column, Border::default(), color);
            }
            Part::Alpha => {
                let color = self.hsv.color((along * 255.0).round() as u8);
                let height = picture.height / 2.0;
                let square = (x / height) as usize;
                for row in 0..2u8 {
                    let cell = Rectangle {
                        y: picture.y + f32::from(row) * height,
                        height,
                        ..column
                    };
                    let tone = self.look.tones[(square + usize::from(row)) % 2];
                    let color = color.over(tone).into_iced();
                    fill(renderer, cell, Border::default(), color);
                }
            }
        }
    }
}

/// The full color of a hue.
fn pure(h: f32) -> Color {
    Hsv { h, s: 1.0, v: 1.0 }.color(255)
}

impl Widget<Act, iced::Theme, iced::Renderer> for Track {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Dragging>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Dragging::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let width = limits.max().width;
        let height = match self.part {
            Part::Shade => width,
            Part::Hue | Part::Alpha => f32::from(HANDLE_SIZE) + 2.0 * self.pad,
        };
        layout::Node::new(Size::new(width, height))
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
        let dragging = tree.state.downcast_mut::<Dragging>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if let Some(at) = cursor.position_over(layout.bounds()) {
                    dragging.0 = true;
                    shell.publish(self.act(layout, at));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. })
            | Event::Touch(touch::Event::FingerMoved { .. })
                if dragging.0 =>
            {
                // A pointer that has left the popover levitates.
                if let Some(at) = cursor.land().position() {
                    shell.publish(self.act(layout, at));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) => {
                dragging.0 = false;
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let dragging = tree.state.downcast_ref::<Dragging>().0;
        if !dragging && !cursor.is_over(layout.bounds()) {
            return mouse::Interaction::default();
        }
        match self.part {
            Part::Shade => mouse::Interaction::Crosshair,
            _ if dragging => mouse::Interaction::Grabbing,
            _ => mouse::Interaction::Grab,
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let picture = layout.bounds().shrink(self.pad);
        if self.part == Part::Shade {
            self.area(picture, renderer);
        } else {
            let mut x = 0.0;
            while x < picture.width {
                self.column(picture, x, renderer);
                x += COLUMN;
            }
        }
        self.look.frame(picture, renderer);

        let Hsv { h, s, v } = self.hsv;
        let opaque = self.hsv.color(255);
        let alpha = f32::from(self.alpha) / 255.0;
        let (x, y, color) = match self.part {
            Part::Shade => (s, 1.0 - v, opaque),
            Part::Hue => (h, 0.5, pure(h)),
            Part::Alpha => (
                alpha,
                0.5,
                opaque.with_alpha(self.alpha).over(self.look.ground),
            ),
        };
        let center = Point::new(
            picture.x + place(x, picture.width),
            picture.y + place(y, picture.height),
        );
        self.look.mark(center, color, renderer);
    }
}

impl<'a> From<Track> for Element<'a, Act> {
    fn from(track: Track) -> Self {
        Element::new(track)
    }
}

/// A square of the color, over a checker of three by three where it is
/// translucent.
pub(super) struct Swatch {
    pub look: Look,
    pub color: Color,
    pub size: f32,
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Swatch {
    fn size(&self) -> Size<Length> {
        Size::new(self.size.into(), self.size.into())
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        _limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(Size::new(self.size, self.size))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let square = self.size / 3.0;
        // The corner squares have the first tone, so round corners need no more
        // than one round fill, as long as they stay inside their square.
        let radius = self.look.radius.min(square);
        let [first, second] = self.look.tones.map(|t| self.color.over(t).into_iced());
        fill(renderer, bounds, Border::default().rounded(radius), first);
        if self.color.a < 255 {
            for (x, y) in [(1.0, 0.0), (0.0, 1.0), (2.0, 1.0), (1.0, 2.0)] {
                let cell = Rectangle::new(
                    Point::new(bounds.x + x * square, bounds.y + y * square),
                    Size::new(square, square),
                );
                fill(renderer, cell, Border::default(), second);
            }
        }
        self.look.outline(bounds, radius, renderer);
    }
}
