use super::*;

use iced::advanced::widget::operation::focusable;
use iced::keyboard::key::{self, Named::Enter};
use iced::keyboard::{self, Modifiers};
use iced::widget::row;
use iced::{Event, Padding, Point, Rectangle, Size};

use crate::convert::ColorExt;
use crate::style::every_theme_and_chrome;
use crate::widget::focus::ring_reach;
use crate::widget::testing::{embedded_face, App, Shot};
use crate::widget::{pick_list, settings_group, settings_row, SettingsRow};

const ROOM: Size = Size::new(400.0, 300.0);

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Typed(String),
    Entered,
    Chose(&'static str),
}

fn id() -> Id {
    Id::new("name")
}

fn field(t: &Theme, cx: Chrome, value: &str) -> Element<'static, Msg> {
    text_field(t, cx, "Name", value, Msg::Typed, Some(Msg::Entered), id())
}

fn disabled(t: &Theme, cx: Chrome, value: &str) -> Element<'static, Msg> {
    text_field_disabled(t, cx, "Name", value)
}

fn plain() -> Theme {
    embedded_face(&Theme::default())
}

/// A key press that types `typed`.
fn typing(typed: &str) -> Event {
    let key = keyboard::Key::Character(typed.into());
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
        location: keyboard::Location::Standard,
        modifiers: Modifiers::empty(),
        text: Some(typed.into()),
        repeat: false,
    })
}

fn focus(app: &mut App<Msg>) {
    app.operate(focusable::focus::<()>(id()));
    app.redraw();
}

/// Where the field is in a page that holds it alone.
fn bounds(t: &Theme) -> Rectangle {
    App::new(ROOM, field(t, Chrome::Window, "")).seen().stops[0]
}

/// The size of an element in a page that holds it alone.
fn size(element: Element<'static, Msg>) -> Size {
    App::new(ROOM, element).node.size()
}

fn modes(t: &Theme, cx: Chrome) -> Element<'static, Msg> {
    pick_list(t, cx, ["Light"], Some("Light"), "", Msg::Chose)
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn it_is_field_height_tall_fills_the_width_and_takes_the_place_of_a_pick_list() {
    for (t, cx) in every_theme_and_chrome() {
        let t = embedded_face(&t);
        let reach = ring_reach(&t);
        let place = size(modes(&t, cx));
        assert_eq!(size(field(&t, cx, "a")), place);
        assert_eq!(size(disabled(&t, cx, "a")), place);

        let mut app = App::new(ROOM, field(&t, cx, "a"));
        let stop = app.seen().stops[0];
        assert!(close(stop.height, t.sizes.field_height), "{stop:?}");
        assert_eq!(stop.x, reach);
        assert_eq!(stop.width, ROOM.width - 2.0 * reach);
    }
}

/// The text field of a page, and the pick list without the room at its sides.
fn pair(t: &Theme, page: Element<'static, Msg>) -> [Rectangle; 2] {
    let mut app = App::new(ROOM, page);
    let stops = app.seen().stops;
    assert_eq!(stops.len(), 2);
    [
        stops[0],
        stops[1].shrink(Padding::from([0.0, ring_reach(t)])),
    ]
}

#[test]
fn its_edges_are_those_of_a_pick_list_in_the_rows_of_a_group() {
    for (t, cx) in every_theme_and_chrome() {
        let t = embedded_face(&t);
        let row = |label: &'static str, control| {
            let words = SettingsRow {
                label: label.into(),
                ..SettingsRow::default()
            };
            settings_row(&t, cx, words, control)
        };
        let rows = [row("Name", field(&t, cx, "a")), row("Mode", modes(&t, cx))];
        let [text, pick] = pair(&t, settings_group(&t, cx, "Form", rows));
        assert!(close(text.x, pick.x), "{text:?} {pick:?}");
        assert!(close(text.width, pick.width), "{text:?} {pick:?}");

        // Side by side, the two have one middle.
        let beside = row![field(&t, cx, "a"), modes(&t, cx)].into();
        let [text, pick] = pair(&t, beside);
        assert!(close(text.center_y(), pick.center_y()), "{text:?} {pick:?}");
    }
}

#[test]
fn typing_and_enter_send_their_messages() {
    let t = plain();
    let mut app = App::new(ROOM, field(&t, Chrome::Window, "ab"));
    focus(&mut app);
    assert_eq!(app.send(typing("c"), None), [Msg::Typed("abc".into())]);
    assert_eq!(app.press(Enter), [Msg::Entered]);
}

