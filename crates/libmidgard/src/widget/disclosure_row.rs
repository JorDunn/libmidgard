//! The disclosure (tree) row.

use iced::advanced::widget::Tree;
use iced::advanced::{layout, mouse, renderer, Layout, Renderer as _, Widget};
use iced::widget::button::{Status, Style};
use iced::widget::{button, container, Row, Space};
use iced::{Center, Element, Fill, Length, Padding, Point, Rectangle, Size};
use midgard_theme::{Chrome, Color, Theme, PADDINGS};

use super::cursor_ring::row_cursor_ring;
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

/// One row of a tree, for [`disclosure_row`] and
/// [`PaneTheme::disclosure_row`](crate::style::pane_grid::PaneTheme::disclosure_row).
#[derive(Debug, Clone)]
pub struct DisclosureRow<M> {
    /// How many levels down the row is. Each is `sizes.tree_indent` of
    /// indent.
    pub depth: u16,
    /// Which chevron the row shows.
    pub disclosure: Disclosure,
    /// Whether the row is selected.
    pub selected: bool,
    /// Whether the row has the keyboard cursor. iced buttons take no keyboard
    /// focus, so the consumer tracks it.
    pub focused: bool,
    /// The height of the row: `sizes.list_row`, the `list_row` of a
    /// [zoom step](midgard_theme::Sizes::zoom_step) or `sizes.list_row_touch`.
    pub height: f32,
    /// Sent by the chevron. A leaf never sends it.
    pub on_toggle: Option<M>,
    /// Sent when the row is pressed anywhere but on a chevron that has
    /// `on_toggle`.
    ///
    /// A change between `Some` and `None` resets the state of the widgets
    /// inside the row, such as the focus of a text field.
    pub on_press: Option<M>,
}

/// A tree row: the indent for `depth`, a chevron, then `content`, styled as
/// [`crate::style::button::list_row`] (transparent at rest,
/// `interaction.selection` when `selected`). See [`DisclosureRow`] for what
/// each field of `row` does.
///
/// **Height.** The caller sets it, so a tree follows the zoom steps of a file
/// view and can be a touch row. The chevron stays `sizes.icon_row` and the
/// indent `sizes.tree_indent` at every height.
///
/// **Layout.** The chevron is `sizes.icon_row` wide, then comes a
/// `sizes.gap_tight` gap, then `content`. Start `content` with an icon, of any
/// size, and a child's chevron lines up with the left edge of its parent's
/// icon, because one level of depth is `sizes.tree_indent`, the chevron and
/// the gap. Put `sizes.pill_gap` between that icon and the name, as other rows
/// do. Before the chevron is the left padding of `PADDINGS.strip`. `content`
/// has the rest of the width and is clipped there, so it never widens the row;
/// set long text to `Wrapping::None`. [`Disclosure::Leaf`] shows no chevron
/// and keeps its space.
///
/// Depth shows by the indent only. The fill and the ring span the whole row,
/// indent included. The indent stops growing where it would squeeze the
/// chevron, so a folder at any depth can still be opened.
///
/// **Pressing.** The chevron's press area is the full row height, from the
/// left padding up to `content`; with `on_toggle` it sends that and never
/// `on_press`. With `on_toggle: None`, or on a leaf, a press there is a press
/// on the row. A row with no `on_press` has no hover, but its chevron still
/// works.
///
/// **Color.** The chevron is `text.secondary`, and `interaction.on_selection`
/// on a selected row. Color your own icon to match: the text in `content`
/// follows the row, an icon does not. Under the pointer the chevron takes a
/// fill of its own, a square `sizes.gap_tight` wider than the glyph on every
/// side, so it stays clear of the ring and the row's corners. (Only the ring
/// inside a selected row of the lowest zoom step crosses it, by 1 px.)
///
/// **The ring** of a `focused` row is `interaction.focus`, at the row's edge.
/// Where the row is also `selected` it is a ring in
/// `interaction.on_selection`, a little in from the edge, as with
/// [`row_cursor_ring`](super::row_cursor_ring). The row draws both itself.
///
/// **Keyboard.** The keys that move the cursor and fold a row are the app's.
///
/// In a [split view](crate::widget::split_view), use
/// [`PaneTheme::disclosure_row`](crate::style::pane_grid::PaneTheme::disclosure_row),
/// which softens the selection in a pane without the keyboard focus.
///
/// ```no_run
/// use midgard::widget::{self, Disclosure, DisclosureRow};
/// use midgard::{Chrome, Theme};
///
/// #[derive(Debug, Clone)]
/// enum Message {
///     Toggle,
///     Open,
/// }
///
/// let t = Theme::default();
/// let row = DisclosureRow {
///     depth: 1,
///     disclosure: Disclosure::Collapsed,
///     selected: false,
///     focused: false,
///     height: t.sizes.list_row,
///     on_toggle: Some(Message::Toggle),
///     on_press: Some(Message::Open),
/// };
/// let _row: iced::Element<'_, Message> =
///     widget::disclosure_row(&t, Chrome::Window, row, "Pictures");
/// ```
pub fn disclosure_row<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    row: DisclosureRow<M>,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let look = SelectedLook::selection(t.ground(cx));
    build(t, cx, look, row, content.into())
}

