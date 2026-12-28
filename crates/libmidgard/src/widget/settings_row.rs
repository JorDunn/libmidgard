//! A row of a settings page, [`settings_row`], and a group of them,
//! [`settings_group`] and [`settings_group_with`].

use std::borrow::Cow;

use iced::advanced::widget::operation::focusable;
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{layout, mouse, overlay, renderer, Clipboard, Layout, Shell, Widget};
use iced::widget::text::Wrapping;
use iced::widget::{column, Column};
use iced::{
    keyboard, touch, window, Element, Event, Fill, Length, Point, Rectangle, Shrink, Size, Vector,
};
use midgard_theme::{Chrome, Theme, TypeRole, PADDINGS};

use super::focus::{pointer_for, RowMark};
use super::text::{self, TextTier};
use super::{hairline, heading};
use crate::convert::ColorExt;

/// The words of a [`settings_row`].
#[derive(Debug, Clone, Default)]
pub struct SettingsRow<'a> {
    /// The name of the setting.
    pub label: Cow<'a, str>,
    /// What the setting does, under the label.
    pub help: Option<Cow<'a, str>>,
    /// Why the setting cannot be changed now. With a reason, the row is
    /// disabled.
    pub disabled: Option<Cow<'a, str>>,
}

/// One setting: its label and an optional help line at the start, and the
/// control that changes it at the end.
///
/// `control` is any element. The row keeps no state and takes no keyboard
/// focus: the Tab key goes from control to control, in the order of the rows,
/// and each control has its own keys and focus ring. A control gets no key only
/// because the pointer is over it, as iced's slider otherwise does. iced gives the focus to
/// text fields only, so wrap any other control in
/// [`focus_stop`](super::focus_stop): **a slider without it answers no key in a
/// row**. Put the page in
/// [`keep_focus_in_view`](super::keep_focus_in_view), and it scrolls to the
/// focused control.
///
/// **Size.** The row takes the width that it is given and is at least
/// `sizes.list_row_touch` tall. The label is `BodyStrong` in `text.primary`,
/// the help `Secondary` in `text.secondary`. Both wrap, and the row grows. A
/// control that fills the width, such as a slider or a text field, gets half of
/// the row. Any other control keeps its own width, and the text gets the rest.
/// Where that is less than a third of the row, the control goes under the text
/// instead, so it never leaves the window.
///
/// **Form fields.** A text field, a pick list and a field with a unit or step
/// buttons are all `sizes.field_height` tall and `width(Fill)`, so each is as
/// wide as the others. [`text_field`](super::text_field) lines up by itself.
/// Put [`stop_room`](super::stop_room) round a text field of your own, which
/// has no focus stop, so that its edges line up with theirs.
///
/// **Disabled.** With a reason in [`SettingsRow::disabled`], the label and the
/// help are `text.disabled`, and the reason stands under them in
/// `text.secondary`. The control then gets no pointer, key or focus. The row
/// cannot dim it, so also give the control its own disabled look where iced has
/// one: a toggler without `on_toggle`, a button without `on_press`,
/// [`text_field_disabled`](super::text_field_disabled). A slider, a pick list and a segmented row have none, and
/// keep their usual look.
///
/// ```no_run
/// use midgard::widget::{self, SettingsRow};
/// use midgard::{Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     Reset,
/// }
///
/// let (t, cx) = (Theme::default(), Chrome::Window);
/// let reset = widget::pill_button(&t, cx, "Reset", Some(Message::Reset), false);
/// let row = widget::settings_row(
///     &t,
///     cx,
///     SettingsRow {
///         label: "Window layout".into(),
///         help: Some("Puts every window back where it was".into()),
///         ..SettingsRow::default()
///     },
///     reset,
/// );
/// let _group = widget::settings_group(&t, cx, "Windows", [row]);
/// ```
pub fn settings_row<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    row: SettingsRow<'a>,
    control: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let disabled = row.disabled.is_some();
    let dim = t.ground(cx).text.disabled.into_iced();
    let mut label = text::role(t, cx, TypeRole::BodyStrong, TextTier::Primary, row.label);
    let mut help = row.help.map(|help| text::secondary(t, cx, help));
    if disabled {
        label = label.color(dim);
        help = help.map(|help| help.color(dim));
    }
    let reason = row.disabled.map(|reason| text::secondary(t, cx, reason));
    // A word that is too long for the line breaks too.
    let wrap = |line: iced::widget::Text<'a>| line.width(Fill).wrapping(Wrapping::WordOrGlyph);
    let words = column![wrap(label)]
        .push(help.map(wrap))
        .push(reason.map(wrap))
        .spacing(t.sizes.gap_tight);
    Element::new(Row {
        parts: [words.into(), control.into()],
        disabled,
        min_height: t.sizes.list_row_touch,
        padding: PADDINGS.strip[0],
        gap: t.sizes.island_gap,
    })
}

