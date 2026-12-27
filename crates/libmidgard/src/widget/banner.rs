//! A message inside a page: [`banner`].

use std::borrow::Cow;

use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{layout, mouse, renderer, Clipboard, Layout, Shell, Widget};
use iced::keyboard::key::Named;
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{button, container, text as text_widget, Space};
use iced::{Center, Element, Event, Fill, Length, Point, Rectangle, Shrink, Size};
use midgard_theme::{Chrome, Theme, TypeRole, PADDINGS};

use super::focus::{focus_stop, RowMark};
use super::text::{self, TextTier};
use crate::convert::{ui_font, ColorExt};
use crate::icon::{icon, Icon};
use crate::style;
use crate::style::container::BannerStatus;

impl BannerStatus {
    /// The mark: a shape of its own for each status.
    fn icon(self) -> Icon {
        match self {
            BannerStatus::Info => Icon::Info,
            BannerStatus::Success => Icon::Check,
            BannerStatus::Warning => Icon::TriangleAlert,
            BannerStatus::Danger => Icon::OctagonAlert,
        }
    }
}

/// What a [`banner`] says and offers. The words are all the app's: the banner
/// adds none.
#[derive(Debug, Clone)]
pub struct Banner<'a, M> {
    /// The icon and the color.
    pub status: BannerStatus,
    /// The message. Write it so that it reads right without the color.
    pub text: Cow<'a, str>,
    /// The label of the action button, and what the button sends.
    pub action: Option<(Cow<'a, str>, M)>,
    /// What the dismiss button sends. Without a message there is no such
    /// button.
    pub on_dismiss: Option<M>,
}

