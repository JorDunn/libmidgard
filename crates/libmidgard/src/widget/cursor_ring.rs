//! The keyboard cursor on a selected item: [`row_cursor_ring`] and
//! [`tile_cursor_ring`].

use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{
    layout, mouse, overlay, renderer, Clipboard, Layout, Renderer as _, Shell, Widget,
};
use iced::{Border, Element, Event, Length, Rectangle, Size, Vector};
use midgard_theme::{Chrome, Theme};

use crate::convert::ColorExt;

/// Shows the keyboard cursor on a row that is also selected. Put it round a
/// button with [`style::button::list_row`](crate::style::button::list_row),
/// and give both the same `selected` and `focused`.
///
/// `list_row` draws the cursor as its border, in `interaction.focus`. A theme
/// can have one color for `focus` and `selection`, as both built-in themes do,
/// and then that border cannot be seen on a selected row. A button style has
/// one border only, so this widget draws the ring that shows.
///
/// **The ring** is `interaction.on_selection`, the color of the row's text,
/// `stroke.ring` wide and as far in from the row's edge. It shows only when
/// the row is both `selected` and `focused`; otherwise nothing is drawn. It
/// lies over the content of the row.
///
/// The row keeps its size, its place, its state and its messages. Wrap every
/// row of a list, not only the one with the cursor.
///
/// A [`disclosure_row`](super::disclosure_row) has this ring built in, and
/// tiles use [`tile_cursor_ring`]. In a [split view](super::split_view), use
/// [`PaneTheme::row_cursor_ring`](crate::style::pane_grid::PaneTheme::row_cursor_ring).
///
/// ```no_run
/// use iced::widget::{button, text};
/// use midgard::{style, widget, Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     Open,
/// }
///
/// let (t, cx) = (Theme::default(), Chrome::Window);
/// let (selected, focused) = (true, true);
/// let row = button(text("Pictures"))
///     .style(style::button::list_row(&t, cx, selected, focused))
///     .on_press(Message::Open);
/// let _row = widget::row_cursor_ring(&t, cx, selected, focused, row);
/// ```
pub fn row_cursor_ring<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    selected: bool,
    focused: bool,
    row: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    ringed(
        t,
        cx,
        selected && focused,
        t.geometry.radius.row,
        row.into(),
    )
}

/// [`row_cursor_ring`] for a tile: a button with
/// [`style::button::selection_tile`](crate::style::button::selection_tile) or
/// [`style::button::app_tile`](crate::style::button::app_tile).
///
/// In a [split view](super::split_view), use
/// [`PaneTheme::tile_cursor_ring`](crate::style::pane_grid::PaneTheme::tile_cursor_ring).
pub fn tile_cursor_ring<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    selected: bool,
    focused: bool,
    tile: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    ringed(
        t,
        cx,
        selected && focused,
        t.geometry.radius.tile,
        tile.into(),
    )
}

/// `item`, whose corners are `radius`, with the ring inside it if `show`.
fn ringed<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    show: bool,
    radius: f32,
    item: Element<'a, M>,
) -> Element<'a, M> {
    // As far in as the ring is wide: just inside the border that the button
    // style draws, so the two do not overlap where a theme shows both.
    let width = t.geometry.stroke.ring;
    let ring = Border {
        color: t.ground(cx).interaction.on_selection.into_iced(),
        width,
        radius: (radius - width).max(0.0).into(),
    };
    Element::new(CursorRing {
        item,
        inset: width,
        ring: show.then_some(ring),
    })
}

