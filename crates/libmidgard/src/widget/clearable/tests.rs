use iced::keyboard::{self, key, key::Named, Key, Modifiers};
use iced::widget::Id;
use iced::{mouse, touch, Event, Point, Rectangle, Size};
use midgard_theme::{Chrome, Theme};

use crate::convert::ColorExt;
use crate::icon::Icon;
use crate::style::every_theme_and_chrome;
use crate::widget::testing::{embedded_face, App, Shot};
use crate::widget::{search_field, search_field_disabled};

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Type(String),
    Clear,
}

const ROOM: Size = Size::new(240.0, 38.0);

/// A search field as an app holds it: the value follows the messages, and
/// `update` does nothing else.
struct Field {
    t: Theme,
    cx: Chrome,
    value: String,
    app: App<Msg>,
}

fn view(t: &Theme, cx: Chrome, value: &str) -> iced::Element<'static, Msg> {
    let id = Id::new("search");
    search_field(
        t,
        cx,
        Icon::Search,
        "Search",
        value,
        Msg::Type,
        Msg::Clear,
        id,
    )
}

impl Field {
    fn new(value: &str) -> Self {
        Self::of(&Theme::default(), Chrome::Window, value)
    }

    fn of(t: &Theme, cx: Chrome, value: &str) -> Self {
        let t = embedded_face(t);
        let app = App::new(ROOM, view(&t, cx, value));
        Self {
            t,
            cx,
            value: value.to_owned(),
            app,
        }
    }

    fn answer(&mut self, got: Vec<Msg>) -> Vec<Msg> {
        for message in &got {
            self.value = match message {
                Msg::Type(value) => value.clone(),
                Msg::Clear => String::new(),
            };
        }
        if !got.is_empty() {
            self.app.show(view(&self.t, self.cx, &self.value));
        }
        got
    }

    fn press(&mut self, named: Named, repeat: bool) -> Vec<Msg> {
        let got = self.app.press_with(named, Modifiers::empty(), repeat);
        self.answer(got)
    }

    fn release(&mut self, named: Named) -> Vec<Msg> {
        let key = Key::Named(named);
        let event = keyboard::Event::KeyReleased {
            key: key.clone(),
            modified_key: key,
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers: Modifiers::empty(),
        };
        let got = self.app.send(Event::Keyboard(event), None);
        self.answer(got)
    }

    /// A key that types `text`. A repeat is a key held down.
    fn text(&mut self, key: Key, text: &str, repeat: bool) -> Vec<Msg> {
        let event = keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers: Modifiers::empty(),
            text: Some(text.into()),
            repeat,
        };
        let got = self.app.send(Event::Keyboard(event), None);
        self.answer(got)
    }

    fn write(&mut self, c: &str) -> Vec<Msg> {
        self.text(Key::Character(c.into()), c, false)
    }

    /// Which stop has the focus, and how many there are.
    fn stops(&mut self) -> (Option<usize>, usize) {
        self.app.stops()
    }

    /// The bounds of the stop of the clear button.
    fn clear(&mut self) -> Rectangle {
        self.app.seen().stops[1]
    }

    fn mouse(&mut self, event: mouse::Event, at: Point) -> Vec<Msg> {
        let got = self.app.send(Event::Mouse(event), Some(at));
        self.answer(got)
    }
}

const LEFT: mouse::Button = mouse::Button::Left;

#[test]
fn the_clear_button_is_a_stop_only_while_it_shows() {
    let mut field = Field::new("");
    assert_eq!(field.stops(), (None, 1));
    field.app.tab();
    field.write("a");
    assert_eq!(field.stops(), (Some(0), 2));
}

#[test]
fn tab_goes_from_the_field_to_the_clear_button_and_back() {
    let mut field = Field::new("abc");
    field.app.tab();
    assert_eq!(field.stops(), (Some(0), 2));
    field.app.tab();
    assert_eq!(field.stops(), (Some(1), 2));
    field.app.shift_tab();
    assert_eq!(field.stops(), (Some(0), 2));
}

#[test]
fn enter_and_space_clear_and_the_focus_goes_to_the_field() {
    for named in [Named::Enter, Named::Space] {
        let mut field = Field::new("abc");
        field.app.tab();
        field.app.tab();
        assert_eq!(field.press(named, false), [Msg::Clear], "{named:?}");
        assert_eq!(field.stops(), (Some(0), 1), "{named:?}");
        assert_eq!(field.write("x"), [Msg::Type("x".to_owned())]);
    }
}