/// A message inside a page, such as a save that failed: an icon for the
/// status, the text, and an optional action button and dismiss button.
///
/// It takes the width that it is given. Give it about 200 px or more: below
/// that the text gets almost no room beside the dismiss button. The ground and the edge are
/// [`style::container::banner`]. The icon is in the status color, at
/// `sizes.icon_row`, and its shape is different for each status. The text is
/// `Body` in `text.primary`, and it wraps, a word that is too long for a line
/// too. The action is a [`style::button::rest`] and the dismiss button an X
/// icon on a [`style::button::bare`]; neither takes a status color. Both are at
/// least `sizes.hit_target_touch` tall.
///
/// **Layout.** The action is between the text and the dismiss button. Where
/// that would leave the text less than a third of the banner, the action goes
/// under the text.
///
/// **Keyboard.** Each button is a [`focus_stop`](super::focus_stop). Tab
/// reaches them in the order in which they are drawn: the action first, or the
/// dismiss button where the action is under the text. A new layout leaves the
/// focus on its button. Enter or Space presses it. A banner without buttons takes no
/// focus, and so does the text. In
/// [`keep_focus_in_view`](super::keep_focus_in_view), the page shows all of a
/// banner whose button gets the focus.
///
/// **State.** The app decides when the banner shows. A banner whose status,
/// text or action label changes is a new message: its buttons lose the focus,
/// so that a key meant for the old message does not answer the new one.
///
/// **After a dismiss** the focused button is gone, and nothing has the focus.
/// If the message was about a field, give it the focus in `update`, with
/// `iced::widget::operation::focus(id)`. Otherwise leave it: the next Tab
/// starts at the first stop of the window, and so does `focus_next()`. Keep
/// the place of the banner in the view, with an empty `Space` when there is
/// no banner: iced keeps the state of a widget by its place, so the widgets
/// after a removed one can lose theirs.
///
/// A column with spacing puts that spacing on both sides of an empty `Space`,
/// which leaves a double gap. To avoid it, give the column no spacing and give
/// each banner the gap itself, as the padding of a `container` round it.
///
/// ```no_run
/// use midgard::widget::{self, Banner, BannerStatus};
/// use midgard::{Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     Retry,
///     Dismiss,
/// }
///
/// let t = Theme::default();
/// let _banner = widget::banner(
///     &t,
///     Chrome::Window,
///     Banner {
///         status: BannerStatus::Danger,
///         text: "Your settings could not be saved".into(),
///         action: Some(("Try again".into(), Message::Retry)),
///         on_dismiss: Some(Message::Dismiss),
///     },
/// );
/// ```
pub fn banner<'a, M: Clone + 'a>(t: &Theme, cx: Chrome, banner: Banner<'a, M>) -> Element<'a, M> {
    let status = banner.status;
    let label = banner.action.as_ref().map(|(label, _)| label.to_string());
    let line = t.typography.line_height;
    let size = t.typography.role(TypeRole::Body).size;
    let target = t.sizes.hit_target_touch;

    let tint = status.color(t, cx).into_iced();
    let mark = icon(t, status.icon(), t.sizes.icon_row, tint);

    let words = text::role(
        t,
        cx,
        TypeRole::Body,
        TextTier::Primary,
        banner.text.clone(),
    )
    .line_height(LineHeight::Relative(line))
    .width(Fill)
    .wrapping(Wrapping::WordOrGlyph);

    let action = banner.action.map(|(label, message)| {
        let label = text_widget(label)
            .font(ui_font(t))
            .size(size)
            .line_height(LineHeight::Relative(line))
            .wrapping(Wrapping::WordOrGlyph);
        // One line gives the touch height, and more lines grow the button.
        let ends = ((target - size * line) / 2.0).max(0.0);
        let button = button(label)
            .padding([ends, PADDINGS.pill_button[1]])
            .style(style::button::rest(t, cx))
            .on_press(message.clone());
        stop(t, cx, button, message)
    });

    let dismiss = banner.on_dismiss.map(|message| {
        let tint = t.ground(cx).text.secondary.into_iced();
        let glyph = icon(t, Icon::X, t.sizes.icon_row, tint);
        let glyph = container(glyph).width(Fill).height(Fill);
        let button = button(glyph.align_x(Center).align_y(Center))
            .width(target)
            .height(target)
            .padding(0)
            .style(style::button::bare(t, cx))
            .on_press(message.clone());
        stop(t, cx, button, message)
    });

    let none = || Element::new(Space::new());
    let has = [action.is_some(), dismiss.is_some()];
    let parts = [
        mark.into(),
        words.into(),
        action.unwrap_or_else(none),
        dismiss.unwrap_or_else(none),
    ];
    let content = Element::new(Parts {
        parts,
        message: Shown {
            status,
            text: banner.text.into_owned(),
            action: label,
        },
        has,
        icon: t.sizes.icon_row,
        line: size * line,
        gap: t.sizes.pill_gap,
    });
    container(content)
        .width(Fill)
        .padding(t.sizes.pill_gap)
        .style(style::container::banner(t, cx, status))
        .into()
}

/// `button` as a focus stop that sends `message` on Enter and Space.
fn stop<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    button: impl Into<Element<'a, M>>,
    message: M,
) -> Element<'a, M> {
    focus_stop(t, cx, button, move |key| {
        matches!(key, Named::Enter | Named::Space).then(|| message.clone())
    })
}

const MARK: usize = 0;
const WORDS: usize = 1;
const ACTION: usize = 2;
const DISMISS: usize = 3;

/// The icon, the text and the buttons. A button that the banner does not have
/// keeps its place as an empty part, so the other one never takes its state.
struct Parts<'a, M> {
    parts: [Element<'a, M>; 4],
    message: Shown,
    /// Whether there is an action and a dismiss button.
    has: [bool; 2],
    icon: f32,
    /// The height of one line of the text.
    line: f32,
    gap: f32,
}

/// The message that the state of the buttons belongs to.
#[derive(Clone)]
struct Shown {
    status: BannerStatus,
    text: String,
    /// The label of the action button.
    action: Option<String>,
}