/// Draws `ring` over `item`. In all else it is the item itself, its tree and
/// its layout included, so that an app can add it without losing any state.
struct CursorRing<'a, M> {
    item: Element<'a, M>,
    /// The space between the edge of the item and the ring.
    inset: f32,
    ring: Option<Border>,
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for CursorRing<'_, M> {
    fn tag(&self) -> tree::Tag {
        self.item.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.item.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.item.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.item.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.item.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.item.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.item.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.item
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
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
        self.item.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        self.item
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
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
        self.item
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
        let Some(border) = self.ring else {
            return;
        };
        let bounds = layout.bounds().shrink(self.inset);
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        // A layer of its own, or an icon in the item could cover the ring.
        renderer.with_layer(*viewport, |renderer| {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border,
                    ..renderer::Quad::default()
                },
                iced::Color::TRANSPARENT,
            );
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        self.item
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use iced::widget::{button, Space};
    use iced::Point;

    use crate::style::button as button_style;
    use crate::style::every_theme_and_chrome;
    use crate::style::pane_grid::PaneTheme;
    use crate::widget::testing::{App, Shot};
    use crate::widget::{disclosure_row, Disclosure, DisclosureRow};

    const ROOM: Size = Size::new(120.0, 96.0);

    /// The four items that draw the cursor, as an app builds them.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Item {
        ListRow,
        SelectionTile,
        AppTile,
        DisclosureRow,
    }

    const ITEMS: [Item; 4] = [
        Item::ListRow,
        Item::SelectionTile,
        Item::AppTile,
        Item::DisclosureRow,
    ];

    fn button_of(
        style: impl Fn(&iced::Theme, button::Status) -> button::Style + 'static,
    ) -> Element<'static, ()> {
        button(Space::new())
            .width(ROOM.width)
            .height(ROOM.height)
            .style(style)
            .on_press(())
            .into()
    }

    fn spec(selected: bool, focused: bool) -> DisclosureRow<()> {
        DisclosureRow {
            depth: 1,
            disclosure: Disclosure::Leaf,
            selected,
            focused,
            height: ROOM.height,
            on_toggle: None,
            on_press: Some(()),
        }
    }

    impl Item {
        /// The item without the ring of this module, where there is one.
        fn bare(self, t: &Theme, cx: Chrome, sel: bool, focus: bool) -> Element<'static, ()> {
            match self {
                Self::ListRow => button_of(button_style::list_row(t, cx, sel, focus)),
                Self::SelectionTile => button_of(button_style::selection_tile(t, cx, sel, focus)),
                Self::AppTile => button_of(button_style::app_tile(t, cx, sel, focus)),
                Self::DisclosureRow => disclosure_row(t, cx, spec(sel, focus), Space::new()),
            }
        }

        fn build(self, t: &Theme, cx: Chrome, sel: bool, focus: bool) -> Element<'static, ()> {
            let bare = self.bare(t, cx, sel, focus);
            match self {
                Self::ListRow => row_cursor_ring(t, cx, sel, focus, bare),
                Self::SelectionTile | Self::AppTile => tile_cursor_ring(t, cx, sel, focus, bare),
                Self::DisclosureRow => bare,
            }
        }
    }

    fn shot(t: &Theme, cx: Chrome, item: Element<'static, ()>, at: Option<Point>) -> Shot {
        App::new(ROOM, item).draw(t.ground(cx).surface.base.into_iced(), at)
    }

    /// The middle of the left, top, right and bottom side, `inset` pixels in.
    fn sides(inset: f32) -> [Point; 4] {
        let (w, h) = (ROOM.width, ROOM.height);
        [
            Point::new(inset, h / 2.0),
            Point::new(w / 2.0, inset),
            Point::new(w - 1.0 - inset, h / 2.0),
            Point::new(w / 2.0, h - 1.0 - inset),
        ]
    }

    #[test]
    fn a_selected_item_with_the_cursor_has_a_ring_inside_its_edge() {
        for (t, cx) in every_theme_and_chrome() {
            let i = &t.ground(cx).interaction;
            let ring = i.on_selection.into_iced().into_rgba8();
            let width = t.geometry.stroke.ring;
            for item in ITEMS {
                for pointer in [None, Some(Point::new(60.0, 48.0))] {
                    let at = format!("{} {:?} {cx:?} {item:?} {pointer:?}", t.name, t.mode);
                    let with = shot(&t, cx, item.build(&t, cx, true, true), pointer);
                    let without = shot(&t, cx, item.build(&t, cx, true, false), pointer);
                    for p in (0..width as u32).flat_map(|px| sides(width + px as f32)) {
                        assert_eq!(with.at(p), ring, "{at} {p:?}");
                        assert_ne!(without.at(p), ring, "{at} {p:?}");
                    }
                    // The fill goes on inside the ring.
                    for p in sides(2.0 * width) {
                        assert_eq!(with.at(p), without.at(p), "{at} {p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn only_an_item_that_is_selected_and_has_the_cursor_changes() {
        for (t, cx) in every_theme_and_chrome() {
            let ring = t.ground(cx).interaction.focus.into_iced().into_rgba8();
            for item in ITEMS {
                for (selected, focused) in [(false, false), (true, false), (false, true)] {
                    let got = shot(&t, cx, item.build(&t, cx, selected, focused), None);
                    let bare = shot(&t, cx, item.bare(&t, cx, selected, focused), None);
                    assert_eq!(got.pixels, bare.pixels, "{} {cx:?} {item:?}", t.name);
                    if focused {
                        for p in sides(0.0) {
                            assert_eq!(got.at(p), ring, "{} {cx:?} {item:?}", t.name);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_ring_shows_in_the_focused_pane_only() {
        for (t, cx) in every_theme_and_chrome() {
            for focused in [true, false] {
                let pane = PaneTheme::new(&t, cx, focused);
                let items = |cursor| {
                    [
                        pane.row_cursor_ring(true, cursor, button_of(pane.list_row(true, cursor))),
                        pane.tile_cursor_ring(
                            true,
                            cursor,
                            button_of(pane.selection_tile(true, cursor)),
                        ),
                        pane.disclosure_row(spec(true, cursor), Space::new()),
                    ]
                };
                for (with, without) in items(true).into_iter().zip(items(false)) {
                    let with = shot(&t, cx, with, None);
                    let without = shot(&t, cx, without, None);
                    let shows = with.pixels != without.pixels;
                    assert_eq!(shows, focused, "{} {:?} {cx:?}", t.name, t.mode);
                }
            }
        }
    }

    /// An app may add the ring to one item only, or take it away: the item is
    /// the same widget to iced.
    #[test]
    fn the_ring_changes_no_layout_and_keeps_a_press_alive() {
        let (t, cx) = (Theme::default(), Chrome::Window);
        let at = Point::new(60.0, 48.0);
        let left = iced::mouse::Button::Left;
        let bare = || Item::ListRow.bare(&t, cx, true, true);
        let mut app = App::new(ROOM, bare());
        let node = format!("{:?}", app.node);
        let down = Event::Mouse(mouse::Event::ButtonPressed(left));
        assert!(app.send(down, Some(at)).is_empty());
        app.show(row_cursor_ring(&t, cx, true, true, bare()));
        assert_eq!(format!("{:?}", app.node), node);
        let up = Event::Mouse(mouse::Event::ButtonReleased(left));
        assert_eq!(app.send(up, Some(at)), [()]);
    }
}
