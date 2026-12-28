use iced::widget::{column, container, mouse_area, scrollable, stack, Id, Space};
use iced::{mouse, touch, Element, Event, Fill, Point, Rectangle, Size};
use midgard_theme::{Chrome, Theme};

use iced::advanced::Layout;

use crate::icon::Icon;
use crate::widget::testing::{embedded_face, App};
use crate::widget::{search_field, search_field_disabled, text_field, text_field_disabled};

const ROOM: Size = Size::new(400.0, 300.0);

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Typed,
    Pressed(mouse::Button),
    Released,
    Entered,
}

type Make = fn(&Theme) -> Element<'static, Msg>;

/// Both disabled fields.
const FIELDS: [(&str, Make); 2] = [
    ("search", |t| {
        search_field_disabled(t, Chrome::Window, Icon::Search, "Search", "abc")
    }),
    ("text", |t| {
        text_field_disabled(t, Chrome::Window, "Name", "abc")
    }),
];

/// The same two fields, enabled.
const ENABLED: [(&str, Make); 2] = [
    ("search", |t| {
        search_field(
            t,
            Chrome::Window,
            Icon::Search,
            "Search",
            "abc",
            |_| Msg::Typed,
            Msg::Typed,
            Id::new("search"),
        )
    }),
    ("text", |t| {
        let typed = |_| Msg::Typed;
        text_field(
            t,
            Chrome::Window,
            "Name",
            "abc",
            typed,
            None,
            Id::new("name"),
        )
    }),
];

fn plain() -> Theme {
    embedded_face(&Theme::default())
}

/// The middle of the field, in a page that has it at the top.
fn middle(element: Element<'static, Msg>) -> Point {
    let height = App::new(ROOM, element).node.size().height;
    Point::new(ROOM.width / 2.0, height / 2.0)
}

/// A page with the field at the top of a `stack!`, over `under`.
fn over(under: impl Into<Element<'static, Msg>>, field: Element<'static, Msg>) -> App<Msg> {
    let top = container(field).width(Fill).height(Fill);
    App::new(ROOM, stack![under.into(), top])
}

/// A layer that fills the page and listens to the pointer.
fn listener() -> iced::widget::MouseArea<'static, Msg> {
    mouse_area(Space::new().width(Fill).height(Fill))
}

/// A page that is taller than the room, with `first` at the top of it.
fn tall(first: impl Into<Element<'static, Msg>>) -> Element<'static, Msg> {
    scrollable(column![first.into(), Space::new().height(1000.0)])
        .width(Fill)
        .height(Fill)
        .into()
}

#[test]
fn the_pointer_keeps_its_arrow_over_a_disabled_field() {
    let t = plain();
    for (name, field) in FIELDS {
        let at = middle(field(&t));
        let app = App::new(ROOM, field(&t));
        // iced_layershell shows `Idle` as the busy cursor, so only `None` is
        // the arrow on both back ends.
        let interaction = app.element.as_widget().mouse_interaction(
            &app.tree,
            Layout::new(&app.node),
            mouse::Cursor::Available(at),
            &Rectangle::with_size(ROOM),
            &app.renderer,
        );
        assert_eq!(interaction, mouse::Interaction::None, "{name}");
    }
}

#[test]
fn a_press_on_a_disabled_field_does_not_reach_the_layer_under_it() {
    use mouse::Button::{Left, Middle, Right};

    let t = plain();
    for (name, field) in FIELDS {
        let at = middle(field(&t));
        let beside = Point::new(at.x, ROOM.height - 10.0);
        let under = listener()
            .on_press(Msg::Pressed(Left))
            .on_right_press(Msg::Pressed(Right))
            .on_middle_press(Msg::Pressed(Middle));
        let mut app = over(under, field(&t));
        for button in [Left, Right, Middle] {
            let press = Event::Mouse(mouse::Event::ButtonPressed(button));
            assert_eq!(app.send(press.clone(), Some(at)), [], "{name} {button:?}");
            // The layer under it is there, and takes what misses the field.
            let got = app.send(press, Some(beside));
            assert_eq!(got, [Msg::Pressed(button)], "{name}");
        }
        assert_eq!(app.tap(at), [], "{name}");
        assert_eq!(app.tap(beside), [Msg::Pressed(Left)], "{name}");
        assert_eq!(app.stops(), (None, 0), "{name}");
    }
}

#[test]
fn hover_and_release_over_a_disabled_field_reach_the_layer_under_it() {
    let t = plain();
    for (name, field) in FIELDS {
        let at = middle(field(&t));
        let under = listener().on_enter(Msg::Entered).on_release(Msg::Released);
        let mut app = over(under, field(&t));
        let moved = Event::Mouse(mouse::Event::CursorMoved { position: at });
        assert_eq!(app.send(moved, Some(at)), [Msg::Entered], "{name}");
        // A drag that ends over the field ends for the layer under it too.
        let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        assert_eq!(app.send(release, Some(at)), [Msg::Released], "{name}");
    }
}

#[test]
fn the_wheel_over_a_disabled_field_scrolls_the_page_round_it() {
    let t = plain();
    for (name, field) in FIELDS {
        let at = middle(field(&t));
        let mut app = App::new(ROOM, tall(field(&t)));
        app.wheel(at, -10.0);
        assert!(app.seen().scrolls[0].1 > 0.0, "{name}");
    }
}

#[test]
fn the_wheel_over_a_disabled_field_scrolls_the_layer_under_it() {
    let t = plain();
    for (name, field) in FIELDS {
        let at = middle(field(&t));
        let under = tall(Space::new());
        let mut app = over(under, field(&t));
        app.wheel(at, -10.0);
        assert!(app.seen().scrolls[0].1 > 0.0, "{name}");
    }
}

/// How far a page scrolls when a finger goes up from the field at its top.
fn dragged(t: &Theme, field: Make) -> f32 {
    let at = middle(field(t));
    let mut app = App::new(ROOM, tall(field(t)));
    let id = touch::Finger(0);
    let position = Point::new(at.x, at.y - 10.0);
    let down = touch::Event::FingerPressed { id, position: at };
    app.send(Event::Touch(down), Some(at));
    let moved = touch::Event::FingerMoved { id, position };
    app.send(Event::Touch(moved), Some(position));
    app.redraw();
    app.seen().scrolls[0].1
}

#[test]
fn a_finger_drag_from_a_disabled_field_does_what_one_from_an_enabled_field_does() {
    let t = plain();
    for ((name, disabled), (_, enabled)) in FIELDS.into_iter().zip(ENABLED) {
        assert_eq!(dragged(&t, disabled), dragged(&t, enabled), "{name}");
    }
}
