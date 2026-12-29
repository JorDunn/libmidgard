use iced::widget::{row, Space};
use iced::{Element, Fill, Rectangle, Size};
use midgard_theme::{Chrome, PADDINGS};

use super::testing::{embedded_face, App};
use super::{breadcrumb, footer_strip};
use crate::style::every_theme_and_chrome;

const ROOM: Size = Size::new(400.0, 300.0);

/// The height of a strip with this content, and where the content is in it.
fn strip(t: &midgard_theme::Theme, cx: Chrome, height: f32) -> (f32, Rectangle) {
    let content = Space::new().width(50.0).height(height);
    let app = App::new(ROOM, footer_strip::<()>(t, cx, content));
    let mut node = &app.node;
    let mut at = node.bounds();
    let (mut x, mut y) = (0.0, 0.0);
    while let Some(child) = node.children().first() {
        node = child;
        x += node.bounds().x;
        y += node.bounds().y;
        at = Rectangle {
            x,
            y,
            ..node.bounds()
        };
    }
    (app.node.size().height, at)
}

#[test]
fn a_footer_strip_is_ops_strip_tall_and_grows_for_taller_content() {
    for (t, cx) in every_theme_and_chrome() {
        let least = t.sizes.ops_strip;
        for content in [10.0, 40.0, least] {
            let (height, at) = strip(&t, cx, content);
            assert_eq!(height, least);
            assert_eq!(at.y, (least - content) / 2.0);
            assert_eq!(at.x, t.sizes.popover_padding / 2.0);
        }
        let (height, at) = strip(&t, cx, 90.0);
        assert_eq!(at.height, 90.0);
        assert_eq!(height, 90.0 + 2.0 * PADDINGS.strip[0]);
        assert_eq!(at.y, PADDINGS.strip[0]);
    }
}

/// Content that fills the height gets `ops_strip`, and does not stretch the
/// strip over the window.
#[test]
fn a_footer_strip_with_content_that_fills_stays_ops_strip_tall() {
    for (t, cx) in every_theme_and_chrome() {
        let content = row![Space::new().width(Fill).height(Fill)];
        let app = App::new(ROOM, footer_strip::<()>(&t, cx, content));
        assert_eq!(app.node.size(), Size::new(ROOM.width, t.sizes.ops_strip));
    }
}

/// The scroll bar of a trail that overflows is under the pills, and a trail
/// that fits is as high as its pills.
#[test]
fn a_breadcrumb_makes_room_for_its_scroll_bar_only_when_it_overflows() {
    for (t, cx) in every_theme_and_chrome() {
        let t = embedded_face(&t);
        let trail = |width: f32| -> (Element<'static, ()>, Size) {
            let crumbs = [("Home", Some(())), ("Projects", Some(())), ("src", None)];
            (breadcrumb(&t, cx, crumbs, Fill), Size::new(width, 300.0))
        };
        let heights = |(element, room): (Element<'static, ()>, Size)| {
            let mut app = App::new(room, element);
            let seen = app.seen();
            let pill = seen.texts[0].1.height + 2.0 * PADDINGS.breadcrumb[0];
            (seen.scrolls[0].0.height, pill)
        };
        let (fits, pill) = heights(trail(600.0));
        assert_eq!(fits, pill.max(t.sizes.icon_bar));
        let (overflows, _) = heights(trail(120.0));
        assert_eq!(overflows, fits + t.sizes.gap_tight + t.sizes.progress_girth);
    }
}
