//! The window tab bar: [`tab_bar`] and its [`TabSpec`].
//!
//! Two small widgets make it work without any state in the consumer:
//! `Closable` shows a tab's close button while the pointer is over the tab,
//! and `Title` cuts a title by its measured width.

use std::borrow::Cow;

use iced::advanced::text as advanced_text;
use iced::advanced::text::paragraph::Plain;
use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{layout, mouse, renderer, Clipboard, Layout, Shell, Widget};
use iced::alignment::{self, Horizontal};
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::text::Wrapping;
use iced::widget::{button, container, row, scrollable, stack, Id, Row, Space};
use iced::{touch, Element, Event, Fill, Length, Pixels, Rectangle, Size};
use midgard_theme::{Chrome, Theme, TypeRole, PADDINGS};

use super::centered;
use crate::convert::{font, ColorExt};
use crate::icon::{icon, Icon};
use crate::marquee::longest_cut;
use crate::style;
use crate::style::tab::TabState;

/// One tab of a [`tab_bar`].
#[derive(Debug, Clone)]
pub struct TabSpec<'a, M> {
    /// The title. It stays on one line, and what does not fit ends in `…`.
    pub title: Cow<'a, str>,
    /// Whether this is the open tab. A tab bar has one.
    pub active: bool,
    /// Whether this tab has the keyboard focus. iced buttons do not track
    /// focus, so the consumer does.
    pub focused: bool,
    /// Sent when the tab is pressed anywhere but on its close button.
    pub on_select: M,
    /// Sent by the close button. A tab with `None` has no close button.
    pub on_close: Option<M>,
}

/// A window's tab bar: the tabs in a row, then a new-tab button.
///
/// A tab ([`style::tab::tab`]) is `sizes.list_row` tall and as wide as its
/// title needs, from `sizes.tab_min_width` to `sizes.tab_max_width`. A longer
/// title ends in one `…`. The new-tab button follows the last tab.
///
/// **Overflow.** When the tabs do not fit the width that the parent offers,
/// they scroll sideways and the new-tab button stays in view at the end. The
/// scrollbar has a strip of `sizes.progress_girth` of its own under the tabs,
/// which is there with or without a scrollbar, so the bar never changes
/// height. `id` names the scrolling part. After you add a tab, bring it into
/// view with `iced::widget::operation::snap_to_end(id)`: the bar does not
/// scroll to the active tab by itself. Give each tab bar in a window its own
/// `id`.
///
/// The scrollbar, a sideways wheel or touchpad movement, and Shift with the
/// wheel scroll the tabs. Two things do not, because of how iced works: a plain
/// vertical wheel, and a finger drag that starts on a tab. A finger has only
/// the scrollbar.
///
/// **The close button** shows on the active tab and on the tab under the
/// pointer. Its space is always reserved, so a title never moves. It is as
/// tall as the tab and captures its own press, so closing a tab does not also
/// select it. A tap with a finger on a tab that is not active always selects
/// the tab, wherever the finger lands, even when the pointer rests on that tab
/// and its close button shows. A second tap can then close it.
///
/// **Keyboard.** Track focus yourself, and set [`TabSpec::focused`] or
/// `new_focused` to draw the ring. The close button takes no focus of its
/// own: let a key close the focused tab.
///
/// ```no_run
/// use midgard::widget::{self, TabSpec};
/// use midgard::{Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     Select(usize),
///     Close(usize),
///     New,
/// }
///
/// let t = Theme::default();
/// let open = 0;
/// let tabs = ["Home", "Pictures"].into_iter().enumerate().map(|(i, title)| TabSpec {
///     title: title.into(),
///     active: i == open,
///     focused: false,
///     on_select: Message::Select(i),
///     on_close: Some(Message::Close(i)),
/// });
/// let _bar = widget::tab_bar(&t, Chrome::Window, "tabs", tabs, false, Message::New);
/// ```
pub fn tab_bar<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    id: impl Into<Id>,
    tabs: impl IntoIterator<Item = TabSpec<'a, M>>,
    new_focused: bool,
    on_new: M,
) -> Element<'a, M> {
    let gap = t.sizes.gap_tight;
    let rail = t.sizes.progress_girth;
    let tabs = tabs.into_iter().map(|spec| tab(t, cx, spec));
    let strip = scrollable(Row::with_children(tabs).spacing(gap))
        .id(id)
        .direction(Direction::Horizontal(
            Scrollbar::new().width(rail).scroller_width(rail),
        ))
        .height(t.sizes.list_row + rail)
        .style(style::scrollable::rest(t, cx));

    let new_width = icon_target_width(t);
    let new = button(centered(icon(
        t,
        Icon::Plus,
        t.sizes.icon_row,
        t.ground(cx).text.secondary.into_iced(),
    )))
    .width(new_width)
    .height(t.sizes.list_row)
    .padding([0.0, PADDINGS.icon_button[1]])
    .style(style::tab::tab(t, cx, TabState::Rest, new_focused))
    .on_press(on_new);

    // A row gives its first child all the space there is, so long tabs would
    // push the button out. The padding keeps its place free, and the button
    // lies over the padding.
    stack![
        container(strip).padding(iced::padding::right(gap + new_width)),
        container(new).width(Fill).align_x(Horizontal::Right),
    ]
    .into()
}

