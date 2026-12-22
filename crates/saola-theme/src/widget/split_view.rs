//! The split view: [`split_view`].

use iced::advanced::mouse;
use iced::widget::pane_grid::{self, Axis, Line, Node, Pane, PaneGrid, ResizeEvent};
use iced::widget::{canvas, container, stack};
use iced::{Element, Fill, Rectangle, Renderer};
use saola_tokens::{Chrome, Theme};

use crate::style;
use crate::style::pane_grid::Divider;

/// A split view: panes side by side with a divider between them that the
/// pointer can drag.
///
/// `state` is iced's own `pane_grid::State`, which says how the panes are
/// split. `focused` is the pane with the keyboard focus; the consumer tracks
/// it. `view` builds the content of one pane.
///
/// **The divider** is a `stroke.hairline` line in `rule.hairline`, in the
/// middle of a gap `sizes.split_handle` wide. The gap is what can be grabbed.
/// It fills on hover and more strongly while it is dragged
/// ([`style::pane_grid::divider`]), and nothing moves. The panes end where the
/// gap starts, so a press on the divider never reaches a row or a scrollbar.
///
/// **The focused pane** is marked by dimming the others. `view` gets the theme
/// to build the content with: in an unfocused pane its `text.primary` is
/// `text.secondary` ([`style::pane_grid::content_theme`] lists what does not
/// dim). Use that theme and not the one from outside, or the rows of an
/// unfocused pane do not dim. Draw the keyboard cursor, a row's focus ring, in
/// the focused pane only.
///
/// **Sizes.** No pane gets narrower than `sizes.pane_min_width`. Give the
/// window a minimum width that holds the panes and their dividers: iced lets
/// the last pane run over the edge when they do not fit. iced has one minimum
/// for both directions, so panes above each other get it as their minimum
/// height. A maximized pane (`State::maximize`) fills the view and shows no
/// divider.
///
/// `on_focus` is sent on every press inside a pane, also when a row or a
/// button takes the same press. `on_resize` is sent while the divider is
/// dragged; answer it with `state.resize(event.split, event.ratio)`.
///
/// ```no_run
/// use iced::widget::{button, pane_grid};
/// use saola_theme::{style, widget, Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     Focus(pane_grid::Pane),
///     Resize(pane_grid::ResizeEvent),
///     Open,
/// }
///
/// let t = Theme::default();
/// let cx = Chrome::Window;
/// let (mut state, left) = pane_grid::State::new("Home");
/// state.split(pane_grid::Axis::Vertical, left, "Pictures");
/// let _split = widget::split_view(
///     &t,
///     cx,
///     &state,
///     left,
///     |t, _pane, folder| {
///         button(*folder)
///             .style(style::button::list_row(t, cx, false, false))
///             .on_press(Message::Open)
///     },
///     Message::Focus,
///     Message::Resize,
/// );
/// ```
pub fn split_view<'a, T, M, E>(
    t: &Theme,
    cx: Chrome,
    state: &'a pane_grid::State<T>,
    focused: Pane,
    view: impl Fn(&Theme, Pane, &'a T) -> E,
    on_focus: impl Fn(Pane) -> M + 'a,
    on_resize: impl Fn(ResizeEvent) -> M + 'a,
) -> Element<'a, M>
where
    M: 'a,
    E: Into<Element<'a, M>>,
{
    let handle = t.sizes.split_handle;
    let min_size = t.sizes.pane_min_width;
    let grid = PaneGrid::new(state, |pane, data, _| {
        let is_focused = pane == focused;
        let theme = style::pane_grid::content_theme(t, cx, is_focused);
        // Not `Content::style`: iced draws its background and border only, and
        // drops its text color.
        pane_grid::Content::new(
            container(view(&theme, pane, data))
                .width(Fill)
                .height(Fill)
                .style(style::container::pane(t, cx, is_focused)),
        )
    })
    .spacing(handle)
    .min_size(min_size)
    .on_click(on_focus)
    // The gap is the whole handle, so it needs no leeway over the panes.
    .on_resize(0, on_resize)
    .style(style::pane_grid::rest(t, cx));

    let lines = canvas(RestLines {
        layout: state.maximized().is_none().then(|| state.layout()),
        spacing: handle,
        min_size,
        line: style::pane_grid::divider(t, cx, Divider::Rest),
    })
    .width(Fill)
    .height(Fill);

    stack![lines, grid].into()
}