/// [`disclosure_row`] with the colors of a selected row given.
pub(crate) fn build<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    look: SelectedLook,
    spec: DisclosureRow<M>,
    content: Element<'a, M>,
) -> Element<'a, M> {
    let DisclosureRow {
        depth,
        disclosure,
        selected,
        focused,
        height,
        on_toggle,
        on_press,
    } = spec;
    let sizes = t.sizes;
    let lead = PADDINGS.strip[1];
    let width = lead + sizes.icon_row + sizes.gap_tight;
    let tint = if selected {
        look.text
    } else {
        t.ground(cx).text.secondary
    };
    let glyph = |kind| {
        Element::new(HoverSquare {
            glyph: icon(t, kind, sizes.icon_row, tint.into_iced()).into(),
            size: Size::new(width, height),
            x: lead,
            glyph_size: sizes.icon_row,
            margin: sizes.gap_tight,
            radius: t.geometry.radius.control,
        })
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
            .style(chevron_style(t, cx, selected.then_some(look.text)))
            .on_press_maybe(on_toggle)
            .into(),
        None => Space::new().width(width).into(),
    };
    let line = Row::new()
        .push(Element::new(Indent {
            width: f32::from(depth) * sizes.tree_indent,
            reserve: width,
        }))
        .push(chevron)
        .push(
            container(content)
                .width(Fill)
                .height(Fill)
                .align_y(Center)
                .clip(true),
        );
    let style =
        button_style::selectable(t, cx, selected, focused, t.geometry.radius.row, false, look);
    let padding = Padding::ZERO.right(PADDINGS.strip[1]);
    let row: Element<'a, M> = match on_press {
        Some(message) => button(line)
            .width(Fill)
            .height(height)
            .padding(padding)
            .style(style)
            .on_press(message)
            .into(),
        // Not a button: iced's `button` hides the pointer cursor of what is
        // in it, and the chevron may still be live.
        None => container(line)
            .width(Fill)
            .height(height)
            .padding(padding)
            .style(move |theme| {
                let rest = style(theme, Status::Disabled);
                container::Style {
                    background: rest.background,
                    text_color: Some(rest.text_color),
                    border: rest.border,
                    ..container::Style::default()
                }
            })
            .into(),
    };
    row_cursor_ring(t, cx, selected, focused, row)
}

/// The chevron button's style. It paints nothing itself: its text color is
/// the fill that [`HoverSquare`] draws under the glyph. On a selected row the
/// fills are steps of the row's text color, because the neutral fills do not
/// show on every selection.
fn chevron_style(
    t: &Theme,
    cx: Chrome,
    on_selected: Option<Color>,
) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let (hover, press) = match on_selected {
        Some(text) => (text.with_alpha(31), text.with_alpha(56)),
        None => (g.fill.default, g.fill.strong),
    };
    let (hover, press) = (hover.into_iced(), press.into_iced());
    move |_, status| Style {
        text_color: match status {
            Status::Hovered => hover,
            Status::Pressed => press,
            Status::Active | Status::Disabled => iced::Color::TRANSPARENT,
        },
        ..Style::default()
    }
}