/// The width of the close and new-tab buttons: an `icon_row` glyph in the
/// padding of an icon button.
fn icon_target_width(t: &Theme) -> f32 {
    t.sizes.icon_row + 2.0 * PADDINGS.icon_button[1]
}

fn tab<'a, M: Clone + 'a>(t: &Theme, cx: Chrome, spec: TabSpec<'a, M>) -> Element<'a, M> {
    let text = &t.ground(cx).text;
    let (state, tint) = if spec.active {
        (TabState::Active, text.primary)
    } else {
        (TabState::Rest, text.secondary)
    };
    let left = PADDINGS.pill_button[1];
    // The close button lies over this space.
    let right = if spec.on_close.is_some() {
        icon_target_width(t)
    } else {
        PADDINGS.pill_button[1]
    };
    let title = Title {
        content: one_line(spec.title),
        font: font(t, TypeRole::BodyStrong),
        size: t.typography.role(TypeRole::BodyStrong).size,
        min_width: t.sizes.tab_min_width - left - right,
        max_width: t.sizes.tab_max_width - left - right,
    };
    let base = button(centered(row![
        Space::new().width(left),
        Element::new(title),
        Space::new().width(right),
    ]))
    .height(t.sizes.list_row)
    .padding(0)
    .style(style::tab::tab(t, cx, state, spec.focused))
    .on_press(spec.on_select);

    let Some(on_close) = spec.on_close else {
        return base.into();
    };
    let close = button(centered(icon(
        t,
        Icon::X,
        t.sizes.icon_row,
        tint.into_iced(),
    )))
    .width(right)
    .height(Fill)
    .padding([0.0, PADDINGS.icon_button[1]])
    .style(style::tab::close(t, cx))
    .on_press(on_close);
    Element::new(Closable {
        base: base.into(),
        close: container(close)
            .width(Fill)
            .align_x(Horizontal::Right)
            .into(),
        always: spec.active,
    })
}

/// `title` with every line break and control character as a space: a file
/// name may hold them, and a tab has one line.
pub(super) fn one_line(title: Cow<'_, str>) -> Cow<'_, str> {
    let breaks = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    if title.contains(breaks) {
        Cow::Owned(title.replace(breaks, " "))
    } else {
        title
    }
}

/// A tab with its close button on top.
///
/// iced's own `hover` widget is close to this, but it passes a finger press
/// to the button that it does not show: a tap at the end of a resting tab
/// would close it.
struct Closable<'a, M> {
    base: Element<'a, M>,
    close: Element<'a, M>,
    /// Show the close button without the pointer.
    always: bool,
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Closable<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.base), Tree::new(&self.close)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.base, &self.close]);
    }

    fn size(&self) -> Size<Length> {
        self.base.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let [base_tree, close_tree] = &mut tree.children[..] else {
            unreachable!("two children");
        };
        let base = self
            .base
            .as_widget_mut()
            .layout(base_tree, renderer, limits);
        let size = base.size();
        let limits = layout::Limits::new(Size::ZERO, size);
        let close = self
            .close
            .as_widget_mut()
            .layout(close_tree, renderer, &limits);
        layout::Node::with_children(size, vec![base, close])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((child, tree), layout) in [&mut self.base, &mut self.close]
            .into_iter()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child
                .as_widget_mut()
                .operate(tree, layout, renderer, operation);
        }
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
        // A mouse press on the close button implies hover, so the button
        // shows. A finger lands without that, so on a resting tab it never
        // reaches the button, not even when the pointer has made it show.
        let selects_only =
            !self.always && matches!(event, Event::Touch(touch::Event::FingerPressed { .. }));
        // The close button first: a press that it captures is not the tab's.
        // The redraw that shows or hides it is the one that the tab requests
        // for its own hover, because the two share their bounds.
        for (i, child) in [(1, &mut self.close), (0, &mut self.base)] {
            if i == 1 && selects_only {
                continue;
            }
            child.as_widget_mut().update(
                &mut tree.children[i],
                event,
                layout.child(i),
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if shell.is_event_captured() {
                return;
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
        // The whole tab can be pressed, its close button included.
        self.base.as_widget().mouse_interaction(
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
        let shows_close = self.always || cursor.is_over(layout.bounds());
        for (i, child) in [&self.base, &self.close].into_iter().enumerate() {
            if i == 0 || shows_close {
                child.as_widget().draw(
                    &tree.children[i],
                    renderer,
                    theme,
                    style,
                    layout.child(i),
                    cursor,
                    viewport,
                );
            }
        }
    }
}

/// A tab's title: one line, as wide as the text needs within two bounds, and
/// cut with `…` by its measured width when it needs more. It takes the text
/// color of the button round it.
pub(super) struct Title<'a> {
    pub(super) content: Cow<'a, str>,
    pub(super) font: iced::Font,
    pub(super) size: f32,
    pub(super) min_width: f32,
    pub(super) max_width: f32,
}

/// The shaped text, kept between frames because shaping is the slow part.
#[derive(Default)]
pub(super) struct TitleState<P: advanced_text::Paragraph> {
    whole: Plain<P>,
    /// The cut title, when the whole one does not fit.
    cut: Option<Plain<P>>,
    /// The width that `cut` was made for.
    width: f32,
}

impl<P: advanced_text::Paragraph<Font = iced::Font>> TitleState<P> {
    pub(super) fn shown(&self) -> &Plain<P> {
        self.cut.as_ref().unwrap_or(&self.whole)
    }

    /// Fits `content` to a width of at least `min_width` and at most
    /// `max_width`, which wins. Returns the size that it takes.
    pub(super) fn fit(
        &mut self,
        content: &str,
        font: iced::Font,
        size: f32,
        min_width: f32,
        max_width: f32,
    ) -> Size {
        let text = advanced_text::Text {
            content,
            bounds: Size::INFINITE,
            size: Pixels(size),
            line_height: advanced_text::LineHeight::default(),
            font,
            align_x: advanced_text::Alignment::Default,
            align_y: alignment::Vertical::Top,
            shaping: advanced_text::Shaping::Advanced,
            wrapping: Wrapping::None,
        };
        let changed = self.whole.update(text);
        let whole = self.whole.min_bounds();
        let width = whole.width.max(min_width).min(max_width);
        if changed || self.width != width {
            self.cut = (whole.width > width).then(|| longest_cut(text, width));
            self.width = width;
        }
        Size::new(width, whole.height)
    }
}

impl<M, Theme, Renderer> Widget<M, Theme, Renderer> for Title<'_>
where
    Renderer: advanced_text::Renderer<Font = iced::Font>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<TitleState<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(TitleState::<Renderer::Paragraph> {
            whole: Plain::default(),
            cut: None,
            width: 0.0,
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<TitleState<Renderer::Paragraph>>();
        let max_width = self.max_width.min(limits.max().width);
        layout::Node::new(state.fit(
            &self.content,
            self.font,
            self.size,
            self.min_width,
            max_width,
        ))
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.text(None, layout.bounds(), &self.content);
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if let Some(clip) = bounds.intersection(viewport) {
            let state = tree.state.downcast_ref::<TitleState<Renderer::Paragraph>>();
            renderer.fill_paragraph(
                state.shown().raw(),
                bounds.position(),
                style.text_color,
                clip,
            );
        }
    }
}

/// The text that the [`Title`] behind `tree` shows, and that text's width, for
/// the tests of the other widgets that use it.
#[cfg(test)]
pub(super) fn shown_title(tree: &Tree) -> (String, f32) {
    type Para = <iced::Renderer as advanced_text::Renderer>::Paragraph;
    let text = tree.state.downcast_ref::<TitleState<Para>>().shown();
    (text.content().to_owned(), text.min_bounds().width)
}

#[cfg(test)]
mod tests {
    use super::*;

    use iced::advanced::renderer::{self, Headless};
    use iced::advanced::{clipboard, Shell};
    use iced::{Point, Vector};

    use crate::style::every_theme_and_chrome;

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Msg {
        Select(usize),
        Close(usize),
        New,
    }

    const LONG: &str = "A folder with a very long name that no tab could ever show in full";

    /// `count` closable tabs, the first one active.
    fn tabs(titles: &[&'static str]) -> Vec<TabSpec<'static, Msg>> {
        titles
            .iter()
            .enumerate()
            .map(|(i, title)| TabSpec {
                title: (*title).into(),
                active: i == 0,
                focused: false,
                on_select: Msg::Select(i),
                on_close: Some(Msg::Close(i)),
            })
            .collect()
    }

    /// A laid-out tab bar over the software renderer.
    struct Bar {
        element: Element<'static, Msg>,
        tree: Tree,
        node: layout::Node,
        renderer: iced::Renderer,
    }

    const ROOM: Size = Size::new(800.0, 200.0);

    impl Bar {
        fn new(t: &Theme, cx: Chrome, tabs: Vec<TabSpec<'static, Msg>>) -> Self {
            Self::with_new_focused(t, cx, tabs, false)
        }

        fn with_new_focused(
            t: &Theme,
            cx: Chrome,
            tabs: Vec<TabSpec<'static, Msg>>,
            new_focused: bool,
        ) -> Self {
            // iced's embedded face (the `fira-sans` dev feature), so the
            // widths do not depend on the fonts of the machine.
            let mut t = t.clone();
            t.typography.families.ui = "Fira Sans".to_owned();
            let renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
                iced::Font::DEFAULT,
                iced::Pixels(16.0),
                Some("tiny-skia"),
            ))
            .expect("the software renderer needs no display");
            let mut element = tab_bar(&t, cx, "tabs", tabs, new_focused, Msg::New);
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

        /// The bounds of every tab, then of the new-tab button.
        fn targets(&self) -> (Vec<Rectangle>, Rectangle) {
            fn at(node: &layout::Node, path: &[usize], origin: Vector) -> (Rectangle, Vector) {
                let bounds = node.bounds() + origin;
                match path {
                    [] => (bounds, origin),
                    [first, rest @ ..] => at(
                        &node.children()[*first],
                        rest,
                        Vector::new(bounds.x, bounds.y),
                    ),
                }
            }
            // stack > container > scrollable > row
            let strip = [0, 0, 0];
            let row = &self.node.children()[0].children()[0].children()[0];
            let tabs = (0..row.children().len())
                .map(|i| at(&self.node, &[&strip[..], &[i]].concat(), Vector::ZERO).0)
                .collect();
            let new = at(&self.node, &[1, 0], Vector::ZERO).0;
            (tabs, new)
        }

        fn send(&mut self, event: Event, at: Point) -> Vec<Msg> {
            let mut messages = Vec::new();
            let mut shell = Shell::new(&mut messages);
            self.element.as_widget_mut().update(
                &mut self.tree,
                &event,
                Layout::new(&self.node),
                mouse::Cursor::Available(at),
                &self.renderer,
                &mut clipboard::Null,
                &mut shell,
                &Rectangle::with_size(ROOM),
            );
            messages
        }

        fn click(&mut self, at: Point) -> Vec<Msg> {
            let button = mouse::Button::Left;
            let mut got = self.send(Event::Mouse(mouse::Event::ButtonPressed(button)), at);
            got.extend(self.send(Event::Mouse(mouse::Event::ButtonReleased(button)), at));
            got
        }

        fn tap(&mut self, at: Point) -> Vec<Msg> {
            let id = touch::Finger(0);
            let position = at;
            let mut got = self.send(
                Event::Touch(touch::Event::FingerPressed { id, position }),
                at,
            );
            got.extend(self.send(
                Event::Touch(touch::Event::FingerLifted { id, position }),
                at,
            ));
            got
        }

        /// Draws the bar on `ground` with the pointer at `cursor`.
        fn draw(&mut self, ground: iced::Color, cursor: Option<Point>) -> Shot {
            let cursor = cursor.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
            let mut messages: Vec<Msg> = Vec::new();
            // Buttons take their status from the redraw event.
            self.element.as_widget_mut().update(
                &mut self.tree,
                &Event::Window(iced::window::Event::RedrawRequested(
                    std::time::Instant::now(),
                )),
                Layout::new(&self.node),
                cursor,
                &self.renderer,
                &mut clipboard::Null,
                &mut Shell::new(&mut messages),
                &Rectangle::with_size(ROOM),
            );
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
            Shot(self.renderer.screenshot(size, 1.0, ground))
        }
    }

    struct Shot(Vec<u8>);

    impl Shot {
        fn at(&self, x: f32, y: f32) -> [u8; 4] {
            let i = (y as usize * ROOM.width as usize + x as usize) * 4;
            self.0[i..i + 4].try_into().expect("four channels")
        }

        fn area(&self, r: Rectangle) -> Vec<[u8; 4]> {
            let mut out = Vec::new();
            for y in r.y as usize..(r.y + r.height) as usize {
                for x in r.x as usize..(r.x + r.width) as usize {
                    out.push(self.at(x as f32, y as f32));
                }
            }
            out
        }

        /// Whether `r` holds more than one color, as it does around a glyph.
        fn has_glyph(&self, r: Rectangle) -> bool {
            let area = self.area(r);
            area.iter().any(|p| *p != area[0])
        }
    }

    /// The box of the cross in a tab.
    fn cross(t: &Theme, tab: Rectangle) -> Rectangle {
        let side = t.sizes.icon_row;
        Rectangle::new(
            Point::new(
                tab.x + tab.width - PADDINGS.icon_button[1] - side,
                tab.center_y() - side / 2.0,
            ),
            Size::new(side, side),
        )
    }

    #[test]
    fn a_tab_grows_with_its_title_between_the_two_bounds() {
        for (t, cx) in every_theme_and_chrome() {
            for closable in [true, false] {
                let mut specs = tabs(&["a", "A middling title", LONG]);
                for spec in &mut specs {
                    spec.on_close = spec.on_close.filter(|_| closable);
                }
                let (tabs, _) = Bar::new(&t, cx, specs).targets();
                assert_eq!(tabs[0].width, t.sizes.tab_min_width);
                assert!(tabs[1].width > t.sizes.tab_min_width, "{tabs:?}");
                assert!(tabs[1].width < t.sizes.tab_max_width, "{tabs:?}");
                assert_eq!(tabs[2].width, t.sizes.tab_max_width);
                for tab in tabs {
                    assert_eq!(tab.height, t.sizes.list_row);
                }
            }
        }
    }

    #[test]
    fn active_focus_and_an_empty_title_do_not_move_the_tabs() {
        let t = Theme::default();
        let titles = ["Home", "Pictures from the summer", LONG, ""];
        let before = Bar::new(&t, Chrome::Window, tabs(&titles)).targets();
        let mut specs = tabs(&titles);
        specs[0].active = false;
        specs[1].active = true;
        specs[2].focused = true;
        assert_eq!(
            Bar::with_new_focused(&t, Chrome::Window, specs, true).targets(),
            before
        );
    }

    #[test]
    fn the_new_tab_button_follows_the_last_tab_and_stays_in_view() {
        for (t, cx) in every_theme_and_chrome() {
            let gap = t.sizes.gap_tight;
            let few = Bar::new(&t, cx, tabs(&["Home"]));
            let (tabs_few, new) = few.targets();
            assert_eq!(new.x, tabs_few[0].x + tabs_few[0].width + gap);
            assert_eq!(new.y, tabs_few[0].y);

            let many = Bar::new(&t, cx, tabs(&[LONG; 12]));
            let (tabs_many, new) = many.targets();
            assert!(tabs_many[11].x > ROOM.width, "the tabs overflow");
            assert!(tabs_many.iter().all(|tab| tab.y == tabs_many[0].y));
            assert_eq!(new.x + new.width, ROOM.width);
            assert_eq!(new.height, t.sizes.list_row);
            // Overflow does not change the height of the bar.
            assert_eq!(many.node.size().height, few.node.size().height);

            let (none, new) = Bar::new(&t, cx, Vec::new()).targets();
            assert!(none.is_empty());
            assert!(new.width > 0.0);
        }
    }

    #[test]
    fn a_click_selects_closes_or_opens_and_never_two_of_them() {
        let t = Theme::default();
        let mut bar = Bar::new(&t, Chrome::Window, tabs(&["Home", "Music"]));
        let (rects, new) = bar.targets();
        for (i, tab) in rects.into_iter().enumerate() {
            assert_eq!(
                bar.click(tab.position() + Vector::new(20.0, 10.0)),
                [Msg::Select(i)]
            );
            // The close button is as tall as the tab.
            let right = tab.x + tab.width - 5.0;
            for y in [tab.y + 1.0, tab.center_y(), tab.y + tab.height - 1.0] {
                assert_eq!(bar.click(Point::new(right, y)), [Msg::Close(i)]);
            }
        }
        assert_eq!(bar.click(new.center()), [Msg::New]);

        // Tabs that scroll under the new-tab button do not take its press.
        let mut bar = Bar::new(&t, Chrome::Window, tabs(&[LONG; 12]));
        let new = bar.targets().1;
        assert_eq!(bar.click(new.center()), [Msg::New]);
        let before = Point::new(new.x - 1.0, new.center_y());
        assert_eq!(bar.click(before), []);
    }

    #[test]
    fn a_tab_without_on_close_selects_over_its_whole_width() {
        let t = Theme::default();
        let mut specs = tabs(&["Home", "Music"]);
        specs[0].on_close = None;
        let mut bar = Bar::new(&t, Chrome::Window, specs);
        let tab = bar.targets().0[0];
        let right = Point::new(tab.x + tab.width - 5.0, tab.center_y());
        assert_eq!(bar.click(right), [Msg::Select(0)]);
        assert!(!bar
            .draw(iced::Color::BLACK, Some(right))
            .has_glyph(cross(&t, tab)));
    }

    /// A finger does not hover, so the cross of a resting tab is not on
    /// screen when it lands.
    #[test]
    fn a_tap_never_hits_a_close_button_that_is_not_shown() {
        let t = Theme::default();
        let mut bar = Bar::new(&t, Chrome::Window, tabs(&["Home", "Music"]));
        let (tabs, _) = bar.targets();
        assert_eq!(bar.tap(cross(&t, tabs[0]).center()), [Msg::Close(0)]);
        assert_eq!(bar.tap(cross(&t, tabs[1]).center()), [Msg::Select(1)]);
    }

    #[test]
    fn the_close_button_shows_on_the_active_and_the_hovered_tab() {
        for (t, cx) in every_theme_and_chrome() {
            let ground = t.ground(cx).surface.base.into_iced();
            let mut bar = Bar::new(&t, cx, tabs(&["Home", "Music"]));
            let (tabs, _) = bar.targets();
            let (active, resting) = (cross(&t, tabs[0]), cross(&t, tabs[1]));

            let shot = bar.draw(ground, None);
            assert!(shot.has_glyph(active));
            assert!(!shot.has_glyph(resting));

            // The pointer is over the title, not over the cross.
            let over_title = tabs[1].position() + Vector::new(20.0, 10.0);
            let shot = bar.draw(ground, Some(over_title));
            assert!(shot.has_glyph(active));
            assert!(shot.has_glyph(resting));
        }
    }

    #[test]
    fn the_focus_ring_is_whole_on_every_side() {
        let titles = ["Home", "Music"];
        for (t, cx) in every_theme_and_chrome() {
            let g = t.ground(cx);
            let ground = g.surface.base.into_iced();
            let ring = g.interaction.focus.into_iced().into_rgba8();
            for i in 0..3 {
                let mut specs = tabs(&titles);
                if let Some(spec) = specs.get_mut(i) {
                    spec.focused = true;
                }
                let mut bar = Bar::with_new_focused(&t, cx, specs, i == titles.len());
                let (tabs, new) = bar.targets();
                let r = *tabs.get(i).unwrap_or(&new);
                let shot = bar.draw(ground, None);
                let (right, bottom) = (r.x + r.width - 1.0, r.y + r.height - 1.0);
                for (x, y) in [
                    (r.center_x(), r.y),
                    (r.center_x(), bottom),
                    (r.x, r.center_y()),
                    (right, r.center_y()),
                ] {
                    assert_eq!(shot.at(x, y), ring, "{} {cx:?} {i} at {x} {y}", t.name);
                }
            }
        }
    }

    /// What a title shows in `width`, and the space it takes.
    fn shown(content: &'static str, min: f32, max: f32) -> (String, f32) {
        type Para = <iced::Renderer as advanced_text::Renderer>::Paragraph;
        let bar = Bar::new(&Theme::default(), Chrome::Window, Vec::new());
        let mut title = Title {
            content: one_line(content.into()),
            font: iced::Font::with_name("Fira Sans"),
            size: 13.5,
            min_width: min,
            max_width: max,
        };
        let mut tree = Tree::new(&title as &dyn Widget<(), iced::Theme, iced::Renderer>);
        let node = Widget::<(), iced::Theme, iced::Renderer>::layout(
            &mut title,
            &mut tree,
            &bar.renderer,
            &layout::Limits::new(Size::ZERO, Size::INFINITE),
        );
        let state = tree.state.downcast_ref::<TitleState<Para>>();
        let text = state.shown();
        assert!(text.min_bounds().width <= node.size().width);
        (text.content().to_owned(), node.size().width)
    }

    #[test]
    fn a_title_that_does_not_fit_ends_in_one_ellipsis() {
        assert_eq!(shown("Home", 66.0, 186.0), ("Home".to_owned(), 66.0));
        let (text, width) = shown(LONG, 66.0, 186.0);
        assert_eq!(width, 186.0);
        let head = text.strip_suffix('…').expect("ends in an ellipsis");
        assert!(LONG.starts_with(head) && head.len() > 15, "{text:?}");
    }

    #[test]
    fn a_title_stays_on_one_line() {
        assert_eq!(shown("two\nlines", 66.0, 186.0).0, "two lines");
        assert_eq!(shown("a\r\nb\u{2028}c\td", 66.0, 186.0).0, "a  b c d");
    }
}
