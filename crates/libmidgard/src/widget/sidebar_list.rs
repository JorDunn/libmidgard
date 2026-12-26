//! The page navigation list of a window's sidebar: [`sidebar_list`].
//!
//! Two small widgets give it a keyboard focus of its own. `Entries`, inside
//! the scrolling part, holds the focus, takes the keys and draws the ring.
//! `KeepInView`, round the whole sidebar, scrolls to the focused entry.

use std::borrow::Cow;
use std::cell::Cell;

use iced::advanced::widget::operation::scrollable::AbsoluteOffset;
use iced::advanced::widget::operation::{focusable, Focusable, Scrollable};
use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{layout, mouse, renderer, Clipboard, Layout, Renderer as _, Shell, Widget};
use iced::keyboard::{self, key::Named, Key};
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{button, column, container, scrollable, Id, Row};
use iced::{touch, window, Border, Center, Element, Event, Fill, Length, Rectangle, Size, Vector};
use midgard_theme::{Chrome, Theme, TypeRole, PADDINGS};

use super::centered;
use super::tab_bar::{one_line, Title};
use crate::convert::{font, ColorExt};
use crate::icon::{icon, Icon};
use crate::style;

/// One entry of a [`sidebar_list`].
#[derive(Debug, Clone)]
pub struct SidebarEntry<'a> {
    /// The title. It stays on one line, and what does not fit ends in `…`.
    pub title: Cow<'a, str>,
    /// The icon before the title.
    pub icon: Option<Icon>,
}

/// The list of pages at the side of a window, such as a settings window, with
/// the chosen page beside it.
///
/// It is `sizes.window_sidebar` wide, as tall as its parent allows, and an
/// inset panel ([`style::container::inset`], `surface.sunken`). An entry is a
/// [`style::button::list_row`], `sizes.list_row` tall, with its icon at
/// `sizes.icon_row`. That height is under the touch minimum
/// (`sizes.hit_target_touch`): the list is for a pointer and the keyboard.
///
/// `selected` is the index of the page that is open. An index that no entry
/// has selects nothing. `on_select` gets the index of the entry that the user
/// chooses, also when that entry is already selected. The app keeps the
/// selection: answer the message with a new `selected`.
///
/// **Keyboard.** The list is one stop in the focus order of iced, however many
/// entries it has, and it keeps track of the focused entry itself. Up, Down,
/// Home and End move the focus, and they choose nothing. Enter or Space
/// chooses the focused entry. A key with a modifier is left to the app. An
/// empty list takes no focus.
///
/// iced leaves the Tab key to the app. Answer Tab with
/// `iced::widget::operation::focus_next()` and Shift+Tab with
/// `focus_previous()`; `focus(id)` goes straight to the list, so give each list
/// in a window its own `id`. The focus starts at the selected entry, or at the
/// first when none is selected. A choice with the pointer moves the focus to
/// that entry, and a press outside the sidebar takes the focus away.
///
/// **The focus ring** goes round the entry with clear space between them, in
/// every theme, because `interaction.focus` and `interaction.selection` can be
/// the same color. This is an approved exception to the rule that a negative
/// `stroke.ring_offset` (Classic) draws the ring inside. The ring's space is
/// always reserved, so nothing moves.
///
/// **Scrolling.** Entries that do not fit scroll, and the list then narrows to
/// make room for the scrollbar. The focused entry comes into view when the
/// focus moves and when the height of the window changes. A selected entry
/// without the focus does not. Because of how iced buttons work, a finger drag
/// that starts on an entry does not scroll; a finger has the scrollbar.
///
/// ```no_run
/// use midgard::widget::{self, SidebarEntry};
/// use midgard::{Chrome, Icon, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     OpenPage(usize),
/// }
///
/// let t = Theme::default();
/// let pages = [("Network", Icon::Wifi), ("Bluetooth", Icon::Bluetooth)];
/// let entries = pages.map(|(title, icon)| SidebarEntry {
///     title: title.into(),
///     icon: Some(icon),
/// });
/// let open = 0;
/// let _sidebar =
///     widget::sidebar_list(&t, Chrome::Window, "pages", entries, Some(open), Message::OpenPage);
/// ```
pub fn sidebar_list<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    id: impl Into<Id>,
    entries: impl IntoIterator<Item = SidebarEntry<'a>>,
    selected: Option<usize>,
    on_select: impl Fn(usize) -> M + 'a,
) -> Element<'a, M> {
    let rows: Vec<_> = entries
        .into_iter()
        .enumerate()
        .map(|(i, entry)| row(t, cx, i, entry, selected == Some(i)))
        .collect();
    let count = rows.len();
    let gap = ring_gap(t);
    let ring = t.geometry.stroke.ring;
    let reach = gap + ring;
    let entries = Element::new(Entries {
        id: id.into(),
        count,
        selected: selected.filter(|i| *i < count),
        // One ring fits between two entries, clear of both.
        column: column(rows).spacing(gap + ring + gap).padding(reach).into(),
        ring: style::focus_border(t, cx, t.geometry.radius.row + reach),
        reach,
        on_select: Box::new(on_select),
    });
    let rail = t.sizes.progress_girth;
    let list = scrollable(entries)
        .direction(Direction::Vertical(
            // With a spacing, the scrollbar does not lie over the entries.
            Scrollbar::new()
                .width(rail)
                .scroller_width(rail)
                .spacing(t.sizes.gap_tight),
        ))
        .width(Fill)
        .height(Fill)
        .style(style::scrollable::rest(t, cx));
    // The padding keeps the entries clear of the round corners.
    let sidebar = container(list)
        .width(t.sizes.window_sidebar)
        .height(Fill)
        .padding(t.sizes.pill_gap)
        .style(style::container::inset(t, cx));
    Element::new(KeepInView {
        sidebar: sidebar.into(),
    })
}

