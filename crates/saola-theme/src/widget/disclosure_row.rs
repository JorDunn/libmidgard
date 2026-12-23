//! The disclosure (tree) row.

use iced::widget::button::{Status, Style};
use iced::widget::{button, container, Row, Space};
use iced::{Center, Element, Fill, Padding};
use saola_tokens::{Chrome, Color, Theme, PADDINGS};

use crate::convert::ColorExt;
use crate::icon::{icon, Icon};
use crate::style;
use crate::style::button::{self as button_style, SelectedLook};

/// What a tree row can do with the rows below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disclosure {
    /// Its rows are hidden: a chevron that points right.
    Collapsed,
    /// Its rows are shown: a chevron that points down.
    Expanded,
    /// It has no rows: no chevron, and its space stays empty.
    Leaf,
}

/// A tree row, `sizes.list_row` tall: the indent for `depth`, a chevron, then
/// `content`, styled as [`crate::style::button::list_row`] (transparent at
/// rest, `interaction.selection` when `selected`).
///
/// **Layout.** The chevron is `sizes.icon_row` wide, then comes a
/// `sizes.gap_tight` gap, then `content`. Start `content` with an icon of
/// `sizes.icon_row` and a child's chevron lines up under its parent's icon,
/// because one level of depth is `sizes.tree_indent`, the sum of the two.
/// Before the chevron is the left padding of `PADDINGS.strip`. `content` has
/// the rest of the width and is clipped there, so it never widens the row;
/// set long text to `Wrapping::None`. [`Disclosure::Leaf`] shows no chevron
/// and keeps its space.
///
/// Depth shows by the indent only. The fill and the ring span the whole row,
/// indent included.
///
/// **Pressing.** `on_press` is the row's message. The chevron's press area is
/// the full row height, from the left padding up to `content`; with
/// `on_toggle` it sends that and never `on_press`. With `on_toggle: None`, or
/// on a leaf, a press there is a press on the row. A row with no `on_press`
/// has no hover, but its chevron still works.
///
/// **Color.** The chevron is `text.secondary`, and `interaction.on_selection`
/// on a selected row. Color your own icon to match: the text in `content`
/// follows the row, an icon does not.
///
/// `focused` is the keyboard cursor, as in
/// [`crate::style::button::list_row`]: iced buttons take no keyboard focus, so
/// track it yourself, along with the keys that move it and fold a row.
///
/// In a [split view](crate::widget::split_view), use
/// [`PaneTheme::disclosure_row`](crate::style::pane_grid::PaneTheme::disclosure_row),
/// which softens the selection in a pane without the keyboard focus.
///
/// ```no_run
/// use saola_theme::widget::{self, Disclosure};
/// use saola_theme::{Chrome, Theme};
///
/// #[derive(Debug, Clone)]
/// enum Message {
///     Toggle,
///     Open,
/// }
///
/// let t = Theme::default();
/// let _row: iced::Element<'_, Message> = widget::disclosure_row(
///     &t,
///     Chrome::Window,
///     1,
///     Disclosure::Collapsed,
///     Some(Message::Toggle),
///     "Pictures",
///     false,
///     false,
///     Some(Message::Open),
/// );
/// ```
#[allow(clippy::too_many_arguments)]
pub fn disclosure_row<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    depth: u16,
    disclosure: Disclosure,
    on_toggle: Option<M>,
    content: impl Into<Element<'a, M>>,
    selected: bool,
    focused: bool,
    on_press: Option<M>,
) -> Element<'a, M> {
    let look = SelectedLook::selection(t.ground(cx));
    build(
        t,
        cx,
        look,
        depth,
        disclosure,
        on_toggle,
        content.into(),
        selected,
        focused,
        on_press,
    )
}