#[test]
fn a_held_key_clears_once_and_types_nothing() {
    for (named, typed) in [(Named::Enter, "\r"), (Named::Space, " ")] {
        let mut field = Field::new("abc");
        field.app.tab();
        field.app.tab();
        field.press(named, false);
        for _ in 0..3 {
            assert_eq!(field.text(Key::Named(named), typed, true), [], "{named:?}");
            assert!(field.app.captured);
        }
        assert_eq!(field.release(named), []);
        assert_eq!(field.value, "");
    }
    // Once the key is up, it types again.
    let mut field = Field::new("abc");
    field.app.tab();
    field.app.tab();
    field.press(Named::Space, false);
    field.release(Named::Space);
    let got = field.text(Key::Named(Named::Space), " ", false);
    assert_eq!(got, [Msg::Type(" ".to_owned())]);
}

#[test]
fn a_click_and_a_tap_clear_and_the_focus_goes_to_the_field() {
    for focused in [false, true] {
        let mut field = Field::new("abc");
        if focused {
            field.app.tab();
        }
        let at = field.clear().center();
        let got = field.app.click(at);
        assert_eq!(field.answer(got), [Msg::Clear]);
        assert_eq!(field.stops(), (Some(0), 1));

        let mut field = Field::new("abc");
        if focused {
            field.app.tab();
        }
        let at = field.clear().center();
        let got = field.app.tap(at);
        assert_eq!(field.answer(got), [Msg::Clear]);
        assert_eq!(field.stops(), (Some(0), 1));
    }
}

#[test]
fn a_press_that_is_let_go_elsewhere_changes_nothing() {
    for (tabs, after) in [(0, None), (1, Some(0)), (2, None)] {
        let mut field = Field::new("abc");
        for _ in 0..tabs {
            field.app.tab();
        }
        let at = field.clear().center();
        field.mouse(mouse::Event::ButtonPressed(LEFT), at);
        let away = Point::new(60.0, 100.0);
        assert_eq!(field.mouse(mouse::Event::ButtonReleased(LEFT), away), []);
        assert_eq!(field.stops(), (after, 2), "{tabs} tabs");
    }
}

#[test]
fn a_touch_on_the_whole_stop_presses_the_button() {
    for (t, cx) in every_theme_and_chrome() {
        let mut field = Field::of(&t, cx, "abc");
        let stop = field.clear();
        let corner = Point::new(stop.x + 0.5, stop.y + 0.5);
        let id = touch::Finger(0);
        let down = Event::Touch(touch::Event::FingerPressed {
            id,
            position: corner,
        });
        let up = Event::Touch(touch::Event::FingerLifted {
            id,
            position: corner,
        });
        field.app.send(down, Some(corner));
        let got = field.app.send(up, Some(corner));
        assert_eq!(got, [Msg::Clear], "{} {cx:?}", t.name);
    }
}

#[test]
fn the_button_that_comes_and_goes_keeps_the_caret_and_the_selection() {
    let mut field = Field::new("");
    field.app.tab();
    for c in ["a", "b", "c"] {
        field.write(c);
    }
    assert_eq!(field.value, "abc");
    // The caret stays where the user put it.
    field.press(Named::ArrowLeft, false);
    field.write("x");
    assert_eq!(field.value, "abxc");

    // The selection goes with the text, and the field keeps the focus.
    field.app.operate(
        iced::advanced::widget::operation::text_input::select_all::<()>(Id::new("search")),
    );
    field.press(Named::Backspace, false);
    assert_eq!(field.value, "");
    assert_eq!(field.stops(), (Some(0), 1));
    field.write("y");
    assert_eq!(field.value, "y");
}

#[test]
fn a_long_value_leaves_the_button_where_it_is() {
    let short = Field::new("a").clear();
    let long = Field::new(&"a long search ".repeat(20)).clear();
    assert_eq!(short, long);
}

/// Each side of the stop's edge, one pixel in, and the two of the field's
/// height that the ring must not leave.
fn edges(stop: Rectangle) -> [Point; 4] {
    let middle = stop.center();
    [
        Point::new(middle.x, stop.y + 1.0),
        Point::new(middle.x, stop.y + stop.height - 1.0),
        Point::new(stop.x + 1.0, middle.y),
        Point::new(stop.x + stop.width - 1.0, middle.y),
    ]
}