/// The dividers at rest, which iced's `pane_grid` does not draw. They lie
/// under the grid, so its hovered and picked fills go over them.
struct RestLines<'a> {
    /// How the panes are split; `None` while one pane is maximized.
    layout: Option<&'a Node>,
    spacing: f32,
    min_size: f32,
    line: Line,
}

impl RestLines<'_> {
    /// The line of every split in a view with `bounds`, relative to it.
    fn bounds(&self, bounds: Rectangle) -> Vec<Rectangle> {
        let Some(layout) = self.layout else {
            return Vec::new();
        };
        let width = self.line.width;
        // The middle of the gap, on the pixel where the grid centres its own
        // lines.
        let middle = |origin: f32, start: f32, gap: f32| {
            (origin + start + (gap - width) / 2.0).round() - origin
        };
        layout
            .split_regions(self.spacing, self.min_size, bounds.size())
            .into_values()
            .map(|(axis, region, ratio)| {
                let gap = axis.split_line_bounds(region, ratio, self.spacing);
                match axis {
                    Axis::Horizontal => Rectangle {
                        y: middle(bounds.y, gap.y, gap.height),
                        height: width,
                        ..gap
                    },
                    Axis::Vertical => Rectangle {
                        x: middle(bounds.x, gap.x, gap.width),
                        width,
                        ..gap
                    },
                }
            })
            .collect()
    }
}