/// [`disclosure_row`] with the colors of a selected row given.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    look: SelectedLook,
    depth: u16,
    disclosure: Disclosure,
    on_toggle: Option<M>,
    content: Element<'a, M>,
    selected: bool,
    focused: bool,
    on_press: Option<M>,
) -> Element<'a, M> {
    let sizes = t.sizes;
    let lead = PADDINGS.strip[1];
    let width = lead + sizes.icon_row + sizes.gap_tight;
    let radius = t.geometry.radius.row;
    let tint = if selected {
        look.text
    } else {
        t.ground(cx).text.secondary
    };
    let glyph = |kind| {
        container(icon(t, kind, sizes.icon_row, tint.into_iced()))
            .padding(Padding::ZERO.left(lead))
            .width(width)
            .height(Fill)
            .align_y(Center)
    };
    let chevron = match disclosure {
        Disclosure::Collapsed => Some(Icon::ChevronRight),
        Disclosure::Expanded => Some(Icon::ChevronDown),
        Disclosure::Leaf => None,
    };
    let chevron: Element<'a, M> = match chevron {
        // A button without a message captures nothing, so the row gets the
        // press.
        Some(kind) => button(glyph(kind))
            .padding(0)
            .width(width)
            .height(Fill)
            .style(chevron_style(t, cx, selected.then_some(look.text), radius))
            .on_press_maybe(on_toggle)
            .into(),
        None => Space::new().width(width).into(),
    };
    let row = Row::new()
        .push(Space::new().width(f32::from(depth) * sizes.tree_indent))
        .push(chevron)
        .push(
            container(content)
                .width(Fill)
                .height(Fill)
                .align_y(Center)
                .clip(true),
        );
    button(row)
        .width(Fill)
        .height(sizes.list_row)
        .padding(Padding::ZERO.right(PADDINGS.strip[1]))
        .style(button_style::selectable(
            t, cx, selected, focused, radius, false, look,
        ))
        .on_press_maybe(on_press)
        .into()
}