/// The clear space between an entry and its focus ring: `stroke.ring_offset`,
/// or the width of the ring where the theme draws rings inside. Both built-in
/// themes have one color for `focus` and `selection`, so a ring that touched
/// the fill of the selected entry would not show.
fn ring_gap(t: &Theme) -> f32 {
    let stroke = t.geometry.stroke;
    if stroke.ring_offset > 0.0 {
        stroke.ring_offset
    } else {
        stroke.ring
    }
}

/// One entry, which sends its index when it is pressed.
fn row<'a>(
    t: &Theme,
    cx: Chrome,
    index: usize,
    entry: SidebarEntry<'a>,
    selected: bool,
) -> Element<'a, usize> {
    let g = t.ground(cx);
    let tint = if selected {
        g.interaction.on_selection
    } else {
        g.text.primary
    };
    let glyph = entry
        .icon
        .map(|kind| icon(t, kind, t.sizes.icon_row, tint.into_iced()));
    let title = Title {
        content: one_line(entry.title),
        font: font(t, TypeRole::Body),
        size: t.typography.role(TypeRole::Body).size,
        min_width: 0.0,
        max_width: f32::INFINITY,
    };
    let content = Row::new()
        .push(glyph)
        .push(Element::new(title))
        .spacing(t.sizes.pill_gap)
        .align_y(Center);
    button(centered(content))
        .width(Fill)
        .height(t.sizes.list_row)
        .padding([0.0, PADDINGS.strip[1]])
        .style(style::button::list_row(t, cx, selected, false))
        .on_press(index)
        .into()
}

/// The entries, with the keyboard focus on one of them.
struct Entries<'a, M> {
    id: Id,
    count: usize,
    /// Always the index of an entry.
    selected: Option<usize>,
    /// The entries, one button each.
    column: Element<'a, usize>,
    ring: Border,
    /// How far the ring reaches out from its entry.
    reach: f32,
    on_select: Box<dyn Fn(usize) -> M + 'a>,
}

/// The keyboard focus of [`Entries`].
#[derive(Default)]
struct Focus {
    focused: bool,
    /// The entry with the focus, while the list has it.
    entry: usize,
    /// Where the focus starts.
    start: usize,
    /// The focus moved, and [`KeepInView`] has not scrolled to it yet.
    moved: bool,
}

impl Focus {
    fn move_to(&mut self, entry: usize) {
        self.focused = true;
        self.entry = entry;
        self.moved = true;
    }
}

impl Focusable for Focus {
    fn is_focused(&self) -> bool {
        self.focused
    }

    fn focus(&mut self) {
        if !self.focused {
            self.move_to(self.start);
        }
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl<M> Entries<'_, M> {
    /// Fits the focus to the entries of this view.
    fn sync(&self, focus: &mut Focus) {
        focus.start = self.selected.unwrap_or(0);
        if self.count == 0 {
            focus.unfocus();
        } else if focus.focused && focus.entry >= self.count {
            focus.move_to(self.count - 1);
        }
    }

    /// The outer edge of the ring round `entry`.
    fn ring_bounds(&self, layout: Layout<'_>, entry: usize) -> Option<Rectangle> {
        let row = layout.child(0).children().nth(entry)?;
        Some(row.bounds().expand(self.reach))
    }

    /// Answers a key press while the list has the focus.
    fn press_key(&self, focus: &mut Focus, key: &Key, repeat: bool, shell: &mut Shell<'_, M>) {
        let last = self.count - 1;
        let entry = match key {
            Key::Named(Named::ArrowUp) => focus.entry.saturating_sub(1),
            Key::Named(Named::ArrowDown) => (focus.entry + 1).min(last),
            Key::Named(Named::Home) => 0,
            Key::Named(Named::End) => last,
            Key::Named(Named::Enter | Named::Space) => {
                // A key held down chooses once.
                if !repeat {
                    shell.publish((self.on_select)(focus.entry));
                }
                shell.capture_event();
                return;
            }
            _ => return,
        };
        focus.move_to(entry);
        shell.capture_event();
        shell.request_redraw();
    }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Entries<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Focus>()
    }