impl Shown {
    /// Whether `next` is a new message. An action that comes or goes is not
    /// one; another label is.
    fn replaced_by(&self, next: &Shown) -> bool {
        let relabelled = matches!((&self.action, &next.action), (Some(a), Some(b)) if a != b);
        self.status != next.status || self.text != next.text || relabelled
    }
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for Parts<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Shown>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(self.message.clone())
    }

    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let shown = tree.state.downcast_mut::<Shown>();
        let new = shown.replaced_by(&self.message);
        *shown = self.message.clone();
        if new {
            tree.children = self.children();
        }
        tree.diff_children(&self.parts);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Fill, Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let Size { width, height } = limits.max();
        let [has_action, has_dismiss] = self.has;
        let (icon, line, gap) = (self.icon, self.line, self.gap);
        let mut lay_out = |part: usize, width: f32| {
            let limits = layout::Limits::new(Size::ZERO, Size::new(width.max(0.0), height));
            self.parts[part]
                .as_widget_mut()
                .layout(&mut tree.children[part], renderer, &limits)
        };
        let mark = lay_out(MARK, width);
        let dismiss = lay_out(DISMISS, width);
        let action = lay_out(ACTION, width);
        let start = icon + gap;
        let end = if has_dismiss {
            dismiss.size().width + gap
        } else {
            0.0
        };
        let beside = width - start - end - action.size().width - gap;
        let under = has_action && beside < width / 3.0;
        let room = if has_action && !under {
            beside
        } else {
            width - start - end
        };
        let words = lay_out(WORDS, room);

        // The height of the buttons that stand beside the text.
        let mut buttons = dismiss.size().height;
        if !under {
            buttons = buttons.max(action.size().height);
        }
        // A short text is in the middle of the buttons, a long one starts at
        // their top.
        let words_y = ((buttons - words.size().height) / 2.0).max(0.0);
        let mut bottom = buttons.max(words_y + words.size().height);
        let dismiss_x = width - dismiss.size().width;
        let action_at = if under {
            // Under the text, or from the edge where it is too wide for that.
            let x = start.min(width - action.size().width).max(0.0);
            let at = Point::new(x, bottom + gap);
            bottom = at.y + action.size().height;
            at
        } else {
            Point::new(width - end - action.size().width, 0.0)
        };
        let mark_y = words_y + (line - icon) / 2.0;
        layout::Node::with_children(
            Size::new(width, bottom),
            vec![
                mark.move_to(Point::new(0.0, mark_y.max(0.0))),
                words.move_to(Point::new(start, words_y)),
                action.move_to(action_at),
                dismiss.move_to(Point::new(dismiss_x, 0.0)),
            ],
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.custom(None, layout.bounds(), &mut RowMark);
        // The order of the Tab key is the order in which the parts are drawn:
        // an action under the text comes after the dismiss button.
        let top = |part: usize| layout.child(part).position().y;
        let mut order = [MARK, WORDS, ACTION, DISMISS];
        if top(ACTION) > top(DISMISS) {
            order.swap(ACTION, DISMISS);
        }
        operation.traverse(&mut |operation| {
            for part in order {
                self.parts[part].as_widget_mut().operate(
                    &mut tree.children[part],
                    layout.child(part),
                    renderer,
                    operation,
                );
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
        for ((part, tree), layout) in self
            .parts
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            part.as_widget_mut().update(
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
        self.parts
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((part, tree), layout)| {
                part.as_widget()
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
        for ((part, tree), layout) in self.parts.iter().zip(&tree.children).zip(layout.children()) {
            part.as_widget()
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use iced::keyboard::{key::Named, Modifiers};
    use iced::widget::{column, scrollable, Space};
    use iced::{Fill, Point, Rectangle, Size};

    use crate::convert::ColorExt;
    use crate::style::every_theme_and_chrome;
    use crate::widget::keep_focus_in_view;
    use crate::widget::testing::{embedded_face, App};

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Retry,
        Dismiss,
    }

    const CX: Chrome = Chrome::Window;
    const SHORT: &str = "Could not save";
    const LONG: &str = "Your settings could not be saved because the file is read only, \
        so the change is lost when you close this window";
    const WORD: &str =
        "/home/someone/.config/niri/averyveryverylongfilenamewithoutanyplacetobreakitat.kdl";
    const ALL: [BannerStatus; 4] = [
        BannerStatus::Info,
        BannerStatus::Success,
        BannerStatus::Warning,
        BannerStatus::Danger,
    ];

    fn theme() -> Theme {
        embedded_face(&Theme::default())
    }

    fn make(
        t: &Theme,
        cx: Chrome,
        status: BannerStatus,
        text: &'static str,
        action: bool,
        dismiss: bool,
    ) -> Element<'static, Msg> {
        banner(
            t,
            cx,
            Banner {
                status,
                text: text.into(),
                action: action.then(|| ("Retry".into(), Msg::Retry)),
                on_dismiss: dismiss.then_some(Msg::Dismiss),
            },
        )
    }

    fn full(text: &'static str) -> Element<'static, Msg> {
        make(&theme(), CX, BannerStatus::Danger, text, true, true)
    }

    fn app(element: Element<'static, Msg>) -> App<Msg> {
        App::new(Size::new(600.0, 400.0), element)
    }

    fn text_bounds(app: &mut App<Msg>, text: &str) -> Rectangle {
        let texts = app.seen().texts;
        texts.iter().find(|(s, _)| s == text).expect("the text").1
    }

    #[test]
    fn tab_reaches_the_action_and_then_the_dismiss_button() {
        let mut app = app(full(SHORT));
        assert_eq!(app.stops(), (None, 2));
        assert_eq!(app.press(Named::Enter), [], "no focus, no key");
        for (stop, message) in [(0, Msg::Retry), (1, Msg::Dismiss)] {
            app.tab();
            assert_eq!(app.stops(), (Some(stop), 2));
            for key in [Named::Enter, Named::Space] {
                assert_eq!(app.press(key), std::slice::from_ref(&message));
                assert!(app.captured);
                assert_eq!(app.press_with(key, Modifiers::empty(), true), []);
                assert_eq!(app.press_with(key, Modifiers::CTRL, false), []);
            }
            assert_eq!(app.press(Named::ArrowDown), []);
            assert!(!app.captured);
        }
        app.shift_tab();
        assert_eq!(app.stops(), (Some(0), 2));
    }

    #[test]
    fn a_banner_has_only_the_stops_of_its_buttons() {
        let t = theme();
        for (action, dismiss) in [(false, false), (true, false), (false, true)] {
            let mut app = app(make(&t, CX, BannerStatus::Info, SHORT, action, dismiss));
            assert_eq!(app.stops().1, usize::from(action) + usize::from(dismiss));
        }
    }

    #[test]
    fn a_click_and_a_tap_press_the_buttons() {
        let mut app = app(full(SHORT));
        let stops = app.seen().stops;
        for (at, message) in stops.iter().zip([Msg::Retry, Msg::Dismiss]) {
            assert_eq!(app.click(at.center()), std::slice::from_ref(&message));
            assert_eq!(app.tap(at.center()), [message]);
        }
        let words = text_bounds(&mut app, SHORT);
        assert_eq!(app.click(words.center()), []);
    }

    #[test]
    fn the_buttons_are_touch_sized() {
        for (t, cx) in every_theme_and_chrome() {
            let t = embedded_face(&t);
            let mut app = app(make(&t, cx, BannerStatus::Info, SHORT, true, true));
            let stops = app.seen().stops;
            let size = t.sizes.hit_target_touch;
            assert!(
                stops.iter().all(|b| b.height >= size && b.width >= size),
                "{stops:?}"
            );
        }
    }

    #[test]
    fn a_long_text_wraps_and_everything_stays_inside() {
        for (t, cx) in every_theme_and_chrome() {
            let t = embedded_face(&t);
            for text in [LONG, WORD] {
                for width in [280.0, 400.0, 900.0] {
                    let element = make(&t, cx, BannerStatus::Warning, text, true, true);
                    let mut app = App::new(Size::new(width, 2000.0), element);
                    let whole = app.node.bounds();
                    assert_eq!(whole.width, width);
                    let seen = app.seen();
                    let words = text_bounds(&mut app, text);
                    for b in seen.stops.iter().chain([&words]) {
                        assert!(
                            b.x >= 0.0 && b.x + b.width <= width + 0.5,
                            "{b:?} in {width}"
                        );
                        assert!(b.y >= 0.0 && b.y + b.height <= whole.height + 0.5, "{b:?}");
                    }
                    assert!(seen.stops.iter().all(|b| !b.intersects(&words)), "{width}");
                    assert!(words.width >= width / 3.0 - 0.5, "room to read: {words:?}");
                    if width < 900.0 {
                        assert!(words.height > 25.0, "wrapped: {words:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_action_goes_under_the_text_when_there_is_no_room_beside_it() {
        let t = theme();
        let mut app = App::new(Size::new(600.0, 400.0), full(SHORT));
        let wide = app.seen().stops;
        assert_eq!(wide[0].center_y(), wide[1].center_y());
        assert!(wide[0].x + wide[0].width <= wide[1].x);
        assert!(wide[1].x + wide[1].width >= 600.0 - t.sizes.pill_gap - 0.5);

        app.resize(Size::new(200.0, 400.0));
        let narrow = app.seen().stops;
        let words = text_bounds(&mut app, SHORT);
        let (dismiss, action) = (narrow[0], narrow[1]);
        assert!(action.y >= words.y + words.height);
        assert!(action.y >= dismiss.y + dismiss.height);
        assert_eq!(dismiss.y, t.sizes.pill_gap);
        assert!(dismiss.x + dismiss.width <= 200.0);
    }

    #[test]
    fn a_long_action_label_wraps_inside_the_banner() {
        let t = theme();
        let element = banner(
            &t,
            CX,
            Banner {
                status: BannerStatus::Info,
                text: SHORT.into(),
                action: Some((LONG.into(), Msg::Retry)),
                on_dismiss: None,
            },
        );
        let mut app = App::new(Size::new(280.0, 2000.0), element);
        let button = app.seen().stops[0];
        let label = text_bounds(&mut app, LONG);
        assert!(
            button.x >= 0.0 && button.x + button.width <= 280.0,
            "{button:?}"
        );
        assert!(button.y <= label.y && button.y + button.height >= label.y + label.height);
    }

    #[test]
    fn each_status_has_a_shape_of_its_own() {
        let icons = ALL.map(BannerStatus::icon);
        for (i, icon) in icons.iter().enumerate() {
            assert!(!icons[i + 1..].contains(icon), "{icon:?}");
        }
    }

    /// The pixel that a flat fill of `color` gives.
    fn pixel(color: iced::Color) -> [u8; 4] {
        color.into_rgba8()
    }

    #[test]
    fn the_edge_is_in_the_status_color_and_the_buttons_are_not() {
        for (t, cx) in every_theme_and_chrome() {
            let t = embedded_face(&t);
            let g = t.ground(cx);
            let statuses = [
                g.status.info,
                g.status.success,
                g.status.warning,
                g.status.danger,
            ];
            let ground = g.surface.base.into_iced();
            for (status, color) in ALL.into_iter().zip(statuses) {
                let color = pixel(color.into_iced());
                let mut app = app(make(&t, cx, status, SHORT, true, true));
                let whole = app.node.bounds();
                let stops = app.seen().stops;
                app.tab();
                for hover in [None, Some(stops[0].center()), Some(stops[1].center())] {
                    let shot = app.draw(ground, hover);
                    assert_eq!(shot.at(Point::new(0.0, whole.center_y())), color);
                    for stop in &stops {
                        for y in stop.y as usize..(stop.y + stop.height) as usize {
                            for x in stop.x as usize..(stop.x + stop.width) as usize {
                                let at = Point::new(x as f32, y as f32);
                                assert_ne!(shot.at(at), color, "{status:?} at {at:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_focus_ring_shows_on_both_buttons_in_every_theme() {
        for (t, cx) in every_theme_and_chrome() {
            let t = embedded_face(&t);
            let g = t.ground(cx);
            let focus = pixel(g.interaction.focus.into_iced());
            let ground = g.surface.base.into_iced();
            let mut app = app(make(&t, cx, BannerStatus::Info, SHORT, true, true));
            let stops = app.seen().stops;
            // The two outer rows of pixels at the middle of the top edge.
            let edge = |app: &mut App<Msg>, stop: Rectangle| {
                let shot = app.draw(ground, None);
                [0.0, 1.0].map(|d| shot.at(Point::new(stop.center_x(), stop.y + d)))
            };
            for (i, stop) in stops.iter().copied().enumerate() {
                assert!(!edge(&mut app, stop).contains(&focus));
                app.tab();
                assert_eq!(edge(&mut app, stop), [focus, focus], "stop {i}");
            }
        }
    }

    #[test]
    fn another_banner_in_the_same_place_does_not_inherit_the_focus() {
        let t = theme();
        let mut app = app(full(SHORT));
        app.tab();
        app.tab();
        app.show(full(SHORT));
        assert_eq!(app.stops(), (Some(1), 2), "the same banner keeps it");
        app.show(full(LONG));
        assert_eq!(app.stops(), (None, 2));
        assert_eq!(app.press(Named::Enter), []);
        app.tab();
        app.show(make(&t, CX, BannerStatus::Info, LONG, true, true));
        assert_eq!(app.stops(), (None, 2));
    }

    #[test]
    fn a_banner_with_another_action_label_is_a_new_message() {
        let t = theme();
        let labeled = |label: &'static str| {
            banner(
                &t,
                CX,
                Banner {
                    status: BannerStatus::Danger,
                    text: SHORT.into(),
                    action: Some((label.into(), Msg::Retry)),
                    on_dismiss: Some(Msg::Dismiss),
                },
            )
        };
        for tabs in [1, 2] {
            let mut app = app(labeled("Retry"));
            for _ in 0..tabs {
                app.tab();
            }
            app.show(labeled("Delete the file"));
            assert_eq!(app.stops(), (None, 2), "{tabs}");
            assert_eq!(app.press(Named::Enter), [], "{tabs}");
        }
    }

    #[test]
    fn tab_follows_what_is_drawn_and_the_focus_stays_on_its_button() {
        let narrow = Size::new(200.0, 400.0);
        let wide = Size::new(600.0, 400.0);
        let mut app = App::new(narrow, full(SHORT));
        for message in [Msg::Dismiss, Msg::Retry] {
            app.tab();
            assert_eq!(app.press(Named::Enter), [message]);
        }
        // The action has the focus, below and then beside.
        for (room, stop) in [(wide, 0), (narrow, 1)] {
            app.resize(room);
            assert_eq!(app.stops(), (Some(stop), 2));
            assert_eq!(app.press(Named::Enter), [Msg::Retry]);
        }
        app.shift_tab();
        assert_eq!(app.press(Named::Enter), [Msg::Dismiss]);
        app.resize(wide);
        assert_eq!(app.stops(), (Some(1), 2));
        assert_eq!(app.press(Named::Enter), [Msg::Dismiss]);
    }

    #[test]
    fn an_action_that_goes_away_does_not_leave_the_focus_on_dismiss() {
        let t = theme();
        let mut app = app(full(SHORT));
        app.tab();
        app.show(make(&t, CX, BannerStatus::Danger, SHORT, false, true));
        assert_eq!(app.stops(), (None, 1));
    }

    #[test]
    fn the_whole_banner_of_a_focused_button_comes_into_view() {
        let page = column![
            Space::new().height(500),
            full(LONG),
            Space::new().height(500)
        ];
        let page = keep_focus_in_view(scrollable(page).width(Fill).height(Fill));
        let mut app = App::new(Size::new(280.0, 300.0), page);
        app.tab();
        let seen = app.seen();
        let offset = seen.scrolls[0].1;
        let words = text_bounds(&mut app, LONG);
        let action = seen.stops[0];
        assert!(words.y - offset >= 0.0, "{words:?} at {offset}");
        assert!(action.y + action.height - offset <= 300.5);
    }
}