/// The words of a row and its control.
struct Row<'a, M> {
    parts: [Element<'a, M>; 2],
    disabled: bool,
    min_height: f32,
    /// Above and below.
    padding: f32,
    /// Between the words and the control.
    gap: f32,
}

const WORDS: usize = 0;
const CONTROL: usize = 1;

impl<M> Widget<M, iced::Theme, iced::Renderer> for Row<'_, M> {
    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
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
        let fills = self.parts[CONTROL].as_widget().size().width.is_fill();
        let mut lay_out = |part: usize, width: f32| {
            let limits = layout::Limits::new(Size::ZERO, Size::new(width.max(0.0), height));
            self.parts[part]
                .as_widget_mut()
                .layout(&mut tree.children[part], renderer, &limits)
        };
        let most = if fills {
            (width - self.gap) / 2.0
        } else {
            width
        };
        let control = lay_out(CONTROL, most);
        let rest = width - self.gap - control.size().width;
        let padding = self.padding;

        if rest < width / 3.0 {
            let words = lay_out(WORDS, width);
            let top = padding + words.size().height + self.gap;
            let bottom = top + control.size().height + padding;
            return layout::Node::with_children(
                Size::new(width, bottom),
                vec![
                    words.move_to(Point::new(0.0, padding)),
                    control.move_to(Point::new(0.0, top)),
                ],
            );
        }

        let words = lay_out(WORDS, rest);
        let content = words.size().height.max(control.size().height);
        let height = (content + 2.0 * padding).max(self.min_height);
        let middle = |part: &layout::Node| (height - part.size().height) / 2.0;
        let (words_y, control_y) = (middle(&words), middle(&control));
        let control_x = width - control.size().width;
        layout::Node::with_children(
            Size::new(width, height),
            vec![
                words.move_to(Point::new(0.0, words_y)),
                control.move_to(Point::new(control_x, control_y)),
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
        let live = if self.disabled { WORDS } else { CONTROL };
        operation.traverse(&mut |operation| {
            for part in WORDS..=live {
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
        let control = self.parts[CONTROL].as_widget_mut();
        let (tree, layout) = (&mut tree.children[CONTROL], layout.child(CONTROL));
        if !self.disabled {
            let cursor = pointer_for(event, cursor);
            control.update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
            return;
        }
        // The control may have had the focus, the pointer, a press or a
        // modifier key when the row became disabled. Let it see the end of
        // them, and drop what it says.
        control.operate(tree, layout, renderer, &mut focusable::unfocus::<()>());
        if matches!(
            event,
            Event::Window(window::Event::RedrawRequested(_))
                | Event::Keyboard(keyboard::Event::ModifiersChanged(_))
                | Event::Mouse(mouse::Event::ButtonReleased(_))
                | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. })
        ) {
            control.update(
                tree,
                event,
                layout,
                mouse::Cursor::Unavailable,
                renderer,
                &mut iced::advanced::clipboard::Null,
                &mut Shell::new(&mut Vec::new()),
                viewport,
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
        if self.disabled {
            return mouse::Interaction::default();
        }
        self.parts[CONTROL].as_widget().mouse_interaction(
            &tree.children[CONTROL],
            layout.child(CONTROL),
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
        let cursor = if self.disabled {
            mouse::Cursor::Unavailable
        } else {
            cursor
        };
        for part in [WORDS, CONTROL] {
            self.parts[part].as_widget().draw(
                &tree.children[part],
                renderer,
                theme,
                style,
                layout.child(part),
                cursor,
                viewport,
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        if self.disabled {
            return None;
        }
        self.parts[CONTROL].as_widget_mut().overlay(
            &mut tree.children[CONTROL],
            layout.child(CONTROL),
            renderer,
            viewport,
            translation,
        )
    }
}

/// The words over a [`settings_group_with`]. Each part is optional, and an
/// empty string is the same as `None`.
#[derive(Debug, Clone, Default)]
pub struct SettingsGroup<'a> {
    /// The name of the group, in its
    /// [`section_heading`](super::section_heading).
    pub title: Option<Cow<'a, str>>,
    /// What the settings of the group are for, under the title.
    pub help: Option<Cow<'a, str>>,
}

/// Settings that belong together: a
/// [`section_heading`](super::section_heading) and the rows under it, with a
/// [`hairline`](super::hairline) between two rows.
///
/// `rows` are [`settings_row`]s, in the order of the Tab key.
///
/// An empty `title` gives no heading: the group is its rows alone. For a help
/// text under the title, use [`settings_group_with`].
pub fn settings_group<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    title: &'a str,
    rows: impl IntoIterator<Item = Element<'a, M>>,
) -> Element<'a, M> {
    let group = SettingsGroup {
        title: Some(title.into()),
        help: None,
    };
    settings_group_with(t, cx, group, rows)
}

/// A [`settings_group`] whose title is optional and that can say what it is
/// for.
///
/// The title is over the help, and both are over the rows. Both wrap inside the
/// width of the group, also inside a long word. With neither, the group is its
/// rows alone and takes no room above them.
///
/// ```no_run
/// use midgard::widget::{self, SettingsGroup, SettingsRow};
/// use midgard::{Chrome, Theme};
///
/// let (t, cx) = (Theme::default(), Chrome::Window);
/// let reset = widget::pill_button(&t, cx, "Reset", Some(()), false);
/// let words = SettingsRow {
///     label: "Window layout".into(),
///     ..SettingsRow::default()
/// };
/// let group = SettingsGroup {
///     help: Some("These apply to every window".into()),
///     ..SettingsGroup::default()
/// };
/// let _group = widget::settings_group_with(
///     &t,
///     cx,
///     group,
///     [widget::settings_row(&t, cx, words, reset)],
/// );
/// ```
pub fn settings_group_with<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    group: SettingsGroup<'a>,
    rows: impl IntoIterator<Item = Element<'a, M>>,
) -> Element<'a, M> {
    let mut list = Column::new();
    for (i, row) in rows.into_iter().enumerate() {
        if i > 0 {
            list = list.push(hairline(t, cx));
        }
        list = list.push(row);
    }
    let said = |words: &Cow<'a, str>| !words.is_empty();
    let title = group.title.filter(said);
    let help = group.help.filter(said);
    let gap = if title.is_none() && help.is_none() {
        0.0
    } else {
        t.sizes.pill_gap
    };
    let head = Column::new()
        .push(title.map(|title| heading(t, cx, None, title)))
        .push(help.map(|help| {
            text::secondary(t, cx, help)
                .width(Fill)
                .wrapping(Wrapping::WordOrGlyph)
        }))
        .spacing(t.sizes.gap_tight);
    // The head is there also when it is empty, so that the rows keep their
    // state when a title or a help text comes or goes.
    column![head, list].spacing(gap).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    use iced::advanced::widget::Id;
    use iced::keyboard::{key::Named, Modifiers};
    use iced::widget::{container, pick_list, row, scrollable, slider, text_input, toggler, Space};

    use crate::style::every_theme_and_chrome;
    use crate::widget::testing::{embedded_face, App};
    use crate::widget::{focus_stop, keep_focus_in_view, pill_button, segmented_row, stop_room};

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Toggle(bool),
        Slide(f32),
        Pick(&'static str),
        Type(String),
        Segment(usize),
        Press,
        Key(usize, Named),
    }

    const LONG: &str = "A label that goes on and on, far past the end of any row, \
        withonewordthatisitselfmuchtoolongforanarrowwindowandhasnospaceatwhichitcouldwrap";
    const REASON: &str = "Your administrator turned this off";

    fn stop(
        t: &Theme,
        i: usize,
        control: impl Into<Element<'static, Msg>>,
    ) -> Element<'static, Msg> {
        focus_stop(t, Chrome::Window, control, move |key| {
            Some(Msg::Key(i, key))
        })
    }

    /// One of each control that a settings page has.
    fn controls(t: &Theme) -> [Element<'static, Msg>; 6] {
        let cx = Chrome::Window;
        [
            stop(t, 0, toggler(true).size(28).on_toggle(Msg::Toggle)),
            stop(t, 1, slider(0.0..=10.0, 5.0, Msg::Slide)),
            stop(t, 2, pick_list(["One", "Two"], Some("One"), Msg::Pick)),
            text_input("", "").on_input(Msg::Type).into(),
            stop(
                t,
                4,
                segmented_row(
                    t,
                    cx,
                    &[(0, "Light"), (1, "Dark"), (2, "Automatic")],
                    &0,
                    Msg::Segment,
                ),
            ),
            stop(t, 5, pill_button(t, cx, "Reset", Some(Msg::Press), false)),
        ]
    }

    fn words(label: &'static str, disabled: bool) -> SettingsRow<'static> {
        SettingsRow {
            label: label.into(),
            help: Some(label.into()),
            disabled: disabled.then(|| REASON.into()),
        }
    }

    fn rows(t: &Theme, label: &'static str, disabled: bool) -> Element<'static, Msg> {
        let rows = controls(t)
            .map(|control| settings_row(t, Chrome::Window, words(label, disabled), control));
        settings_group(t, Chrome::Window, "Display", rows)
    }

    /// Where the control of the only row on screen is.
    fn control_bounds(app: &mut App<Msg>) -> Rectangle {
        bounds_of(app, "control")
    }

    /// Where the container with `id` is.
    fn bounds_of(app: &mut App<Msg>, id: &'static str) -> Rectangle {
        struct Find(&'static str, Option<Rectangle>);
        impl Operation<Rectangle> for Find {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Rectangle>)) {
                operate(self);
            }
            fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
                if id == Some(&self.0.into()) {
                    self.1 = Some(bounds);
                }
            }
            fn finish(&self) -> operation::Outcome<Rectangle> {
                self.1
                    .map_or(operation::Outcome::None, operation::Outcome::Some)
            }
        }
        use iced::advanced::widget::operation;
        app.operate(Find(id, None)).expect("the container")
    }

    fn one(label: &'static str, control: impl Into<Length>) -> Element<'static, Msg> {
        let control = container(Space::new().width(Fill).height(20))
            .id("control")
            .width(control);
        settings_row(
            &embedded_face(&Theme::default()),
            Chrome::Window,
            words(label, false),
            control,
        )
    }

    #[test]
    fn tab_stops_at_each_control_in_row_order_and_nowhere_else() {
        let t = embedded_face(&Theme::default());
        let mut app = App::new(Size::new(600.0, 800.0), rows(&t, "A setting", false));
        assert_eq!(app.stops(), (None, 6));
        for i in 0..6 {
            app.tab();
            assert_eq!(app.stops(), (Some(i), 6));
            let got = app.press(Named::ArrowRight);
            if i == 3 {
                assert_eq!(got, [], "a text field has keys of its own");
                assert!(app.captured);
            } else {
                assert_eq!(got, [Msg::Key(i, Named::ArrowRight)]);
            }
        }
    }

    #[test]
    fn a_long_text_wraps_and_every_control_stays_in_the_window() {
        for (t, _) in every_theme_and_chrome() {
            let t = embedded_face(&t);
            for width in [240.0, 400.0, 900.0] {
                let mut app = App::new(Size::new(width, 9000.0), rows(&t, LONG, true));
                let mut enabled = App::new(Size::new(width, 9000.0), rows(&t, LONG, false));
                let seen = enabled.seen();
                assert_eq!(seen.stops.len(), 6);
                let texts = app.seen().texts;
                assert!(texts.iter().any(|(text, _)| text == REASON));
                let bounds = seen.texts.iter().chain(&texts).map(|(_, b)| b);
                for b in bounds.chain(&seen.stops) {
                    assert!(
                        b.x >= 0.0 && b.x + b.width <= width + 0.5,
                        "{b:?} in {width}"
                    );
                    assert!(b.width > 0.0);
                }
                // No text runs under a control.
                for (text, b) in &seen.texts {
                    if text == LONG {
                        assert!(b.height > 20.0, "wrapped: {b:?}");
                        assert!(b.width >= width / 3.0 - 0.5, "room to read: {b:?}");
                        assert!(!seen.stops.iter().any(|stop| stop.intersects(b)));
                    }
                }
            }
        }
    }

    #[test]
    fn the_control_is_at_the_end_or_under_the_text_when_that_leaves_no_room() {
        let mut app = App::new(Size::new(300.0, 400.0), one("Volume", 100));
        let control = control_bounds(&mut app);
        assert_eq!(control.x + control.width, 300.0);
        let row = app.node.bounds();
        assert_eq!(row.width, 300.0);
        assert!((control.center_y() - row.center_y()).abs() <= 0.5);

        app.show(one("Volume", 220));
        let control = control_bounds(&mut app);
        let texts = app.seen().texts;
        assert_eq!(control.x, 0.0);
        assert!(texts.iter().all(|(_, b)| b.y + b.height <= control.y));

        app.show(one("Volume", 900));
        assert_eq!(control_bounds(&mut app).width, 300.0, "cut to the row");

        app.show(one("Volume", Fill));
        let control = control_bounds(&mut app);
        assert!(control.width > 140.0 && control.width <= 150.0);
        assert_eq!(control.x + control.width, 300.0);
    }

    /// The style guide's "Text fields": fields at the end of rows line up,
    /// and a field with a unit and step buttons is as wide as a plain one.
    #[test]
    fn form_fields_at_the_end_of_rows_line_up() {
        for (t, cx) in every_theme_and_chrome() {
            let t = embedded_face(&t);
            // Each visible part of a control is in a container that says
            // which edge of the control it is.
            let part = |id: &'static str, part: Element<'static, Msg>| container(part).id(id);
            // Text of iced's default size and line height, in a field of the
            // height that the theme gives.
            let pad = [(t.sizes.field_height - 16.0 * 1.3) / 2.0, 10.0];
            let field = || text_input("", "").padding(pad).on_input(Msg::Type);
            let controls = || -> [Element<'static, Msg>; 3] {
                let menu = pick_list(["One"], Some("One"), Msg::Pick)
                    .padding(pad)
                    .width(Fill);
                let menu = part("end", part("start", menu.into()).width(Fill).into());
                let button = pill_button(&t, cx, "+", Some(Msg::Press), false);
                let unit = row![
                    stop_room(&t, part("start", field().into()).width(Fill)),
                    iced::widget::text("px"),
                    stop(&t, 0, part("end", button)),
                ]
                .spacing(t.sizes.gap_tight)
                .align_y(iced::Center);
                [
                    stop_room(&t, part("end", part("start", field().into()).into())),
                    stop(&t, 0, menu.width(Fill)),
                    unit.into(),
                ]
            };
            for width in [320.0, 600.0] {
                let edges = controls().map(|control| {
                    let row = settings_row(&t, cx, words("Name", false), control);
                    let mut app = App::new(Size::new(width, 400.0), row);
                    let start = bounds_of(&mut app, "start");
                    let end = bounds_of(&mut app, "end");
                    (start.x, end.x + end.width)
                });
                for (left, right) in &edges[1..] {
                    assert!((left - edges[0].0).abs() < 0.01, "{width}: {edges:?}");
                    assert!((right - edges[0].1).abs() < 0.01, "{width}: {edges:?}");
                }
                assert!(edges[0].1 - edges[0].0 > width / 3.0);
            }
        }
    }

    #[test]
    fn a_row_with_one_line_has_the_touch_height() {
        let row = |t: &Theme| {
            let label = SettingsRow {
                label: "Volume".into(),
                ..SettingsRow::default()
            };
            settings_row(t, Chrome::Window, label, Space::new().width(40).height(20))
        };
        for (t, _) in every_theme_and_chrome() {
            let app: App<Msg> = App::new(Size::new(300.0, 400.0), row(&embedded_face(&t)));
            assert_eq!(app.node.size().height, t.sizes.list_row_touch);
        }
    }

    #[test]
    fn a_disabled_row_says_why_and_its_control_is_dead() {
        let t = embedded_face(&Theme::default());
        let room = Size::new(600.0, 900.0);
        let mut live = App::new(room, rows(&t, "A setting", false));
        assert!(live.seen().texts.iter().all(|(text, _)| text != REASON));
        let mut app = App::new(room, rows(&t, "A setting", true));
        let reasons = |app: &mut App<Msg>| {
            let texts = app.seen().texts;
            texts.iter().filter(|(text, _)| text == REASON).count()
        };
        assert_eq!(reasons(&mut app), 6);
        assert_eq!(app.stops(), (None, 0));
        app.tab();
        assert_eq!(app.press(Named::Enter), []);
        let mut answers = 0;
        for y in (0..900).step_by(10) {
            for x in (300..600).step_by(20) {
                let at = Point::new(x as f32, y as f32);
                assert_eq!(app.click(at), [], "{at:?}");
                assert_eq!(app.tap(at), [], "{at:?}");
                assert!(!app.has_overlay());
                answers += live.click(at).len();
            }
        }
        assert!(answers > 0, "the same presses reach the live controls");
    }

    #[test]
    fn a_row_that_becomes_disabled_loses_the_focus() {
        let t = embedded_face(&Theme::default());
        let mut app = App::new(Size::new(600.0, 900.0), rows(&t, "A setting", false));
        app.tab();
        app.show(rows(&t, "A setting", true));
        app.show(rows(&t, "A setting", false));
        assert_eq!(app.stops(), (None, 6));
    }

    #[test]
    fn a_row_keeps_keys_from_a_bare_slider_under_the_pointer() {
        let t = Theme::default();
        let slider = slider(0.0..=10.0, 5.0, Msg::Slide);
        let row = settings_row(&t, Chrome::Window, words("Volume", false), slider);
        let mut app = App::new(Size::new(300.0, 100.0), row);
        let at = Point::new(200.0, app.node.bounds().center_y());
        let none = Modifiers::empty();
        assert_eq!(app.press_at(Named::ArrowUp, none, false, Some(at)), []);
        assert!(!app.captured);
        // The slider is there: a press reaches it.
        assert_ne!(app.click(at), []);
    }

    #[test]
    fn a_disabled_row_does_not_miss_that_a_modifier_was_let_go() {
        let row = |disabled| {
            let slider = slider(0.0..=10.0, 5.0, Msg::Slide);
            settings_row(
                &Theme::default(),
                Chrome::Window,
                words("Volume", disabled),
                slider,
            )
        };
        let mut app = App::new(Size::new(300.0, 100.0), row(false));
        app.hold(Modifiers::CTRL);
        app.show(row(true));
        app.hold(Modifiers::empty());
        app.show(row(false));
        // With Ctrl, a press on a slider means its default, and it has none.
        let at = Point::new(290.0, app.node.bounds().center_y());
        assert_ne!(app.click(at), []);
    }

    #[test]
    fn a_row_that_turns_off_above_does_not_scroll_back_to_the_focus() {
        let t = embedded_face(&Theme::default());
        let page = |disabled| {
            let field = || text_input("", "").on_input(Msg::Type);
            let row = |disabled| settings_row(&t, Chrome::Window, words("Name", disabled), field());
            let rows = Column::new()
                .push(row(disabled))
                .push(row(false))
                .push(Space::new().height(900));
            keep_focus_in_view(scrollable(rows).width(Fill).height(Fill))
        };
        let mut app = App::new(Size::new(300.0, 200.0), page(false));
        app.tab();
        app.tab();
        app.wheel(Point::new(50.0, 100.0), -500.0);
        for disabled in [true, false] {
            app.show(page(disabled));
            let stop = usize::from(!disabled);
            assert_eq!(app.stops(), (Some(stop), stop + 1));
            assert_eq!(app.seen().scrolls[0].1, 500.0);
        }
        // A move of the focus still scrolls.
        app.shift_tab();
        assert_eq!(app.stops().0, Some(0));
        assert!(app.seen().scrolls[0].1 < 50.0);
    }

    #[test]
    fn a_pick_list_in_a_row_opens_its_menu() {
        let t = embedded_face(&Theme::default());
        let mut app = App::new(Size::new(600.0, 900.0), rows(&t, "A setting", false));
        let at = app.seen().stops[2].center();
        app.click(at);
        assert!(app.has_overlay());
    }

    #[test]
    fn the_whole_row_of_the_focused_control_comes_into_view() {
        let t = embedded_face(&Theme::default());
        let page = keep_focus_in_view(scrollable(rows(&t, LONG, false)));
        // Narrow, so that the segmented row is under its label.
        let mut app = App::new(Size::new(240.0, 600.0), page);
        (0..6).for_each(|_| app.tab());
        for i in (0..6).rev() {
            let seen = app.seen();
            let offset = seen.scrolls[0].1;
            let labels: Vec<_> = seen.texts.iter().filter(|(text, _)| text == LONG).collect();
            // A label and a help line in each row.
            let label = labels[2 * i].1;
            assert!(label.y - offset >= -0.5, "row {i}: {label:?} at {offset}");
            let stop = seen.stops[i];
            assert!(stop.y + stop.height - offset <= 600.5, "row {i}");
            app.shift_tab();
        }
    }

    #[test]
    fn a_group_puts_its_heading_over_the_rows() {
        let t = embedded_face(&Theme::default());
        let mut app = App::new(Size::new(600.0, 900.0), rows(&t, "A setting", false));
        let seen = app.seen();
        let heading = seen.texts.iter().find(|(text, _)| text == "Display");
        let heading = heading.expect("the heading").1;
        let tops: Vec<_> = seen.stops.iter().map(|b| b.y).collect();
        assert!(heading.y + heading.height <= tops[0]);
        assert!(tops.is_sorted());
    }

    const LONG_WORD: &str = "Donaudampfschifffahrtsgesellschaftskapitaensmuetzenhalterung";

    fn group(title: Option<&'static str>, help: Option<&'static str>) -> SettingsGroup<'static> {
        SettingsGroup {
            title: title.map(Into::into),
            help: help.map(Into::into),
        }
    }

    /// A group of one row, labelled "Row".
    fn grouped(t: &Theme, cx: Chrome, group: SettingsGroup<'static>) -> Element<'static, Msg> {
        let label = SettingsRow {
            label: "Row".into(),
            ..SettingsRow::default()
        };
        let row = settings_row(t, cx, label, Space::new().width(40).height(20));
        settings_group_with(t, cx, group, [row])
    }

    /// The text `wanted` in the app.
    fn text_of(app: &mut App<Msg>, wanted: &str) -> Rectangle {
        let texts = app.seen().texts;
        let found = texts.iter().find(|(text, _)| text == wanted);
        found.unwrap_or_else(|| panic!("{wanted:?} in {texts:?}")).1
    }

    #[test]
    fn a_group_with_no_title_and_no_help_is_its_rows_alone() {
        for (t, cx) in every_theme_and_chrome() {
            let t = embedded_face(&t);
            let empty = [
                group(None, None),
                group(Some(""), None),
                group(None, Some("")),
                group(Some(""), Some("")),
            ];
            for head in empty {
                let mut app = App::new(Size::new(300.0, 400.0), grouped(&t, cx, head));
                assert_eq!(app.node.size().height, t.sizes.list_row_touch);
                // No lone section mark either.
                let texts = app.seen().texts;
                assert_eq!(texts.len(), 1, "{texts:?}");
            }
        }
    }

    #[test]
    fn a_group_stands_its_help_between_the_title_and_the_rows() {
        for (t, cx) in every_theme_and_chrome() {
            let t = embedded_face(&t);
            let room = Size::new(400.0, 600.0);
            let row = t.sizes.list_row_touch;

            let head = group(Some("Title"), Some("Help"));
            let mut app = App::new(room, grouped(&t, cx, head));
            let (title, help) = (text_of(&mut app, "Title"), text_of(&mut app, "Help"));
            let below = help.y - (title.y + title.height);
            assert!((below - t.sizes.gap_tight).abs() < 0.01, "{below}");
            let rows = help.y + help.height + t.sizes.pill_gap;
            assert!((app.node.size().height - row - rows).abs() < 0.01);

            let mut app = App::new(room, grouped(&t, cx, group(None, Some("Help"))));
            let help = text_of(&mut app, "Help");
            assert_eq!(help.y, 0.0);
            let rows = help.height + t.sizes.pill_gap;
            assert!((app.node.size().height - row - rows).abs() < 0.01);
            assert_eq!(app.seen().texts.len(), 2, "no section mark");

            let mut app = App::new(room, grouped(&t, cx, group(Some("Title"), None)));
            let title = text_of(&mut app, "Title");
            let rows = title.y + title.height + t.sizes.pill_gap;
            assert!((app.node.size().height - row - rows).abs() < 0.01);
        }
    }

    #[test]
    fn a_long_word_in_a_group_heading_wraps_inside_the_group() {
        let width = 200.0;
        for (t, cx) in every_theme_and_chrome() {
            let t = embedded_face(&t);
            let head = group(Some(LONG_WORD), Some(LONG_WORD));
            let mut app = App::new(Size::new(width, 2000.0), grouped(&t, cx, head));
            let texts = app.seen().texts;
            let found: Vec<_> = texts.iter().filter(|(text, _)| text == LONG_WORD).collect();
            assert_eq!(found.len(), 2, "{texts:?}");
            for (_, b) in &texts {
                assert!(b.x >= 0.0 && b.x + b.width <= width + 0.5, "{b:?}");
            }
            // More than one line each.
            assert!(found[0].1.height > 2.0 * t.typography.role(TypeRole::Section).size);
            assert!(found[1].1.height > 2.0 * t.typography.role(TypeRole::Secondary).size);
            // The section mark stays with the first line.
            let mark = &t.motifs.section_mark;
            if !mark.is_empty() {
                let mark = text_of(&mut app, mark);
                assert_eq!(mark.y, found[0].1.y);
                assert!(mark.x + mark.width <= found[0].1.x);
            }
        }
    }

    /// `settings_group` as an app of 2.6.0 calls it: with a `&str`, and with
    /// a `&String` that coerces to one.
    #[test]
    fn a_group_with_a_title_alone_is_as_before_and_takes_none_when_empty() {
        let t = embedded_face(&Theme::default());
        let cx = Chrome::Window;
        let row = || Space::new().width(40).height(20).into();
        let owned = String::from("Display");
        let room = Size::new(300.0, 400.0);
        let mut app: App<Msg> = App::new(room, settings_group(&t, cx, "Display", [row()]));
        let with = settings_group_with(&t, cx, group(Some("Display"), None), [row()]);
        let mut named: App<Msg> = App::new(room, with);
        let title = text_of(&mut app, "Display");
        assert_eq!(
            app.node.size().height,
            title.height + t.sizes.pill_gap + 20.0
        );
        // The same rows under the same heading.
        assert_eq!(text_of(&mut named, "Display"), title);
        assert_eq!(named.node.size(), app.node.size());
        let borrowed: Element<'_, Msg> = settings_group(&t, cx, &owned, [row()]);
        drop(borrowed);
        let mut app: App<Msg> = App::new(room, settings_group(&t, cx, "", [row()]));
        assert_eq!(app.node.size().height, 20.0);
        assert!(app.seen().texts.is_empty());
    }
}