    fn state(&self) -> tree::State {
        let mut focus = Focus::default();
        self.sync(&mut focus);
        tree::State::new(focus)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.column)]
    }

    fn diff(&self, tree: &mut Tree) {
        self.sync(tree.state.downcast_mut());
        tree.diff_children(std::slice::from_ref(&self.column));
    }

    fn size(&self) -> Size<Length> {
        self.column.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let column = self
            .column
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        layout::Node::with_children(column.size(), vec![column])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let focus = tree.state.downcast_mut::<Focus>();
        // With no entry, the focus would not show.
        if self.count > 0 {
            operation.focusable(Some(&self.id), layout.bounds(), focus);
        }
        if let Some(ring) = self.ring_bounds(layout, focus.entry) {
            operation.custom(Some(&self.id), ring, focus);
        }
        operation.traverse(&mut |operation| {
            self.column.as_widget_mut().operate(
                &mut tree.children[0],
                layout.child(0),
                renderer,
                operation,
            );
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
        let mut pressed = Vec::new();
        let mut buttons = Shell::new(&mut pressed);
        self.column.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.child(0),
            cursor,
            renderer,
            clipboard,
            &mut buttons,
            viewport,
        );
        let chosen = Cell::new(None);
        shell.merge(buttons, |entry| {
            chosen.set(Some(entry));
            (self.on_select)(entry)
        });

        let focus = tree.state.downcast_mut::<Focus>();
        if let Some(entry) = chosen.get() {
            focus.move_to(entry);
            shell.request_redraw();
        }
        if !focus.focused || shell.is_event_captured() {
            return;
        }
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat,
            ..
        }) = event
        {
            if modifiers.is_empty() {
                self.press_key(focus, key, *repeat, shell);
            }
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
        self.column.as_widget().mouse_interaction(
            &tree.children[0],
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
        self.column.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.child(0),
            cursor,
            viewport,
        );
        let focus = tree.state.downcast_ref::<Focus>();
        if !focus.focused {
            return;
        }
        if let Some(bounds) = self.ring_bounds(layout, focus.entry) {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: self.ring,
                    ..renderer::Quad::default()
                },
                iced::Color::TRANSPARENT,
            );
        }
    }
}

/// The sidebar round [`Entries`]. A widget cannot scroll the scrollable that
/// it is in, so this one, on the outside, does it with an [`Operation`].
struct KeepInView<'a, M> {
    sidebar: Element<'a, M>,
}

/// The height that [`KeepInView`] was laid out with.
#[derive(Default)]
struct Height {
    now: f32,
    /// The height changed, so the focused entry may be out of view.
    changed: bool,
}

impl<M> KeepInView<'_, M> {
    /// Scrolls to the focused entry if the focus moved, or in any case when
    /// `always`. Returns whether it scrolled.
    fn follow(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        always: bool,
    ) -> bool {
        let mut find = FindFocus {
            always,
            view: None,
            entry: None,
        };
        let sidebar = self.sidebar.as_widget_mut();
        sidebar.operate(tree, layout, renderer, &mut find);
        let distance = find.distance();
        if distance != 0.0 {
            sidebar.operate(tree, layout, renderer, &mut ScrollBy(distance));
        }
        distance != 0.0
    }
}

/// Finds the visible part of the list and the focused entry with its ring.
struct FindFocus {
    /// Look for the entry even when the focus did not move.
    always: bool,
    view: Option<Rectangle>,
    entry: Option<Rectangle>,
}

impl FindFocus {
    /// How far to scroll to show the entry. One that does not fit shows its
    /// top.
    fn distance(&self) -> f32 {
        let (Some(view), Some(entry)) = (self.view, self.entry) else {
            return 0.0;
        };
        let above = entry.y - view.y;
        let below = entry.y + entry.height - (view.y + view.height);
        if above < 0.0 {
            above
        } else {
            below.min(above).max(0.0)
        }
    }
}

impl Operation for FindFocus {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.view = Some(bounds + translation);
    }

    fn custom(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(focus) = state.downcast_mut::<Focus>() {
            let moved = std::mem::take(&mut focus.moved);
            if focus.focused && (moved || self.always) {
                self.entry = Some(bounds);
            }
        }
    }
}

