use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use iced::advanced::widget::operation::focusable;
use iced::keyboard::key::Named;
use iced::widget::Id;
use iced::{Element, Point, Size};
use midgard_theme::{Chrome, Theme};

use super::*;
use crate::style::every_theme_and_chrome;
use crate::widget::testing::{embedded_face, App};

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Open(PathBuf),
    Input(String),
    Submit,
}

const ROOM: Size = Size::new(800.0, 100.0);

fn seg(label: &str, path: &str) -> (String, PathBuf) {
    (label.to_owned(), PathBuf::from(path))
}

#[test]
fn the_root_is_one_segment() {
    assert_eq!(segments(Path::new("/")), [seg("/", "/")]);
}

#[test]
fn a_deep_path_has_a_segment_for_each_directory() {
    assert_eq!(
        segments(Path::new("/home/kari//src/ui/")),
        [
            seg("/", "/"),
            seg("home", "/home"),
            seg("kari", "/home/kari"),
            seg("src", "/home/kari/src"),
            seg("ui", "/home/kari/src/ui"),
        ]
    );
}

#[test]
fn a_parent_reference_stays_in_the_directories_after_it() {
    assert_eq!(
        segments(Path::new("/a/../b")),
        [
            seg("/", "/"),
            seg("a", "/a"),
            seg("..", "/a/.."),
            seg("b", "/a/../b"),
        ]
    );
}

#[test]
fn an_empty_path_has_no_segment() {
    assert_eq!(segments(Path::new("")), []);
}

#[test]
fn a_path_that_is_not_utf_8_keeps_its_bytes() {
    let path = Path::new(OsStr::from_bytes(b"/a\xff/b"));
    let got = segments(path);
    assert_eq!(got[1].0, "a\u{FFFD}");
    assert_eq!(got[1].1.as_os_str().as_bytes(), b"/a\xff");
    assert_eq!(got[2].1, path);
}

#[test]
fn a_line_break_in_a_name_shows_as_a_space() {
    assert_eq!(segments(Path::new("/a\nb"))[1].0, "a b");
}

#[test]
fn a_name_in_the_trail_cannot_turn_its_letters_round() {
    let t = embedded_face(&Theme::default());
    let controls = ['\u{61c}', '\u{200e}', '\u{200f}']
        .into_iter()
        .chain('\u{202a}'..='\u{202e}')
        .chain('\u{2066}'..='\u{2069}');
    for control in controls {
        let directory = format!("/a{control}gnp.exe");
        let path = format!("{directory}/b");
        let mut app = App::new(ROOM, bar(&t, Chrome::Window, &path, None));
        let got = press(&mut app, "a\u{fffd}gnp.exe");
        assert_eq!(got, [Msg::Open(directory.into())], "the real path");
    }
}

#[test]
fn names_in_scripts_from_right_to_left_show_in_the_trail_as_they_are() {
    let t = embedded_face(&Theme::default());
    let names = ["שלום", "مرحبا ١٢", "می\u{200c}خواهم"];
    let path = format!("/{}", names.join("/"));
    let mut app = App::new(ROOM, bar(&t, Chrome::Window, &path, None));
    let texts = app.seen().texts;
    for name in names {
        assert!(
            texts.iter().any(|(text, _)| text == name),
            "{name}: {texts:?}"
        );
    }
}

#[test]
fn a_long_name_is_cut_before_it_is_shaped() {
    let label = &segments(Path::new(&format!("/{}", "\u{200b}".repeat(20_000))))[1].0;
    assert_eq!(label.chars().count(), 256);
    assert!(label.ends_with('…'));
}

fn bar(t: &Theme, cx: Chrome, path: &str, edit: Option<&str>) -> Element<'static, Msg> {
    path_bar(
        t,
        cx,
        Path::new(path),
        edit,
        Id::new("path"),
        Msg::Open,
        Msg::Input,
        Msg::Submit,
    )
}

/// Presses the crumb with this label.
fn press(app: &mut App<Msg>, label: &str) -> Vec<Msg> {
    let texts = app.seen().texts;
    let (_, bounds) = texts.iter().find(|(text, _)| text == label).expect(label);
    let at: Point = bounds.center();
    app.click(at)
}

#[test]
fn pressing_a_segment_sends_its_directory() {
    for (t, cx) in every_theme_and_chrome() {
        let t = embedded_face(&t);
        let mut app = App::new(ROOM, bar(&t, cx, "/home/kari/src", None));
        assert_eq!(press(&mut app, "home"), [Msg::Open("/home".into())]);
        assert_eq!(press(&mut app, "/"), [Msg::Open("/".into())]);
        assert_eq!(press(&mut app, "src"), []);
    }
}

#[test]
fn the_field_takes_focus_by_its_id_and_sends_submit() {
    let t = Theme::default();
    let mut app = App::new(ROOM, bar(&t, Chrome::Window, "/srv", Some("/srv/x")));
    assert_eq!(app.press(Named::Enter), []);
    app.operate(focusable::focus::<()>(Id::new("path")));
    assert_eq!(app.press(Named::Enter), [Msg::Submit]);
}

#[test]
fn a_change_of_the_text_sends_the_new_text() {
    let t = Theme::default();
    let mut app = App::new(ROOM, bar(&t, Chrome::Window, "/", Some("/srv")));
    app.operate(focusable::focus::<()>(Id::new("path")));
    // The cursor of a field focused this way is at the end.
    assert_eq!(app.press(Named::Backspace), [Msg::Input("/sr".into())]);
}

#[test]
fn the_bar_is_as_high_with_the_field_as_with_the_trail() {
    for (t, cx) in every_theme_and_chrome() {
        let t = embedded_face(&t);
        let trail = App::new(ROOM, bar(&t, cx, "/srv", None));
        let field = App::new(ROOM, bar(&t, cx, "/srv", Some("/srv")));
        assert_eq!(trail.node.size().height, field.node.size().height);
    }
}

/// The trail of a deep path has no room for its bar beside the names, so the
/// bar is under them, inside the height of the path bar.
#[test]
fn a_trail_that_overflows_keeps_its_height_and_its_scroll_bar_off_the_names() {
    let deep = "/home/kari/projects/libmidgard/crates/libmidgard/src/widget";
    for (t, cx) in every_theme_and_chrome() {
        let t = embedded_face(&t);
        let room = Size::new(240.0, 100.0);
        let mut trail = App::new(room, bar(&t, cx, deep, None));
        let field = App::new(room, bar(&t, cx, deep, Some(deep)));
        assert_eq!(trail.node.size().height, field.node.size().height);
        let seen = trail.seen();
        let scroll = seen.scrolls[0].0;
        assert!(scroll.y >= 0.0, "{scroll:?}");
        assert!(scroll.y + scroll.height <= trail.node.size().height);
        let pill = seen.texts[0].1.height + 2.0 * midgard_theme::PADDINGS.breadcrumb[0];
        assert!(scroll.height >= pill + t.sizes.progress_girth + t.sizes.gap_tight);
    }
}