/// The hover and press fills of the chevron, laid over the row's own. On a
/// selected row they are steps of its text color, because the neutral fills
/// do not show on every selection.
fn chevron_style(
    t: &Theme,
    cx: Chrome,
    on_selected: Option<Color>,
    radius: f32,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let (hover, press) = match on_selected {
        Some(text) => (text.with_alpha(31), text.with_alpha(56)),
        None => (g.fill.default, g.fill.strong),
    };
    let (hover, press) = (hover.into_iced(), press.into_iced());
    move |_, status| Style {
        background: match status {
            Status::Hovered => Some(hover.into()),
            Status::Pressed => Some(press.into()),
            Status::Active | Status::Disabled => None,
        },
        border: style::border_none(radius),
        ..Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use iced::advanced::renderer::{self, Headless};
    use iced::advanced::widget::Tree;
    use iced::advanced::{clipboard, layout, mouse, Layout, Shell};
    use iced::widget::text::Wrapping;
    use iced::widget::{row, text};
    use iced::{touch, Event, Point, Rectangle, Size};

    use crate::style::every_theme_and_chrome;
    use crate::style::pane_grid::PaneTheme;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Msg {
        Toggle,
        Press,
    }

    const ROOM: Size = Size::new(240.0, 38.0);

    /// Inside the chevron's press area of a row at depth 0, off the glyph.
    const BESIDE_CHEVRON: Point = Point::new(5.0, 8.0);
    /// Inside the row, off the chevron and off the content.
    const IN_ROW: Point = Point::new(234.0, 8.0);

    fn headless() -> iced::Renderer {
        iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            iced::Font::DEFAULT,
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("the software renderer needs no display")
    }

    /// A laid-out row.
    struct Laid {
        element: Element<'static, Msg>,
        tree: Tree,
        node: layout::Node,
        renderer: iced::Renderer,
    }

    impl Laid {
        fn new(element: Element<'static, Msg>) -> Self {
            let mut element = element;
            let renderer = headless();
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

        fn send(&mut self, event: Event, cursor: mouse::Cursor) -> Vec<Msg> {
            let mut messages = Vec::new();
            let mut shell = Shell::new(&mut messages);
            self.element.as_widget_mut().update(
                &mut self.tree,
                &event,
                Layout::new(&self.node),
                cursor,
                &self.renderer,
                &mut clipboard::Null,
                &mut shell,
                &Rectangle::with_size(ROOM),
            );
            messages
        }

        fn click(&mut self, at: Point) -> Vec<Msg> {
            let button = mouse::Button::Left;
            let cursor = mouse::Cursor::Available(at);
            let mut got = self.send(Event::Mouse(mouse::Event::ButtonPressed(button)), cursor);
            got.extend(self.send(Event::Mouse(mouse::Event::ButtonReleased(button)), cursor));
            got
        }

        fn tap(&mut self, at: Point) -> Vec<Msg> {
            let (id, position) = (touch::Finger(0), at);
            let cursor = mouse::Cursor::Available(at);
            let mut got = self.send(
                Event::Touch(touch::Event::FingerPressed { id, position }),
                cursor,
            );
            got.extend(self.send(
                Event::Touch(touch::Event::FingerLifted { id, position }),
                cursor,
            ));
            got
        }

        /// The pixels of the row on `ground`, with the pointer at `at`.
        fn draw(&mut self, ground: Color, at: Option<Point>) -> Vec<[u8; 4]> {
            let cursor = at.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
            // Buttons take their status from the redraw event.
            let redraw = Event::Window(iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ));
            self.send(redraw, cursor);
            iced::advanced::Renderer::reset(&mut self.renderer, Rectangle::with_size(ROOM));
            self.element.as_widget().draw(
                &self.tree,
                &mut self.renderer,
                &iced::Theme::Dark,
                &renderer::Style {
                    text_color: iced::Color::WHITE,
                },
                Layout::new(&self.node),
                cursor,
                &Rectangle::with_size(ROOM),
            );
            let size = Size::new(ROOM.width as u32, ROOM.height as u32);
            self.renderer
                .screenshot(size, 1.0, ground.into_iced())
                .as_chunks::<4>()
                .0
                .to_vec()
        }

        /// The bounds, from the row's corner, of the node at `path`.
        fn at(&self, path: &[usize]) -> Rectangle {
            let mut node = &self.node;
            let mut origin = iced::Vector::ZERO;
            for i in path {
                origin += iced::Vector::new(node.bounds().x, node.bounds().y);
                node = &node.children()[*i];
            }
            node.bounds() + origin
        }

        // button > row > [indent, chevron cell, content box]. A row drops an
        // indent of no width, so count from the end.
        fn part(&self, from_end: usize, rest: &[usize]) -> Rectangle {
            let index = self.node.children()[0].children().len() - from_end;
            self.at(&[&[0, index], rest].concat())
        }

        fn chevron_cell(&self) -> Rectangle {
            self.part(2, &[])
        }

        /// The box that clips the content.
        fn clip_box(&self) -> Rectangle {
            self.part(1, &[])
        }

        /// The content's own box.
        fn content(&self) -> Rectangle {
            self.part(1, &[0])
        }

        /// The chevron glyph: cell (button) > centring box > padding > svg.
        fn glyph(&self) -> Rectangle {
            self.part(2, &[0, 0])
        }
    }

    fn name() -> Element<'static, Msg> {
        Space::new().width(40).height(16).into()
    }

    fn plain(depth: u16, disclosure: Disclosure, on_toggle: Option<Msg>) -> Laid {
        Laid::new(disclosure_row(
            &Theme::default(),
            Chrome::Window,
            depth,
            disclosure,
            on_toggle,
            name(),
            false,
            false,
            Some(Msg::Press),
        ))
    }

    fn pixel(shot: &[[u8; 4]], x: f32, y: f32) -> [u8; 4] {
        shot[y as usize * ROOM.width as usize + x as usize]
    }

    fn color(p: [u8; 4]) -> Color {
        Color::rgb(p[0], p[1], p[2])
    }

    fn contrast(a: Color, b: Color) -> f64 {
        let (a, b) = (a.relative_luminance(), b.relative_luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn close_to(p: [u8; 4], want: Color) -> bool {
        [(p[0], want.r), (p[1], want.g), (p[2], want.b)]
            .iter()
            .all(|(a, b)| a.abs_diff(*b) <= 2)
    }

    #[test]
    fn the_chevron_sends_only_the_toggle_for_mouse_and_touch() {
        for disclosure in [Disclosure::Collapsed, Disclosure::Expanded] {
            for depth in [0, 2] {
                let mut row = plain(depth, disclosure, Some(Msg::Toggle));
                let at = row.glyph().center();
                assert_eq!(row.click(at), [Msg::Toggle]);
                assert_eq!(row.tap(at), [Msg::Toggle]);
                assert_eq!(row.click(IN_ROW), [Msg::Press]);
                assert_eq!(row.tap(IN_ROW), [Msg::Press]);
            }
        }
    }

    #[test]
    fn the_chevron_takes_the_row_height_from_the_left_padding_to_the_content() {
        let t = Theme::default();
        let width = PADDINGS.strip[1] + t.sizes.icon_row + t.sizes.gap_tight;
        for depth in [0, 2] {
            let mut row = plain(depth, Disclosure::Collapsed, Some(Msg::Toggle));
            let left = f32::from(depth) * t.sizes.tree_indent;
            let cell = row.chevron_cell();
            assert_eq!(
                cell,
                Rectangle::new(Point::new(left, 0.0), Size::new(width, t.sizes.list_row))
            );
            assert_eq!(row.content().x, left + width);
            for at in [
                Point::new(left + 0.5, 0.5),
                Point::new(left + width - 0.5, t.sizes.list_row - 0.5),
            ] {
                assert_eq!(row.click(at), [Msg::Toggle], "{at:?}");
                assert_eq!(row.tap(at), [Msg::Toggle], "{at:?}");
            }
            assert_eq!(
                row.click(Point::new(left + width + 0.5, 19.0)),
                [Msg::Press]
            );
            if depth > 0 {
                // The indent is the row's.
                assert_eq!(row.click(Point::new(left - 0.5, 19.0)), [Msg::Press]);
            }
        }
    }

    #[test]
    fn a_press_leaves_nothing_behind_for_the_other_target() {
        let mut row = plain(0, Disclosure::Collapsed, Some(Msg::Toggle));
        let button = mouse::Button::Left;
        let pressed = Event::Mouse(mouse::Event::ButtonPressed(button));
        let released = Event::Mouse(mouse::Event::ButtonReleased(button));
        for (from, to) in [(BESIDE_CHEVRON, IN_ROW), (IN_ROW, BESIDE_CHEVRON)] {
            let mut got = row.send(pressed.clone(), mouse::Cursor::Available(from));
            got.extend(row.send(released.clone(), mouse::Cursor::Available(to)));
            // Released over another part of the row: only the row's own press,
            // which covers the chevron too, can still count.
            let want: &[Msg] = if from == IN_ROW { &[Msg::Press] } else { &[] };
            assert_eq!(got, want, "{from:?} to {to:?}");
        }
    }

    #[test]
    fn a_chevron_without_a_toggle_and_a_leaf_leave_the_press_to_the_row() {
        for disclosure in [
            Disclosure::Collapsed,
            Disclosure::Expanded,
            Disclosure::Leaf,
        ] {
            let mut row = plain(1, disclosure, None);
            let at = row.chevron_cell().center();
            assert_eq!(row.click(at), [Msg::Press], "{disclosure:?}");
            assert_eq!(row.tap(at), [Msg::Press], "{disclosure:?}");
        }
        let mut leaf = plain(1, Disclosure::Leaf, Some(Msg::Toggle));
        let at = leaf.chevron_cell().center();
        assert_eq!(leaf.click(at), [Msg::Press]);
    }

    #[test]
    fn a_child_chevron_lines_up_under_its_parents_icon() {
        let t = Theme::default();
        let icon_and_name = || -> Element<'static, Msg> {
            row![
                icon(&t, Icon::Folder, t.sizes.icon_row, iced::Color::BLACK),
                text("name")
            ]
            .spacing(t.sizes.gap_tight)
            .into()
        };
        let build = |depth| {
            Laid::new(disclosure_row(
                &t,
                Chrome::Window,
                depth,
                Disclosure::Expanded,
                Some(Msg::Toggle),
                icon_and_name(),
                false,
                false,
                Some(Msg::Press),
            ))
        };
        for depth in 0..3 {
            let (parent, child) = (build(depth), build(depth + 1));
            let parent_icon = parent.part(1, &[0, 0]);
            assert_eq!(parent_icon.width, t.sizes.icon_row);
            assert_eq!(child.glyph().x, parent_icon.x, "depth {depth}");
            assert_eq!(child.glyph().width, t.sizes.icon_row);
            assert_eq!(child.content().x - parent.content().x, t.sizes.tree_indent);
        }
    }

    #[test]
    fn a_leaf_keeps_the_chevrons_space() {
        for depth in [0, 3] {
            let leaf = plain(depth, Disclosure::Leaf, None);
            let folder = plain(depth, Disclosure::Collapsed, Some(Msg::Toggle));
            assert_eq!(leaf.content(), folder.content());
            let cell = |row: &Laid| (row.chevron_cell().x, row.chevron_cell().width);
            assert_eq!(cell(&leaf), cell(&folder));
        }
    }

    #[test]
    fn a_long_name_does_not_widen_the_row() {
        let mut t = Theme::default();
        t.typography.families.ui = "Fira Sans".to_owned();
        let long = "a very long folder name ".repeat(20);
        let content: Element<'static, Msg> = text(long)
            .font(iced::Font::with_name("Fira Sans"))
            .wrapping(Wrapping::None)
            .into();
        let mut row = Laid::new(disclosure_row(
            &t,
            Chrome::Window,
            1,
            Disclosure::Leaf,
            None,
            content,
            false,
            false,
            Some(Msg::Press),
        ));
        assert_eq!(row.node.size(), ROOM);
        let right = ROOM.width - PADDINGS.strip[1];
        let clip = row.clip_box();
        assert_eq!(clip.x + clip.width, right);
        let base = t.window.surface.base;
        let shot = row.draw(base, None);
        for y in 0..ROOM.height as u32 {
            for x in right as u32..ROOM.width as u32 {
                assert!(close_to(pixel(&shot, x as f32, y as f32), base), "{x} {y}");
            }
        }
    }

    #[test]
    fn any_depth_lays_out_and_draws() {
        for depth in [12, 500, u16::MAX] {
            for disclosure in [Disclosure::Expanded, Disclosure::Leaf] {
                let mut row = plain(depth, disclosure, Some(Msg::Toggle));
                assert_eq!(row.node.size(), ROOM);
                row.draw(Theme::default().window.surface.base, Some(IN_ROW));
                assert_eq!(row.click(IN_ROW), [Msg::Press]);
            }
        }
    }

    #[test]
    fn the_fill_and_the_ring_span_the_indent() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            let base = g.surface.base;
            let mut row = Laid::new(disclosure_row(
                &t,
                cx,
                3,
                Disclosure::Leaf,
                None,
                name(),
                true,
                false,
                Some(Msg::Press),
            ));
            let shot = row.draw(base, None);
            let selected = g.interaction.selection.over(base);
            assert!(close_to(pixel(&shot, 2.0, 19.0), selected), "{}", t.name);

            let mut row = Laid::new(disclosure_row(
                &t,
                cx,
                3,
                Disclosure::Leaf,
                None,
                name(),
                false,
                true,
                Some(Msg::Press),
            ));
            let shot = row.draw(base, None);
            let ring = g.interaction.focus.over(base);
            for (x, y) in [(0.0, 19.0), (120.0, 0.0), (239.0, 19.0), (120.0, 37.0)] {
                assert!(close_to(pixel(&shot, x, y), ring), "{} {x} {y}", t.name);
            }
        }
    }

    /// The color of the glyph, read from the pixel that differs most from the
    /// fill around it.
    fn glyph_color(shot: &[[u8; 4]], glyph: Rectangle, fill: Color) -> Color {
        let mut best = fill;
        for y in glyph.y as u32..(glyph.y + glyph.height) as u32 {
            for x in glyph.x as u32..(glyph.x + glyph.width) as u32 {
                let c = color(pixel(shot, x as f32, y as f32));
                if contrast(c, fill) > contrast(best, fill) {
                    best = c;
                }
            }
        }
        best
    }

    /// The chevron takes the row's color tier, stays readable, and shows its
    /// hover, on rows at rest and selected, in focused and unfocused panes.
    #[test]
    fn the_chevron_follows_the_row_and_shows_its_hover_everywhere() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            let base = g.surface.base;
            for focused_pane in [true, false] {
                for selected in [false, true] {
                    let pane = PaneTheme::new(&t, cx, focused_pane);
                    let at = format!(
                        "{} {:?} {cx:?} focused {focused_pane} selected {selected}",
                        t.name, t.mode
                    );
                    let tint = if selected {
                        pane.selected_text()
                    } else {
                        g.text.secondary
                    };
                    let mut row = Laid::new(pane.disclosure_row(
                        0,
                        Disclosure::Expanded,
                        Some(Msg::Toggle),
                        name(),
                        selected,
                        false,
                        Some(Msg::Press),
                    ));
                    let glyph = row.glyph();
                    let mut fills = Vec::new();
                    for cursor in [Some(IN_ROW), Some(BESIDE_CHEVRON)] {
                        let shot = row.draw(base, cursor);
                        let fill = color(pixel(&shot, BESIDE_CHEVRON.x, BESIDE_CHEVRON.y));
                        let drawn = glyph_color(&shot, glyph, fill);
                        let want = tint.over(fill);
                        // Antialiased strokes of 1 to 2 px come close to the
                        // full tint, not exactly to it.
                        assert!(contrast(drawn, want) < 1.2, "{at}: {drawn:?} {want:?}");
                        let ratio = contrast(want, fill);
                        assert!(ratio > 2.5, "{at}: glyph {ratio:.2}");
                        fills.push(fill);
                    }
                    let ratio = contrast(fills[0], fills[1]);
                    assert!(ratio > 1.08, "{at}: hover {ratio:.3}");

                    row.send(
                        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                        mouse::Cursor::Available(BESIDE_CHEVRON),
                    );
                    let shot = row.draw(base, Some(BESIDE_CHEVRON));
                    let press = color(pixel(&shot, BESIDE_CHEVRON.x, BESIDE_CHEVRON.y));
                    let ratio = contrast(press, fills[1]);
                    assert!(ratio > 1.03, "{at}: press {ratio:.3}");
                }
            }
        }
    }

    #[test]
    fn a_row_of_an_unfocused_pane_takes_the_soft_selection_and_no_ring() {
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            let base = g.surface.base;
            let shot = |focused_pane: bool| {
                let pane = PaneTheme::new(&t, cx, focused_pane);
                Laid::new(pane.disclosure_row(
                    1,
                    Disclosure::Leaf,
                    None,
                    name(),
                    true,
                    true,
                    Some(Msg::Press),
                ))
                .draw(base, None)
            };
            let plain = Laid::new(disclosure_row(
                &t,
                cx,
                1,
                Disclosure::Leaf,
                None,
                name(),
                true,
                true,
                Some(Msg::Press),
            ))
            .draw(base, None);
            assert_eq!(shot(true), plain, "{}", t.name);
            let unfocused = shot(false);
            let soft = g.fill.strong.over(base);
            assert!(close_to(pixel(&unfocused, 2.0, 19.0), soft), "{}", t.name);
            assert!(close_to(pixel(&unfocused, 120.0, 0.0), soft), "{}", t.name);
        }
    }
}
