use iced::widget::{button, column, container, scrollable, stack, Space};
use iced::{Element, Fill, Point, Size};
use midgard_theme::{Chrome, Theme};

use crate::icon::Icon;
use crate::widget::testing::{embedded_face, App};
use crate::widget::{search_field_disabled, text_field_disabled};

const ROOM: Size = Size::new(400.0, 300.0);

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Under,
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

/// The middle of the field, in a page that has it at the top.
fn middle(element: Element<'static, Msg>) -> Point {
    let height = App::new(ROOM, element).node.size().height;
    Point::new(ROOM.width / 2.0, height / 2.0)
}

#[test]
fn a_click_on_a_disabled_field_does_not_reach_the_layer_under_it() {
    let t = embedded_face(&Theme::default());
    for (name, field) in FIELDS {
        let at = middle(field(&t));
        let under = button(Space::new().width(Fill).height(Fill))
            .width(Fill)
            .height(Fill)
            .on_press(Msg::Under);
        let top = container(field(&t)).width(Fill).height(Fill);
        let mut app = App::new(ROOM, stack![under, top]);
        assert_eq!(app.click(at), [], "{name}");
        assert_eq!(app.tap(at), [], "{name}");
        // The layer under it is there, and takes what misses the field.
        let beside = Point::new(at.x, ROOM.height - 10.0);
        assert_eq!(app.click(beside), [Msg::Under], "{name}");
    }
}

#[test]
fn the_wheel_over_a_disabled_field_scrolls_the_page() {
    let t = embedded_face(&Theme::default());
    for (name, field) in FIELDS {
        let at = middle(field(&t));
        let page = column![field(&t), Space::new().height(1000.0)];
        let mut app = App::new(ROOM, scrollable(page).width(Fill).height(Fill));
        app.wheel(at, -10.0);
        assert!(app.seen().scrolls[0].1 > 0.0, "{name}");
    }
}