#[test]
fn enter_without_a_message_does_nothing() {
    let t = plain();
    let element = text_field(&t, Chrome::Window, "Name", "ab", Msg::Typed, None, id());
    let mut app = App::new(ROOM, element);
    focus(&mut app);
    assert!(app.press(Enter).is_empty());
}

#[test]
fn a_click_and_the_tab_key_reach_it() {
    let t = plain();
    let at = bounds(&t).center();
    let mut app = App::new(ROOM, field(&t, Chrome::Window, ""));
    app.click(at);
    assert_eq!(app.stops(), (Some(0), 1));

    let mut app = App::new(ROOM, field(&t, Chrome::Window, ""));
    app.tab();
    assert_eq!(app.stops(), (Some(0), 1));
}

#[test]
fn a_disabled_field_takes_no_pointer_key_or_focus() {
    let t = plain();
    let at = bounds(&t).center();
    let mut app = App::new(ROOM, disabled(&t, Chrome::Window, "ab"));
    assert!(app.click(at).is_empty());
    app.tab();
    focus(&mut app);
    assert_eq!(app.stops(), (None, 0));
    assert!(app.send(typing("c"), None).is_empty());
    assert!(!app.captured);
    assert!(app.press(Enter).is_empty());
}

#[test]
fn a_field_that_becomes_disabled_loses_the_focus_for_good() {
    let t = plain();
    let mut app = App::new(ROOM, field(&t, Chrome::Window, "ab"));
    focus(&mut app);
    app.show(disabled(&t, Chrome::Window, "ab"));
    assert!(app.send(typing("c"), None).is_empty());
    app.show(field(&t, Chrome::Window, "ab"));
    assert_eq!(app.stops(), (None, 1));
}

fn shot(t: &Theme, cx: Chrome, element: Element<'static, Msg>, focused: bool) -> Shot {
    let mut app = App::new(ROOM, element);
    if focused {
        focus(&mut app);
    }
    app.draw(t.ground(cx).surface.base.into_iced(), None)
}

/// Whether two colors differ by enough to see.
fn differ(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).any(|(a, b)| a.abs_diff(b) > 24)
}

type Make = fn(&Theme, Chrome, &str) -> Element<'static, Msg>;

fn password(t: &Theme, cx: Chrome, value: &str) -> Element<'static, Msg> {
    password_field(t, cx, "Name", value, Msg::Typed, Some(Msg::Entered), id())
}

fn password_disabled(t: &Theme, cx: Chrome, value: &str) -> Element<'static, Msg> {
    password_field_disabled(t, cx, "Name", value)
}

fn mono(t: &Theme, cx: Chrome, value: &str) -> Element<'static, Msg> {
    mono_field(t, cx, "Name", value, Msg::Typed, Some(Msg::Entered), id())
}

fn mono_disabled(t: &Theme, cx: Chrome, value: &str) -> Element<'static, Msg> {
    mono_field_disabled(t, cx, "Name", value)
}

#[test]
fn the_other_forms_have_the_size_and_the_messages_of_the_field() {
    for (t, cx) in every_theme_and_chrome() {
        let t = embedded_face(&t);
        let place = size(field(&t, cx, "a"));
        for make in [
            password as Make,
            password_disabled as Make,
            mono as Make,
            mono_disabled as Make,
        ] {
            assert_eq!(size(make(&t, cx, "a")), place);
        }
        for make in [password as Make, mono as Make] {
            let mut app = App::new(ROOM, make(&t, cx, "ab"));
            focus(&mut app);
            assert_eq!(app.send(typing("c"), None), [Msg::Typed("abc".into())]);
            assert_eq!(app.press(Enter), [Msg::Entered]);
        }
        for make in [password_disabled as Make, mono_disabled as Make] {
            let mut app = App::new(ROOM, make(&t, cx, "ab"));
            app.tab();
            assert_eq!(app.stops(), (None, 0));
        }
    }
}

#[test]
fn a_password_is_drawn_as_dots() {
    let t = plain();
    let cx = Chrome::Window;
    for make in [password as Make, password_disabled as Make] {
        let one = shot(&t, cx, make(&t, cx, "iiiiii"), false);
        let other = shot(&t, cx, make(&t, cx, "WWWWWW"), false);
        assert!(one.pixels == other.pixels);
        let empty = shot(&t, cx, make(&t, cx, ""), false);
        assert!(one.pixels != empty.pixels);
    }
    let shown = shot(&t, cx, field(&t, cx, "WWWWWW"), false);
    let hidden = shot(&t, cx, password(&t, cx, "WWWWWW"), false);
    assert!(shown.pixels != hidden.pixels);
}