/// The content of the chevron button: the glyph, over a square fill in the
/// inherited text color. The square is smaller than the button, so it never
/// reaches the row's ring or corners, while the whole button takes the press.
struct HoverSquare<'a, M> {
    glyph: Element<'a, M>,
    size: Size,
    /// Where the glyph starts.
    x: f32,
    glyph_size: f32,
    /// How far the square reaches past the glyph.
    margin: f32,
    radius: f32,
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for HoverSquare<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(
            Length::Fixed(self.size.width),
            Length::Fixed(self.size.height),
        )
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.glyph)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.glyph));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = limits.resolve(self.size.width, self.size.height, self.size);
        let glyph =
            self.glyph
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &limits.loose());
        let y = (size.height - glyph.size().height) / 2.0;
        layout::Node::with_children(size, vec![glyph.move_to(Point::new(self.x, y))])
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
        let bounds = layout.bounds();
        let side = self.glyph_size + 2.0 * self.margin;
        let square = Rectangle {
            x: bounds.x + self.x - self.margin,
            y: bounds.y + (bounds.height - side) / 2.0,
            width: side,
            height: side,
        };
        if let Some(square) = square.intersection(&bounds) {
            if style.text_color.a > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: square,
                        border: style::border_none(self.radius),
                        ..renderer::Quad::default()
                    },
                    style.text_color,
                );
            }
        }
        if let Some(glyph) = layout.children().next() {
            self.glyph.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                glyph,
                cursor,
                viewport,
            );
        }
    }
}