/// Scrolls the list down by this distance.
struct ScrollBy(f32);

impl Operation for ScrollBy {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        _translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        let offset = AbsoluteOffset { x: 0.0, y: self.0 };
        state.scroll_by(offset, bounds, content_bounds);
    }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for KeepInView<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Height>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Height::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.sidebar)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.sidebar));
    }

    fn size(&self) -> Size<Length> {
        self.sidebar.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let sidebar = self
            .sidebar
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let size = sidebar.size();
        let height = tree.state.downcast_mut::<Height>();
        height.changed |= height.now != size.height;
        height.now = size.height;
        layout::Node::with_children(size, vec![sidebar])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let (tree, layout) = (&mut tree.children[0], layout.child(0));
        self.sidebar
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
        // The operation may have given the list the focus.
        self.follow(tree, layout, renderer, false);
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
        let (inner, inside) = (&mut tree.children[0], layout.child(0));
        self.sidebar.as_widget_mut().update(
            inner, event, inside, cursor, renderer, clipboard, shell, viewport,
        );
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. })
                if !cursor.is_over(layout.bounds()) =>
            {
                self.sidebar.as_widget_mut().operate(
                    inner,
                    inside,
                    renderer,
                    &mut focusable::unfocus::<()>(),
                );
                shell.request_redraw();
            }
            // Before each frame, and at once after a key.
            Event::Window(window::Event::RedrawRequested(_)) | Event::Keyboard(_) => {
                let height = tree.state.downcast_mut::<Height>();
                let changed = std::mem::take(&mut height.changed);
                if self.follow(inner, inside, renderer, changed) {
                    shell.request_redraw();
                }
            }
            _ => {}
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
        self.sidebar.as_widget().mouse_interaction(
            &tree.children[0],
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
        self.sidebar.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.child(0),
            cursor,
            viewport,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use iced::advanced::clipboard;
    use iced::advanced::renderer::Headless;
    use iced::advanced::widget::operation::{self, Outcome};
    use iced::keyboard::key;
    use iced::widget::{row as line, text_input};
    use iced::Point;

    use crate::style::every_theme_and_chrome;
    use crate::widget::tab_bar::shown_title;

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Select(usize),
        Typed,
    }

    const LONG: &str = "A page with a very long name that no sidebar could show in full";
    const ROOM: Size = Size::new(400.0, 300.0);

    /// A sidebar at the left of the room, over the software renderer. A text
    /// field stands on each side of it in the Tab order.
    struct App {
        theme: Theme,
        cx: Chrome,
        count: usize,
        selected: Option<usize>,
        room: Size,
        element: Element<'static, Msg>,
        tree: Tree,
        node: layout::Node,
        renderer: iced::Renderer,
        captured: bool,
    }

    fn build(
        t: &Theme,
        cx: Chrome,
        count: usize,
        selected: Option<usize>,
    ) -> Element<'static, Msg> {
        let entries = (0..count).map(|i| SidebarEntry {
            title: if i == 1 {
                LONG.into()
            } else {
                format!("Page {i}").into()
            },
            icon: (i % 2 == 0).then_some(Icon::Monitor),
        });
        let field = |id| text_input("", "").id(id).on_input(|_| Msg::Typed).width(40);
        line![
            sidebar_list(t, cx, "pages", entries, selected, Msg::Select),
            field("before"),
            field("after"),
        ]
        .into()
    }

    impl App {
        fn new(t: &Theme, cx: Chrome, count: usize, selected: Option<usize>) -> Self {
            let mut theme = t.clone();
            // iced's embedded face, so widths do not depend on the machine.
            theme.typography.families.ui = "Fira Sans".to_owned();
            let renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
                iced::Font::DEFAULT,
                iced::Pixels(16.0),
                Some("tiny-skia"),
            ))
            .expect("the software renderer needs no display");
            let element = build(&theme, cx, count, selected);
            let mut app = Self {
                tree: Tree::new(element.as_widget()),
                element,
                theme,
                cx,
                count,
                selected,
                room: ROOM,
                node: layout::Node::default(),
                renderer,
                captured: false,
            };
            app.lay_out();
            app.redraw();
            app
        }

        fn plain(count: usize, selected: Option<usize>) -> Self {
            Self::new(&Theme::default(), Chrome::Window, count, selected)
        }

        fn lay_out(&mut self) {
            let limits = layout::Limits::new(Size::ZERO, self.room);
            self.node =
                self.element
                    .as_widget_mut()
                    .layout(&mut self.tree, &self.renderer, &limits);
        }

        /// What the app does after a message: a new view over the old tree.
        fn show(&mut self, count: usize, selected: Option<usize>) {
            (self.count, self.selected) = (count, selected);
            self.element = build(&self.theme, self.cx, count, selected);
            self.tree.diff(self.element.as_widget());
            self.lay_out();
            self.redraw();
        }

        fn resize(&mut self, height: f32) {
            self.room.height = height;
            self.lay_out();
            self.redraw();
        }

        fn redraw(&mut self) {
            let now = std::time::Instant::now();
            let event = Event::Window(iced::window::Event::RedrawRequested(now));
            assert_eq!(self.send(event, None), []);
        }

        fn send(&mut self, event: Event, at: Option<Point>) -> Vec<Msg> {
            let mut messages = Vec::new();
            let mut shell = Shell::new(&mut messages);
            self.element.as_widget_mut().update(
                &mut self.tree,
                &event,
                Layout::new(&self.node),
                at.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available),
                &self.renderer,
                &mut clipboard::Null,
                &mut shell,
                &Rectangle::with_size(self.room),
            );
            self.captured = shell.is_event_captured();
            messages
        }

        fn press(&mut self, named: key::Named) -> Vec<Msg> {
            self.press_with(named, keyboard::Modifiers::empty(), false)
        }

        fn press_with(
            &mut self,
            named: key::Named,
            modifiers: keyboard::Modifiers,
            repeat: bool,
        ) -> Vec<Msg> {
            let key = keyboard::Key::Named(named);
            let event = Event::Keyboard(keyboard::Event::KeyPressed {
                key: key.clone(),
                modified_key: key,
                physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                location: keyboard::Location::Standard,
                modifiers,
                text: None,
                repeat,
            });
            self.send(event, None)
        }

        fn click(&mut self, at: Point) -> Vec<Msg> {
            let button = mouse::Button::Left;
            let mut got = self.send(Event::Mouse(mouse::Event::ButtonPressed(button)), Some(at));
            got.extend(self.send(Event::Mouse(mouse::Event::ButtonReleased(button)), Some(at)));
            self.redraw();
            got
        }

        /// Runs an operation as iced's runtime does, with those it chains.
        fn operate<T: 'static>(&mut self, operation: impl Operation<T> + 'static) -> Option<T> {
            let mut next: Box<dyn Operation<T>> = Box::new(operation);
            loop {
                self.element.as_widget_mut().operate(
                    &mut self.tree,
                    Layout::new(&self.node),
                    &self.renderer,
                    &mut operation::black_box(next.as_mut()),
                );
                match next.finish() {
                    Outcome::None => return None,
                    Outcome::Some(value) => return Some(value),
                    Outcome::Chain(chained) => next = chained,
                }
            }
        }

        fn tab(&mut self) {
            self.operate(focusable::focus_next::<()>());
        }

        /// The focused stop, and how many stops there are.
        fn stops(&mut self) -> (Option<usize>, usize) {
            let count = self.operate(focusable::count()).expect("a count");
            (count.focused, count.total)
        }

        fn focus_list(&mut self) {
            self.operate(focusable::focus::<()>("pages".into()));
        }

        /// The offset and the bounds of the scrolling part.
        fn scroll(&mut self) -> (f32, Rectangle) {
            struct Read(Option<(f32, Rectangle)>);
            impl Operation<(f32, Rectangle)> for Read {
                fn traverse(
                    &mut self,
                    operate: &mut dyn FnMut(&mut dyn Operation<(f32, Rectangle)>),
                ) {
                    operate(self);
                }
                fn scrollable(
                    &mut self,
                    _id: Option<&Id>,
                    bounds: Rectangle,
                    _content: Rectangle,
                    translation: Vector,
                    _state: &mut dyn operation::Scrollable,
                ) {
                    self.0 = Some((translation.y, bounds));
                }
                fn finish(&self) -> Outcome<(f32, Rectangle)> {
                    self.0.map_or(Outcome::None, Outcome::Some)
                }
            }
            self.operate(Read(None)).expect("the list scrolls")
        }

        /// Where entry `i` is on screen.
        fn entry(&mut self, i: usize) -> Rectangle {
            let (offset, view) = self.scroll();
            let t = &self.theme;
            let (ring, gap) = (t.geometry.stroke.ring, ring_gap(t));
            let inset = ring + gap;
            // row > sidebar > container > scrollable > entries
            let content = &self.node.children()[0].children()[0].children()[0].children()[0];
            Rectangle {
                x: view.x + inset,
                y: view.y + inset + i as f32 * (t.sizes.list_row + ring + 2.0 * gap) - offset,
                width: content.size().width - 2.0 * inset,
                height: t.sizes.list_row,
            }
        }

        /// Whether entry `i` shows whole, with the space of its ring.
        fn in_view(&mut self, i: usize) -> bool {
            let inset = self.theme.geometry.stroke.ring + ring_gap(&self.theme);
            let entry = self.entry(i).expand(inset);
            let view = self.scroll().1;
            entry.y >= view.y && entry.y + entry.height <= view.y + view.height
        }

        fn draw(&mut self, at: Option<Point>) -> Shot {
            let now = std::time::Instant::now();
            self.send(Event::Window(iced::window::Event::RedrawRequested(now)), at);
            let ground = self.theme.ground(self.cx).surface.base.into_iced();
            // Drop what the last picture drew.
            self.renderer.reset(Rectangle::with_size(self.room));
            self.element.as_widget().draw(
                &self.tree,
                &mut self.renderer,
                &iced::Theme::Dark,
                &renderer::Style {
                    text_color: iced::Color::WHITE,
                },
                Layout::new(&self.node),
                at.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available),
                &Rectangle::with_size(self.room),
            );
            let size = Size::new(self.room.width as u32, self.room.height as u32);
            Shot(self.renderer.screenshot(size, 1.0, ground))
        }

        /// The entries with a whole ring round them on screen: its color on all
        /// four sides, with clear space inside it.
        fn ringed(&mut self) -> Vec<usize> {
            let shot = self.draw(None);
            let t = self.theme.clone();
            let g = t.ground(self.cx);
            let focus = g.interaction.focus.into_iced().into_rgba8();
            let sunken = g.surface.sunken.over(g.surface.base);
            let sunken = sunken.into_iced().into_rgba8();
            let gap = ring_gap(&t);
            assert!(t.geometry.stroke.ring >= 2.0);
            (0..self.count)
                .filter(|i| {
                    let r = self.entry(*i);
                    if !self.in_view(*i) {
                        return false;
                    }
                    let c = r.center();
                    // From the entry's edge outward: the gap, then the ring.
                    let sides = [
                        (Point::new(c.x, r.y - 1.0), Vector::new(0.0, -1.0)),
                        (Point::new(c.x, r.y + r.height), Vector::new(0.0, 1.0)),
                        (Point::new(r.x - 1.0, c.y), Vector::new(-1.0, 0.0)),
                        (Point::new(r.x + r.width, c.y), Vector::new(1.0, 0.0)),
                    ];
                    let on = sides
                        .iter()
                        .filter(|(edge, out)| {
                            let at = |d: f32| shot.at(*edge + *out * d);
                            (0..2).all(|d| at(gap + d as f32) == focus)
                                && (0..gap as usize).all(|d| close(at(d as f32), sunken))
                        })
                        .count();
                    on == 4
                })
                .collect()
        }
    }

    /// Whether two pixels are the same but for the rounding of a blend.
    fn close(a: [u8; 4], b: [u8; 4]) -> bool {
        a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2)
    }

    struct Shot(Vec<u8>);

    impl Shot {
        fn at(&self, p: Point) -> [u8; 4] {
            let i = (p.y as usize * ROOM.width as usize + p.x as usize) * 4;
            self.0[i..i + 4].try_into().expect("four channels")
        }
    }

    use key::Named::{ArrowDown, ArrowUp, End, Enter, Home, Space, Tab};

    #[test]
    fn the_list_is_one_tab_stop() {
        let mut app = App::plain(20, Some(3));
        assert_eq!(app.stops(), (None, 3));
        app.tab();
        assert_eq!(app.stops(), (Some(0), 3));
        app.press(ArrowDown);
        app.tab();
        assert_eq!(app.stops(), (Some(1), 3), "Tab leaves from any entry");
        assert_eq!(app.ringed(), [] as [usize; 0]);
        app.operate(focusable::focus_previous::<()>());
        assert_eq!(app.stops(), (Some(0), 3));
        app.press(Tab);
        assert!(!app.captured, "the app moves the focus on Tab");
    }

    #[test]
    fn focus_starts_at_the_selected_entry_or_the_first() {
        for (selected, first) in [(Some(3), 3), (None, 0), (Some(99), 0)] {
            let mut app = App::plain(5, selected);
            app.tab();
            assert_eq!(app.press(Enter), [Msg::Select(first)]);
            // The entry the arrows left does not come back.
            app.press(End);
            app.tab();
            app.focus_list();
            assert_eq!(app.press(Enter), [Msg::Select(first)]);
        }
    }

    #[test]
    fn the_keys_move_the_focus_and_only_enter_and_space_choose() {
        let mut app = App::plain(4, None);
        app.tab();
        for (key, now) in [
            (ArrowUp, 0),
            (ArrowDown, 1),
            (ArrowDown, 2),
            (ArrowUp, 1),
            (End, 3),
            (ArrowDown, 3),
            (Home, 0),
        ] {
            assert_eq!(app.press(key), [], "{key:?} chooses nothing");
            assert!(app.captured, "{key:?}");
            assert_eq!(app.press(Enter), [Msg::Select(now)], "{key:?}");
            assert!(app.captured);
            assert_eq!(app.press(Space), [Msg::Select(now)], "{key:?}");
            assert!(app.captured);
        }
    }

    #[test]
    fn a_held_key_moves_on_but_chooses_once() {
        let mut app = App::plain(4, None);
        app.tab();
        let none = keyboard::Modifiers::empty();
        app.press_with(ArrowDown, none, true);
        assert_eq!(app.press_with(Enter, none, true), []);
        assert_eq!(app.press_with(Space, none, true), []);
        assert_eq!(app.press(Enter), [Msg::Select(1)]);
    }

    #[test]
    fn keys_do_nothing_without_the_focus_or_with_a_modifier() {
        let mut app = App::plain(4, Some(0));
        for key in [ArrowUp, ArrowDown, Home, End, Enter, Space] {
            assert_eq!(app.press(key), []);
            assert!(!app.captured, "{key:?}");
        }
        app.tab();
        for key in [ArrowDown, End, Enter, Space] {
            assert_eq!(app.press_with(key, keyboard::Modifiers::CTRL, false), []);
            assert!(!app.captured, "{key:?}");
        }
        assert_eq!(app.press(Enter), [Msg::Select(0)]);
    }

    #[test]
    fn a_click_chooses_an_entry_and_moves_the_focus_to_it() {
        let mut app = App::plain(20, Some(0));
        for i in [2, 0, 1] {
            let at = app.entry(i).center();
            assert_eq!(app.click(at), [Msg::Select(i)]);
            assert_eq!(app.ringed(), [i]);
            assert_eq!(app.stops(), (Some(0), 3));
        }
        // On another widget, the focus goes there.
        app.click(Point::new(220.0, 5.0));
        assert_eq!(app.stops(), (Some(1), 3));
        assert_eq!(app.ringed(), [] as [usize; 0]);
    }

    #[test]
    fn a_tap_chooses_an_entry() {
        let mut app = App::plain(4, None);
        let (id, position) = (touch::Finger(0), app.entry(2).center());
        let down = Event::Touch(touch::Event::FingerPressed { id, position });
        let up = Event::Touch(touch::Event::FingerLifted { id, position });
        assert_eq!(app.send(down, Some(position)), []);
        assert_eq!(app.send(up, Some(position)), [Msg::Select(2)]);
    }

    #[test]
    fn a_long_list_scrolls_with_the_focus_both_ways() {
        for (t, cx) in every_theme_and_chrome() {
            let mut app = App::new(&t, cx, 20, None);
            app.tab();
            assert_eq!(app.scroll().0, 0.0);
            for i in 1..20 {
                app.press(ArrowDown);
                assert!(app.in_view(i), "down to {i}");
            }
            assert!(app.scroll().0 > 0.0);
            assert_eq!(app.ringed(), [19]);
            for i in (0..19).rev() {
                app.press(ArrowUp);
                assert!(app.in_view(i), "up to {i}");
            }
            assert_eq!(app.scroll().0, 0.0);
            app.press(End);
            assert!(app.in_view(19));
            app.press(Home);
            assert_eq!(app.scroll().0, 0.0);
        }
    }

    #[test]
    fn focus_brings_an_entry_that_was_out_of_view_into_view() {
        let mut app = App::plain(20, Some(15));
        assert!(!app.in_view(15));
        app.tab();
        assert!(app.in_view(15));
        assert_eq!(app.ringed(), [15]);
    }

    #[test]
    fn the_focused_entry_stays_in_view_in_a_lower_window() {
        let mut app = App::plain(20, Some(4));
        app.tab();
        assert_eq!(app.scroll().0, 0.0);
        app.resize(150.0);
        assert!(app.in_view(4));
        // Without the focus, nothing moves.
        let mut app = App::plain(20, Some(4));
        app.resize(150.0);
        assert_eq!(app.scroll().0, 0.0);
    }

    #[test]
    fn the_wheel_scrolls_and_the_focus_does_not_pull_it_back() {
        let mut app = App::plain(20, None);
        app.tab();
        let delta = mouse::ScrollDelta::Pixels { x: 0.0, y: -400.0 };
        let at = Point::new(60.0, 60.0);
        app.send(
            Event::Mouse(mouse::Event::WheelScrolled { delta }),
            Some(at),
        );
        app.redraw();
        assert_eq!(app.scroll().0, 400.0);
        app.press(ArrowDown);
        assert!(app.in_view(1));
    }

    #[test]
    fn an_empty_list_draws_and_is_no_tab_stop() {
        let mut app = App::plain(0, Some(0));
        app.draw(None);
        assert_eq!(app.stops(), (None, 2));
        app.focus_list();
        assert_eq!(app.press(Enter), []);
        assert_eq!(app.press(ArrowDown), []);
        assert!(!app.captured);
    }

    #[test]
    fn a_list_that_gets_shorter_keeps_the_focus_on_an_entry() {
        let mut app = App::plain(20, None);
        app.tab();
        app.press(End);
        app.show(3, None);
        assert_eq!(app.ringed(), [2]);
        assert_eq!(app.press(Enter), [Msg::Select(2)]);
        app.show(0, None);
        assert_eq!(app.stops(), (None, 2));
        app.show(3, None);
        assert_eq!(
            app.stops(),
            (None, 3),
            "the focus was lost with the entries"
        );
    }

    #[test]
    fn a_new_selection_leaves_the_focus_where_it_is() {
        let mut app = App::plain(5, Some(0));
        app.tab();
        app.press(ArrowDown);
        app.press(ArrowDown);
        app.show(5, Some(4));
        assert_eq!(app.ringed(), [2]);
    }

    #[test]
    fn the_ring_is_whole_and_clear_of_the_selection() {
        for (t, cx) in every_theme_and_chrome() {
            for selected in [None, Some(0), Some(1), Some(2)] {
                let mut app = App::new(&t, cx, 5, selected);
                assert_eq!(app.ringed(), [] as [usize; 0], "no ring at rest");
                app.focus_list();
                for i in [0, 1, 2] {
                    app.press(Home);
                    for _ in 0..i {
                        app.press(ArrowDown);
                    }
                    assert_eq!(app.ringed(), [i], "{} {cx:?} {selected:?}", t.name);
                }
            }
        }
    }

    #[test]
    fn the_selected_entry_has_the_selection_and_hover_the_neutral_fill() {
        for (t, cx) in every_theme_and_chrome() {
            let g = *t.ground(cx);
            let base = g.surface.sunken.over(g.surface.base);
            let mut app = App::new(&t, cx, 5, Some(0));
            // Off the text, and off the round corners.
            let end = |r: Rectangle| Point::new(r.x + r.width - 22.0, r.y + 4.0);
            let (first, last) = (app.entry(0), app.entry(4));
            let pixel = |c: midgard_theme::Color| c.into_iced().into_rgba8();
            let shot = app.draw(None);
            assert!(close(shot.at(end(first)), pixel(g.interaction.selection)));
            assert!(close(shot.at(end(last)), pixel(base)));
            assert!(close(shot.at(Point::new(100.0, 2.0)), pixel(base)));
            let shot = app.draw(Some(last.center()));
            let hover = g.fill.subtle.over(base);
            assert!(close(shot.at(end(last)), pixel(hover)));
            let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
            app.send(press, Some(last.center()));
            let shot = app.draw(Some(last.center()));
            let pressed = g.fill.default.over(base);
            assert!(close(shot.at(end(last)), pixel(pressed)));
        }
    }

    #[test]
    fn the_sidebar_has_its_token_width_and_cuts_a_long_title() {
        for count in [2, 20] {
            let mut app = App::plain(count, None);
            let sidebar = app.node.children()[0].size();
            let width = app.theme.sizes.window_sidebar;
            assert_eq!(sidebar, Size::new(width, ROOM.height));
            fn titles(
                tree: &Tree,
                tag: iced::advanced::widget::tree::Tag,
                out: &mut Vec<(String, f32)>,
            ) {
                if tree.tag == tag {
                    out.push(shown_title(tree));
                }
                for child in &tree.children {
                    titles(child, tag, out);
                }
            }
            let tag = {
                let title = Title {
                    content: "".into(),
                    font: iced::Font::DEFAULT,
                    size: 1.0,
                    min_width: 0.0,
                    max_width: 1.0,
                };
                Tree::new(&title as &dyn iced::advanced::Widget<(), iced::Theme, iced::Renderer>)
                    .tag
            };
            let mut shown = Vec::new();
            titles(&app.tree, tag, &mut shown);
            assert_eq!(shown.len(), count);
            assert_eq!(shown[0].0, "Page 0");
            assert!(shown[1].0.ends_with('…'), "{:?}", shown[1].0);
            assert!(shown[1].1 <= app.entry(1).width - 2.0 * PADDINGS.strip[1]);
        }
    }
}