/// A press of `letter` with Ctrl held: its text is a control character.
fn chord(letter: &str) -> Event {
    let mut event = typing(letter);
    if let Event::Keyboard(keyboard::Event::KeyPressed {
        text, modifiers, ..
    }) = &mut event
    {
        let control = char::from(letter.as_bytes()[0] & 0x1f);
        *text = Some(control.to_string().into());
        *modifiers = Modifiers::CTRL;
    }
    event
}

/// What Ctrl and `letter` do to a focused field with all of its text
/// selected: the messages, and what reaches the clipboard.
fn shortcut(element: Element<'static, Msg>, letter: &str) -> (Vec<Msg>, Vec<String>) {
    let mut app = App::new(ROOM, element);
    focus(&mut app);
    app.hold(Modifiers::CTRL);
    let mut got = Vec::new();
    for letter in ["a", letter] {
        got.extend(app.send(chord(letter), None));
    }
    (got, app.clipboard.written)
}

#[test]
fn a_password_cannot_be_copied_or_cut() {
    let t = plain();
    let cx = Chrome::Window;
    // The same keys do copy and cut from a field that shows its text.
    assert_eq!(shortcut(field(&t, cx, "hunter2"), "c").1, ["hunter2"]);
    assert_eq!(shortcut(field(&t, cx, "hunter2"), "x").1, ["hunter2"]);
    for letter in ["c", "x"] {
        let (got, written) = shortcut(password(&t, cx, "hunter2"), letter);
        assert!(written.is_empty(), "{letter}: {written:?}");
        assert!(got.is_empty(), "{letter}: {got:?}");
    }
}

#[test]
fn mono_text_is_in_the_code_role() {
    let cx = Chrome::Window;
    let t = plain();
    let mut larger = t.clone();
    larger.typography.roles.code.size += 6.0;
    let value = "/home/kari";
    let before = shot(&t, cx, mono(&t, cx, value), false);
    let after = shot(&larger, cx, mono(&larger, cx, value), false);
    assert!(before.pixels != after.pixels);
    let before = shot(&t, cx, field(&t, cx, value), false);
    let after = shot(&larger, cx, field(&larger, cx, value), false);
    assert!(before.pixels == after.pixels);
}

#[test]
fn the_focus_ring_shows_in_every_theme_and_chrome() {
    for (t, cx) in every_theme_and_chrome() {
        let t = embedded_face(&t);
        let field_at = bounds(&t);
        let ring = t.geometry.stroke.ring;
        // In the ring, and just inside it, half way down the left side.
        let on = Point::new(field_at.x + ring / 2.0, field_at.center_y());
        let inside = Point::new(field_at.x + ring + 2.0, field_at.center_y());
        let rest = shot(&t, cx, field(&t, cx, ""), false);
        let focused = shot(&t, cx, field(&t, cx, ""), true);
        let name = format!("{} {:?} {cx:?}", t.name, t.mode);
        assert!(differ(focused.at(on), rest.at(on)), "{name}");
        assert!(differ(focused.at(on), focused.at(inside)), "{name}");
    }
}

/// Whether the picture of the field differs from that of `other` in the
/// columns `from..to`.
fn painted(a: &Shot, b: &Shot, within: Rectangle, from: f32, to: f32) -> bool {
    (from as u32..to as u32).any(|x| {
        (within.y as u32 + 1..(within.y + within.height) as u32 - 1).any(|y| {
            let p = Point::new(x as f32, y as f32);
            a.at(p) != b.at(p)
        })
    })
}

#[test]
fn a_long_value_stays_inside_the_field_and_a_disabled_one_is_drawn() {
    let long = "a value that is much longer than the field can show ".repeat(4);
    for (t, cx) in every_theme_and_chrome() {
        let t = embedded_face(&t);
        let at = bounds(&t);
        // The padding at the end stays clear.
        let end = at.x + at.width - 2.0;
        let pad = end - 6.0;
        type Make = fn(&Theme, Chrome, &str) -> Element<'static, Msg>;
        for (make, focused) in [
            (field as Make, false),
            (field as Make, true),
            (disabled as Make, false),
        ] {
            let empty = shot(&t, cx, make(&t, cx, ""), focused);
            let full = shot(&t, cx, make(&t, cx, &long), focused);
            assert!(painted(&empty, &full, at, at.x, pad));
            assert!(!painted(&empty, &full, at, pad, end));
            assert!(!painted(&empty, &full, at, end, ROOM.width));
        }
    }
}