/// The indent of a tree row: `width`, or what is left beside `reserve` when
/// that is less. A plain space would take the chevron's room at a large depth.
struct Indent {
    width: f32,
    reserve: f32,
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Indent {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.width), Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let room = (limits.max().width - self.reserve).max(0.0);
        layout::Node::new(Size::new(self.width.min(room), 0.0))
    }

    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use iced::advanced::renderer::Headless;
    use iced::advanced::{clipboard, Shell};
    use iced::widget::text::Wrapping;
    use iced::widget::{row, text};
    use iced::{touch, Event};

    use crate::style::every_theme_and_chrome;
    use crate::style::pane_grid::PaneTheme;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Msg {
        Toggle,
        Press,
    }

    const ROOM: Size = Size::new(240.0, 38.0);

    /// In the chevron's hover square of a row at depth 0, off the glyph.
    const BESIDE_CHEVRON: Point = Point::new(8.0, 19.0);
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
        room: Size,
    }

    impl Laid {
        fn new(element: Element<'static, Msg>) -> Self {
            Self::within(element, ROOM)
        }

        fn within(mut element: Element<'static, Msg>, room: Size) -> Self {
            let renderer = headless();
            let mut tree = Tree::new(element.as_widget());
            let limits = layout::Limits::new(Size::ZERO, room);
            let node = element
                .as_widget_mut()
                .layout(&mut tree, &renderer, &limits);
            Self {
                element,
                tree,
                node,
                renderer,
                room,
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
                &Rectangle::with_size(self.room),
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
            iced::advanced::Renderer::reset(&mut self.renderer, Rectangle::with_size(self.room));
            self.element.as_widget().draw(
                &self.tree,
                &mut self.renderer,
                &iced::Theme::Dark,
                &renderer::Style {
                    text_color: iced::Color::WHITE,
                },
                Layout::new(&self.node),
                cursor,
                &Rectangle::with_size(self.room),
            );
            let size = Size::new(self.room.width as u32, self.room.height as u32);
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

    fn spec(depth: u16, disclosure: Disclosure) -> DisclosureRow<Msg> {
        DisclosureRow {
            depth,
            disclosure,
            selected: false,
            focused: false,
            height: Theme::default().sizes.list_row,
            on_toggle: Some(Msg::Toggle),
            on_press: Some(Msg::Press),
        }
    }

    fn name() -> Element<'static, Msg> {
        Space::new().width(40).height(16).into()
    }

    fn plain(depth: u16, disclosure: Disclosure, on_toggle: Option<Msg>) -> Laid {
        Laid::new(disclosure_row(
            &Theme::default(),
            Chrome::Window,
            DisclosureRow {
                on_toggle,
                ..spec(depth, disclosure)
            },
            name(),
        ))
    }

    /// The pixel of a row `ROOM.width` wide.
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
                spec(depth, Disclosure::Expanded),
                icon_and_name(),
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
            DisclosureRow {
                on_toggle: None,
                ..spec(1, Disclosure::Leaf)
            },
            content,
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
                DisclosureRow {
                    on_toggle: None,
                    selected: true,
                    ..spec(3, Disclosure::Leaf)
                },
                name(),
            ));
            let shot = row.draw(base, None);
            let selected = g.interaction.selection.over(base);
            assert!(close_to(pixel(&shot, 2.0, 19.0), selected), "{}", t.name);

            let mut row = Laid::new(disclosure_row(
                &t,
                cx,
                DisclosureRow {
                    on_toggle: None,
                    focused: true,
                    ..spec(3, Disclosure::Leaf)
                },
                name(),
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
                        DisclosureRow {
                            selected,
                            ..spec(0, Disclosure::Expanded)
                        },
                        name(),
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
                    DisclosureRow {
                        on_toggle: None,
                        selected: true,
                        focused: true,
                        ..spec(1, Disclosure::Leaf)
                    },
                    name(),
                ))
                .draw(base, None)
            };
            let plain = Laid::new(disclosure_row(
                &t,
                cx,
                DisclosureRow {
                    on_toggle: None,
                    selected: true,
                    focused: true,
                    ..spec(1, Disclosure::Leaf)
                },
                name(),
            ))
            .draw(base, None);
            assert_eq!(shot(true), plain, "{}", t.name);
            let unfocused = shot(false);
            let soft = g.fill.strong.over(base);
            assert!(close_to(pixel(&unfocused, 2.0, 19.0), soft), "{}", t.name);
            assert!(close_to(pixel(&unfocused, 120.0, 0.0), soft), "{}", t.name);
        }
    }

    /// Every height a row is meant for, with the icon size that goes with it:
    /// the zoom steps of a file view, then the touch row.
    fn heights() -> Vec<(f32, f32)> {
        let s = Theme::default().sizes;
        let mut out: Vec<(f32, f32)> = s.zoom.iter().map(|z| (z.list_row, z.list_icon)).collect();
        out.push((s.list_row_touch, s.icon_row));
        out
    }

    #[test]
    fn a_row_takes_any_height_and_keeps_the_chevron_and_the_indent() {
        let t = Theme::default();
        for (height, icon_size) in heights() {
            let build = |depth| {
                let content = row![
                    icon(&t, Icon::Folder, icon_size, iced::Color::BLACK),
                    text("name")
                ]
                .spacing(t.sizes.pill_gap)
                .align_y(Center);
                Laid::within(
                    disclosure_row(
                        &t,
                        Chrome::Window,
                        DisclosureRow {
                            height,
                            ..spec(depth, Disclosure::Expanded)
                        },
                        content,
                    ),
                    Size::new(ROOM.width, 100.0),
                )
            };
            let (mut parent, child) = (build(0), build(1));
            assert_eq!(parent.node.size(), Size::new(ROOM.width, height));
            assert_eq!(parent.chevron_cell().height, height);
            let glyph = parent.glyph();
            assert_eq!(glyph.width, t.sizes.icon_row, "{height}");
            assert_eq!(glyph.center_y(), height / 2.0, "{height}");
            let parent_icon = parent.part(1, &[0, 0]);
            assert_eq!(parent_icon.width, icon_size);
            assert_eq!(parent_icon.center_y(), height / 2.0, "{height}");
            assert_eq!(child.glyph().x, parent_icon.x, "{height}");
            assert_eq!(child.glyph().x - glyph.x, t.sizes.tree_indent);
            for y in [0.5, height - 0.5] {
                assert_eq!(parent.click(Point::new(0.5, y)), [Msg::Toggle], "{height}");
                assert_eq!(parent.click(Point::new(200.0, y)), [Msg::Press], "{height}");
            }
        }
    }

    /// The hover fill of the chevron changes nothing outside its square, so it
    /// leaves the ring and the row's corners alone.
    #[test]
    fn the_hover_fill_stays_clear_of_the_ring_and_the_corners() {
        for (t, cx) in every_theme_and_chrome() {
            for (height, _) in heights() {
                let room = Size::new(ROOM.width, height);
                let mut row = Laid::within(
                    disclosure_row(
                        &t,
                        cx,
                        DisclosureRow {
                            height,
                            focused: true,
                            ..spec(0, Disclosure::Collapsed)
                        },
                        name(),
                    ),
                    room,
                );
                let base = t.ground(cx).surface.base;
                let glyph = row.glyph();
                let side = t.sizes.icon_row + 2.0 * t.sizes.gap_tight;
                let square = Rectangle::new(
                    Point::new(glyph.center_x() - side / 2.0, glyph.center_y() - side / 2.0),
                    Size::new(side, side),
                );
                // Clear of the ring at the top, the bottom and the left.
                let ring = t.geometry.stroke.ring;
                assert!(square.x > ring && square.y > ring, "{height}");
                assert!(square.y + square.height < height - ring, "{height}");

                let away = row.draw(base, Some(Point::new(IN_ROW.x, 8.0)));
                let over = row.draw(base, Some(Point::new(1.0, 1.0)));
                let mut changed = 0;
                for (i, (a, b)) in away.iter().zip(&over).enumerate() {
                    if a != b {
                        let width = room.width as usize;
                        let at = Point::new((i % width) as f32, (i / width) as f32);
                        assert!(square.contains(at), "{} {cx:?} {height}: {at:?}", t.name);
                        changed += 1;
                    }
                }
                assert!(changed > 100, "{} {cx:?} {height}: {changed}", t.name);
            }
        }
    }

    #[test]
    fn a_large_depth_leaves_the_chevron_whole() {
        let t = Theme::default();
        let room = Size::new(200.0, t.sizes.list_row);
        let whole = plain(0, Disclosure::Collapsed, Some(Msg::Toggle)).chevron_cell();
        for depth in [7, 8, 9, 10, u16::MAX] {
            let mut row = Laid::within(
                disclosure_row(
                    &t,
                    Chrome::Window,
                    spec(depth, Disclosure::Collapsed),
                    name(),
                ),
                room,
            );
            assert_eq!(row.chevron_cell().size(), whole.size(), "{depth}");
            assert_eq!(row.glyph().width, t.sizes.icon_row, "{depth}");
            let right = row.chevron_cell().x + whole.width;
            assert!(right <= room.width - PADDINGS.strip[1], "{depth}");
            let at = row.glyph().center();
            assert_eq!(row.click(at), [Msg::Toggle], "{depth}");
            if depth <= 8 {
                assert_eq!(row.chevron_cell().x, f32::from(depth) * t.sizes.tree_indent);
            }
        }
    }

    #[test]
    fn a_live_chevron_shows_the_pointer_cursor_with_or_without_a_row_message() {
        let interaction = |row: &Laid, at| {
            row.element.as_widget().mouse_interaction(
                &row.tree,
                Layout::new(&row.node),
                mouse::Cursor::Available(at),
                &Rectangle::with_size(ROOM),
                &row.renderer,
            )
        };
        for on_press in [Some(Msg::Press), None] {
            for on_toggle in [Some(Msg::Toggle), None] {
                let row = Laid::new(disclosure_row(
                    &Theme::default(),
                    Chrome::Window,
                    DisclosureRow {
                        on_toggle,
                        on_press,
                        ..spec(0, Disclosure::Collapsed)
                    },
                    name(),
                ));
                let pointer = mouse::Interaction::Pointer;
                assert_eq!(
                    interaction(&row, BESIDE_CHEVRON) == pointer,
                    on_toggle.is_some() || on_press.is_some()
                );
                assert_eq!(interaction(&row, IN_ROW) == pointer, on_press.is_some());
            }
        }
    }

    #[test]
    fn a_row_without_a_message_looks_like_a_row_at_rest() {
        for (t, cx) in every_theme_and_chrome() {
            for (selected, focused) in [(false, false), (true, false), (false, true)] {
                let shot = |on_press| {
                    Laid::new(disclosure_row(
                        &t,
                        cx,
                        DisclosureRow {
                            selected,
                            focused,
                            on_press,
                            ..spec(1, Disclosure::Expanded)
                        },
                        text("name"),
                    ))
                    .draw(t.ground(cx).surface.base, None)
                };
                assert_eq!(shot(None), shot(Some(Msg::Press)), "{} {cx:?}", t.name);
            }
        }
    }
}