#[test]
fn the_focused_button_shows_the_ring_inside_the_field_and_moves_nothing() {
    for (t, cx) in every_theme_and_chrome() {
        let case = format!("{} {:?} {cx:?}", t.name, t.mode);
        let mut field = Field::of(&t, cx, "abc");
        let ground = t.ground(cx).surface.base.into_iced();
        let focus = t.ground(cx).interaction.focus.into_iced().into_rgba8();
        let stop = field.clear();
        assert!(
            Rectangle::with_size(ROOM).intersection(&stop) == Some(stop),
            "{case}: {stop:?} is not in the field"
        );
        let rest = field.app.draw(ground, None);
        field.app.tab();
        field.app.tab();
        let shown = field.app.draw(ground, None);
        assert_eq!(field.clear(), stop, "{case}");
        for at in edges(stop) {
            assert_eq!(shown.at(at), focus, "{case}: {at:?}");
            assert_ne!(rest.at(at), focus, "{case}: {at:?}");
        }
        // The glyph is in the middle of the stop, and stays there: the X
        // crosses its own middle.
        let middle = stop.center();
        let beside = Point::new(middle.x, middle.y - 10.0);
        assert_ne!(rest.at(middle), rest.at(beside), "{case}");
        assert_eq!(rest.at(middle), shown.at(middle), "{case}");
    }
}

#[test]
fn a_wide_ring_offset_leaves_the_clear_button_as_large_as_its_glyph() {
    for offset in [8.0, 20.0, 100.0] {
        let mut t = Theme::default();
        t.geometry.stroke.ring_offset = offset;
        let mut field = Field::of(&t, Chrome::Window, "abc");
        let stop = field.clear();
        let ring = field.t.geometry.stroke.ring;
        let reserved = offset + ring;
        // The stop is the button and the space of the ring, all in the field.
        assert!(stop.height <= ROOM.height, "{offset}: {stop:?}");
        assert!(stop.y >= 0.0, "{offset}: {stop:?}");
        assert!(stop.width >= field.t.sizes.icon_row, "{offset}: {stop:?}");
        assert!(stop.width < 2.0 * reserved + ROOM.height, "{offset}");
        let got = field.app.click(stop.center());
        assert_eq!(field.answer(got), [Msg::Clear], "{offset}");
    }
}

fn disabled(t: &Theme, cx: Chrome, value: &str) -> iced::Element<'static, Msg> {
    search_field_disabled(t, cx, Icon::Search, "Search", value)
}

#[test]
fn a_disabled_field_takes_no_pointer_key_or_focus() {
    let t = embedded_face(&Theme::default());
    for value in ["", "abc"] {
        let mut app = App::new(ROOM, disabled(&t, Chrome::Window, value));
        // On the text, and at the end, where a clear button would be.
        for x in [60.0, ROOM.width - 12.0] {
            let at = Point::new(x, ROOM.height / 2.0);
            assert!(app.click(at).is_empty(), "{value:?}");
            assert!(app.tap(at).is_empty(), "{value:?}");
            assert_eq!(app.stops(), (None, 0), "{value:?}");
        }
        app.tab();
        assert_eq!(app.stops(), (None, 0), "{value:?}");
        app.shift_tab();
        assert_eq!(app.stops(), (None, 0), "{value:?}");
        for named in [Named::Enter, Named::Space, Named::Backspace] {
            assert!(app.press(named).is_empty(), "{value:?} {named:?}");
            assert!(!app.captured, "{value:?} {named:?}");
        }
    }
}

#[test]
fn a_field_that_becomes_disabled_loses_the_focus_for_good() {
    // From the field, and from its clear button.
    for tabs in [1, 2] {
        let mut field = Field::new("abc");
        for _ in 0..tabs {
            field.app.tab();
        }
        field.app.show(disabled(&field.t, field.cx, "abc"));
        assert_eq!(field.stops(), (None, 0), "{tabs} tabs");
        assert_eq!(field.write("x"), [], "{tabs} tabs");
        assert_eq!(field.press(Named::Enter, false), [], "{tabs} tabs");
        field.app.show(view(&field.t, field.cx, "abc"));
        assert_eq!(field.stops(), (None, 2), "{tabs} tabs");
    }
}

#[test]
fn a_disabled_field_keeps_its_size_and_is_drawn() {
    for (t, cx) in every_theme_and_chrome() {
        let case = format!("{} {:?} {cx:?}", t.name, t.mode);
        let t = embedded_face(&t);
        let ground = t.ground(cx).surface.base.into_iced();
        let room = Size::new(ROOM.width, 100.0);
        let shot = |element| -> (Size, Shot) {
            let mut app = App::new(room, element);
            (app.node.size(), app.draw(ground, None))
        };
        let (size, rest) = shot(view(&t, cx, ""));
        let (empty_size, empty) = shot(disabled(&t, cx, ""));
        let (full_size, full) = shot(disabled(&t, cx, "report"));
        assert_eq!(empty_size, size, "{case}");
        assert_eq!(full_size, size, "{case}");
        // The resting fill, clear of the glyph and the text.
        let fill = Point::new(ROOM.width - 24.0, ROOM.height / 2.0);
        assert_eq!(empty.at(fill), rest.at(fill), "{case}");
        // The value shows in place of the placeholder.
        assert_ne!(empty.pixels, full.pixels, "{case}");
    }
}