impl<M> canvas::Program<M> for RestLines<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        for line in self.bounds(bounds) {
            frame.fill_rectangle(line.position(), line.size(), self.line.color);
        }
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::cell::RefCell;

    use iced::advanced::renderer::{self, Headless, Renderer as _};
    use iced::advanced::widget::Tree;
    use iced::advanced::{clipboard, layout, Layout, Shell};
    use iced::widget::{button, text, Space};
    use iced::{Event, Point, Size};
    use saola_tokens::Color;

    use crate::convert::ColorExt;
    use crate::style::every_theme_and_chrome;

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Msg {
        Focus(Pane),
        /// The ratio of the event.
        Resize(f32),
        Row(&'static str),
    }

    const ROOM: Size = Size::new(800.0, 300.0);

    /// Two panes side by side in the middle of [`ROOM`].
    fn two_panes() -> (pane_grid::State<&'static str>, Pane, Pane) {
        let (mut state, left) = pane_grid::State::new("left");
        let (right, _) = state
            .split(Axis::Vertical, left, "right")
            .expect("the first pane splits");
        (state, left, right)
    }

    /// A laid-out split view over the software renderer. Every pane is one
    /// button that fills it.
    struct Split<'a> {
        element: Element<'a, Msg>,
        tree: Tree,
        node: layout::Node,
        renderer: Renderer,
    }

    impl<'a> Split<'a> {
        fn new(
            t: &Theme,
            cx: Chrome,
            state: &'a pane_grid::State<&'static str>,
            focused: Pane,
        ) -> Self {
            Self::showing(t, cx, state, focused, |_, _, name| {
                button(Space::new().width(Fill).height(Fill))
                    .style(|_, _| button::Style::default())
                    .on_press(Msg::Row(name))
            })
        }

        fn showing<E: Into<Element<'a, Msg>>>(
            t: &Theme,
            cx: Chrome,
            state: &'a pane_grid::State<&'static str>,
            focused: Pane,
            view: impl Fn(&Theme, Pane, &'a &'static str) -> E,
        ) -> Self {
            let renderer = iced::futures::executor::block_on(<Renderer as Headless>::new(
                iced::Font::DEFAULT,
                iced::Pixels(16.0),
                Some("tiny-skia"),
            ))
            .expect("the software renderer needs no display");
            let mut element = split_view(t, cx, state, focused, view, Msg::Focus, |event| {
                Msg::Resize(event.ratio)
            });
            let mut tree = Tree::new(element.as_widget());
            let limits = layout::Limits::new(Size::ZERO, ROOM);
            let node = element
                .as_widget_mut()
                .layout(&mut tree, &renderer, &limits);
            Self {
                element,
                tree,
                node,
                renderer,
            }
        }

        fn send(&mut self, event: mouse::Event, at: Point) -> Vec<Msg> {
            let mut messages = Vec::new();
            self.element.as_widget_mut().update(
                &mut self.tree,
                &Event::Mouse(event),
                Layout::new(&self.node),
                mouse::Cursor::Available(at),
                &self.renderer,
                &mut clipboard::Null,
                &mut Shell::new(&mut messages),
                &Rectangle::with_size(ROOM),
            );
            messages
        }

        fn press(&mut self, at: Point) -> Vec<Msg> {
            self.send(mouse::Event::ButtonPressed(mouse::Button::Left), at)
        }

        fn release(&mut self, at: Point) -> Vec<Msg> {
            self.send(mouse::Event::ButtonReleased(mouse::Button::Left), at)
        }

        /// The row of pixels halfway down, on `ground`.
        fn scan(&mut self, ground: Color, cursor: Option<Point>) -> Vec<[u8; 4]> {
            // Or the frame before shows through.
            self.renderer.reset(Rectangle::with_size(ROOM));
            self.element.as_widget().draw(
                &self.tree,
                &mut self.renderer,
                &iced::Theme::Dark,
                &renderer::Style {
                    text_color: iced::Color::WHITE,
                },
                Layout::new(&self.node),
                cursor.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available),
                &Rectangle::with_size(ROOM),
            );
            let size = Size::new(ROOM.width as u32, ROOM.height as u32);
            let shot = self.renderer.screenshot(size, 1.0, ground.into_iced());
            let start = (ROOM.height as usize / 2) * ROOM.width as usize * 4;
            shot[start..start + ROOM.width as usize * 4]
                .as_chunks()
                .0
                .to_vec()
        }
    }

    fn close_to(pixel: [u8; 4], color: Color) -> bool {
        [color.r, color.g, color.b]
            .iter()
            .zip(pixel)
            .all(|(want, got)| want.abs_diff(got) <= 2)
    }

    fn at(x: f32) -> Point {
        Point::new(x, ROOM.height / 2.0)
    }

    /// The first and last column of the gap: 4 px each side of the middle.
    const GAP: std::ops::RangeInclusive<usize> = 396..=403;

    #[test]
    fn the_divider_is_a_line_at_rest_and_a_filled_handle_under_the_pointer() {
        let (state, left, _) = two_panes();
        for (t, cx) in every_theme_and_chrome() {
            let name = format!("{} {:?} {cx:?}", t.name, t.mode);
            let g = t.ground(cx);
            let base = g.surface.base;
            let line = g.rule.hairline.over(base);
            let mut split = Split::new(&t, cx, &state, left);

            let rest = split.scan(base, None);
            let lines: Vec<usize> = (0..rest.len())
                .filter(|x| !close_to(rest[*x], base))
                .collect();
            assert_eq!(lines, [400], "{name}");
            assert!(close_to(rest[400], line), "{name}: {:?}", rest[400]);

            let mut drawn = vec![(split.scan(base, Some(at(398.0))), g.fill.default)];
            split.press(at(398.0));
            // The fill stays while the pointer is away from the handle.
            drawn.push((split.scan(base, Some(at(300.0))), g.fill.strong));
            for (scan, fill) in drawn {
                for (x, pixel) in scan.into_iter().enumerate() {
                    let want = match x {
                        400 => fill.over(line),
                        x if GAP.contains(&x) => fill.over(base),
                        _ => base,
                    };
                    assert!(
                        close_to(pixel, want),
                        "{name} at {x}: {pixel:?}, not {want:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_whole_gap_drags_and_the_panes_beside_it_do_not() {
        let t = Theme::default();
        let (state, left, right) = two_panes();
        for x in [396.5, 400.0, 403.5] {
            let mut split = Split::new(&t, Chrome::Window, &state, left);
            assert_eq!(split.press(at(x)), [], "{x}");
            let got = split.send(
                mouse::Event::CursorMoved {
                    position: at(500.0),
                },
                at(500.0),
            );
            assert_eq!(got, [Msg::Resize(0.625)], "{x}");
            assert_eq!(split.release(at(500.0)), []);
        }
        for (x, pane, name) in [(395.5, left, "left"), (404.5, right, "right")] {
            let mut split = Split::new(&t, Chrome::Window, &state, left);
            let mut got = split.press(at(x));
            got.extend(split.release(at(x)));
            assert_eq!(got, [Msg::Focus(pane), Msg::Row(name)], "{x}");
        }
    }

    #[test]
    fn no_pane_gets_narrower_than_the_minimum() {
        let (t, cx) = (Theme::default(), Chrome::Window);
        let base = t.ground(cx).surface.base;
        let (min, handle) = (t.sizes.pane_min_width, t.sizes.split_handle);
        for (ratio, middle) in [
            (0.0, min + handle / 2.0),
            (1.0, ROOM.width - min - handle / 2.0),
        ] {
            let (mut state, left, _) = two_panes();
            let split = *state.layout().splits().next().expect("one split");
            state.resize(split, ratio);
            let mut view = Split::new(&t, cx, &state, left);
            // stack > grid > panes
            let panes = view.node.children()[1].children();
            let narrowest = panes
                .iter()
                .map(|p| p.size().width)
                .fold(ROOM.width, f32::min);
            assert_eq!(narrowest, min, "{ratio}");
            let scan = view.scan(base, None);
            let line = scan.iter().position(|p| !close_to(*p, base));
            assert_eq!(line, Some(middle as usize), "{ratio}");
        }
    }

    #[test]
    fn a_maximized_pane_has_no_divider() {
        let (t, cx) = (Theme::default(), Chrome::Window);
        let base = t.ground(cx).surface.base;
        let (mut state, left, _) = two_panes();
        state.maximize(left);
        let scan = Split::new(&t, cx, &state, left).scan(base, None);
        assert!(scan.into_iter().all(|p| close_to(p, base)));
    }

    #[test]
    fn panes_above_each_other_get_a_horizontal_divider() {
        let (t, cx) = (Theme::default(), Chrome::Window);
        let base = t.ground(cx).surface.base;
        let line = t.ground(cx).rule.hairline.over(base);
        // Two panes of 240 and the handle need 488 px of height, so the
        // minimum holds the first pane at 300 - 240 - 8 = 52 px.
        let (mut state, top) = pane_grid::State::new("top");
        state.split(Axis::Horizontal, top, "bottom");
        let mut split = Split::new(&t, cx, &state, top);
        split.scan(base, None);
        let size = Size::new(ROOM.width as u32, ROOM.height as u32);
        let shot = split.renderer.screenshot(size, 1.0, base.into_iced());
        let rows: Vec<usize> = (0..ROOM.height as usize)
            .filter(|y| {
                let i = (y * ROOM.width as usize + 100) * 4;
                close_to([shot[i], shot[i + 1], shot[i + 2], shot[i + 3]], line)
            })
            .collect();
        assert_eq!(rows, [56]);
    }

    #[test]
    fn view_gets_the_dimmed_theme_in_every_pane_but_the_focused_one() {
        let (state, left, right) = two_panes();
        for (t, cx) in every_theme_and_chrome() {
            let text = &t.ground(cx).text;
            for focused in [left, right] {
                let seen = RefCell::new(Vec::new());
                let _element: Element<'_, Msg> = split_view(
                    &t,
                    cx,
                    &state,
                    focused,
                    |theme, pane, _| {
                        seen.borrow_mut()
                            .push((pane, theme.ground(cx).text.primary));
                        Space::new()
                    },
                    Msg::Focus,
                    |event| Msg::Resize(event.ratio),
                );
                let seen = seen.into_inner();
                assert_eq!(seen.len(), 2);
                for (pane, primary) in seen {
                    let want = if pane == focused {
                        text.primary
                    } else {
                        text.secondary
                    };
                    assert_eq!(primary, want);
                }
            }
        }
    }

    /// The other half of the dimming: text that sets no color.
    #[test]
    fn text_without_a_color_dims_too() {
        let (state, left, right) = two_panes();
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            let base = g.surface.base;
            let primary = g.text.primary.over(base);
            let secondary = g.text.secondary.over(base);
            for (focused, tiers) in [(left, [primary, secondary]), (right, [secondary, primary])] {
                // A letter with stems wide enough to hold the full color.
                let mut split = Split::showing(&t, cx, &state, focused, |_, _, _| {
                    text("H").size(300).font(iced::Font::with_name("Fira Sans"))
                });
                let scan = split.scan(base, None);
                for (half, tier) in [&scan[..396], &scan[404..]].into_iter().zip(tiers) {
                    let other = if tier == primary { secondary } else { primary };
                    let at = format!("{} {:?} {cx:?}", t.name, t.mode);
                    let wide = |c| half.iter().filter(|p| close_to(**p, c)).count();
                    assert!(wide(tier) > 20, "{at}: {}", wide(tier));
                    assert!(wide(other) <= 4, "{at}: {}", wide(other));
                }
            }
        }
    }
}
