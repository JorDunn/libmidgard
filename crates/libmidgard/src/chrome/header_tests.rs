use iced::keyboard::{key::Named, Modifiers};
use iced::{mouse, Event, Point, Rectangle, Size};

use super::*;
use crate::style::every_theme_and_chrome;
use crate::widget::testing::{embedded_face, App};

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Close,
    Drag,
    Maximize,
}

const ROOM: Size = Size::new(320.0, 46.0);

fn header(t: &Theme, cx: Chrome) -> App<Msg> {
    let t = embedded_face(t);
    App::new(
        ROOM,
        window_header(
            &t,
            cx,
            "Settings",
            Msg::Close,
            Msg::Drag,
            Some(Msg::Maximize),
        ),
    )
}

#[test]
fn the_close_button_is_the_one_stop() {
    let mut app = header(&Theme::default(), Chrome::Window);
    assert_eq!(app.stops(), (None, 1));
    app.tab();
    assert_eq!(app.stops(), (Some(0), 1));
    let mut app = header(&Theme::default(), Chrome::Window);
    app.shift_tab();
    assert_eq!(app.stops(), (Some(0), 1));
}

#[test]
fn enter_and_space_close_once() {
    for named in [Named::Enter, Named::Space] {
        let mut app = header(&Theme::default(), Chrome::Window);
        assert_eq!(app.press(named), [], "no focus, no close");
        app.tab();
        assert_eq!(app.press(named), [Msg::Close]);
        assert!(app.captured);
        let held = app.press_with(named, Modifiers::empty(), true);
        assert_eq!(held, []);
        assert!(app.captured);
    }
}

#[test]
fn a_press_on_the_whole_target_closes_and_does_not_drag() {
    for (t, cx) in every_theme_and_chrome() {
        let mut app = header(&t, cx);
        let stop = app.seen().stops[0];
        let corner = Point::new(stop.x + 0.5, stop.y + 0.5);
        assert_eq!(app.click(corner), [Msg::Close], "{} {cx:?}", t.name);
    }
    let mut app = header(&Theme::default(), Chrome::Window);
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let got = app.send(press, Some(Point::new(100.0, 23.0)));
    assert_eq!(got, [Msg::Drag]);
}

#[test]
fn the_target_is_a_bar_target_and_the_glyph_has_not_moved() {
    for (t, cx) in every_theme_and_chrome() {
        let case = format!("{} {cx:?}", t.name);
        let stop = header(&t, cx).seen().stops[0];
        assert_eq!(stop.height, t.sizes.hit_target_bar, "{case}");
        // The button is 40 wide, `HEADER_INSET` from the edge.
        assert_eq!(stop.center().x, ROOM.width - HEADER_INSET - 20.0, "{case}");
        assert_eq!(stop.center().y, ROOM.height / 2.0, "{case}");
    }
}

#[test]
fn the_focused_button_shows_the_ring_inside_the_header() {
    for (t, cx) in every_theme_and_chrome() {
        let case = format!("{} {:?} {cx:?}", t.name, t.mode);
        let mut app = header(&t, cx);
        let ground = t.ground(cx).surface.base.into_iced();
        let focus = t.ground(cx).interaction.focus.into_iced().into_rgba8();
        let stop = app.seen().stops[0];
        assert!(
            Rectangle::with_size(ROOM).intersection(&stop) == Some(stop),
            "{case}: {stop:?} is not in the header"
        );
        let middle = stop.center();
        let edges = [
            Point::new(middle.x, stop.y + 1.0),
            Point::new(middle.x, stop.y + stop.height - 1.0),
            Point::new(stop.x + 1.0, middle.y),
            Point::new(stop.x + stop.width - 1.0, middle.y),
        ];
        let rest = app.draw(ground, None);
        app.tab();
        let shown = app.draw(ground, None);
        assert_eq!(app.seen().stops[0], stop, "{case}");
        for at in edges {
            assert_eq!(shown.at(at), focus, "{case}: {at:?}");
            assert_ne!(rest.at(at), focus, "{case}: {at:?}");
        }
    }
}

#[test]
fn a_pointer_press_does_not_give_the_close_button_the_focus() {
    let left = mouse::Button::Left;
    let press = Event::Mouse(mouse::Event::ButtonPressed(left));
    let release = Event::Mouse(mouse::Event::ButtonReleased(left));
    for tabs in [0, 1] {
        let mut app = header(&Theme::default(), Chrome::Window);
        for _ in 0..tabs {
            app.tab();
        }
        let at = app.seen().stops[0].center();
        let away = Point::new(100.0, 23.0);
        assert_eq!(app.send(press.clone(), Some(at)), []);
        assert_eq!(app.send(release.clone(), Some(away)), []);
        assert_eq!(app.stops(), (None, 1), "{tabs}");
        for named in [Named::Enter, Named::Space] {
            assert_eq!(app.press(named), [], "{tabs}");
        }
        // The Tab key still reaches it.
        app.tab();
        assert_eq!(app.press(Named::Enter), [Msg::Close]);
    }
}
