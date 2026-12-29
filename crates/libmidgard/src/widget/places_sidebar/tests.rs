use std::path::{Path, PathBuf};

use iced::advanced::widget::operation::focusable;
use iced::keyboard::key::Named;
use iced::widget::Id;
use iced::{Element, Point, Size};
use midgard_theme::{Chrome, Theme};

use super::*;
use crate::widget::places;

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Open(PathBuf),
    Trash,
    Drive,
}

use crate::style::every_theme_and_chrome;
use crate::widget::testing::{embedded_face, App};

const ROOM: Size = Size::new(400.0, 600.0);

/// Home, Music and a bookmark, then the app's Trash and a drive.
fn sidebar(t: &Theme, cx: Chrome, current: &str, drive: bool) -> Element<'static, Msg> {
    let places = places(
        Path::new("/home/kari"),
        b"XDG_MUSIC_DIR=\"$HOME/Music\"",
        b"file:///srv Served",
    );
    let row = |title: &'static str, current, on_press| PlacesRow {
        title: title.into(),
        icon: None,
        current,
        on_press,
    };
    places_sidebar(
        t,
        cx,
        "places",
        &places,
        [
            row("Trash", false, Msg::Trash),
            row("Drive", drive, Msg::Drive),
        ],
        Path::new(current),
        Msg::Open,
    )
}

fn open(path: &str) -> Msg {
    Msg::Open(path.into())
}

fn focused(current: &str, drive: bool) -> App<Msg> {
    let t = Theme::default();
    let mut app = App::new(ROOM, sidebar(&t, Chrome::Window, current, drive));
    app.operate(focusable::focus::<()>(Id::new("places")));
    app
}

#[test]
fn the_keyboard_chooses_each_place_and_row() {
    let mut app = focused("/home/kari", false);
    let mut got = app.press(Named::Enter);
    for _ in 0..4 {
        got.extend(app.press(Named::ArrowDown));
        got.extend(app.press(Named::Space));
    }
    assert_eq!(
        got,
        [
            open("/home/kari"),
            open("/home/kari/Music"),
            open("/srv"),
            Msg::Trash,
            Msg::Drive
        ]
    );
}

/// The list's focus starts at the marked entry, so Enter shows the mark.
#[test]
fn the_entry_of_the_current_directory_is_marked() {
    assert_eq!(focused("/srv/", false).press(Named::Enter), [open("/srv")]);
    // A directory that no place is: the focus starts at the first entry.
    let got = focused("/srv/deeper", false).press(Named::Enter);
    assert_eq!(got, [open("/home/kari")]);
}

#[test]
fn a_current_row_of_the_app_wins_over_a_place() {
    assert_eq!(focused("/srv", true).press(Named::Enter), [Msg::Drive]);
}

#[test]
fn pressing_a_place_sends_its_directory() {
    for (t, cx) in every_theme_and_chrome() {
        let mut app = App::new(ROOM, sidebar(&t, cx, "/", false));
        // Down the left side, each entry answers in turn.
        let mut got = Vec::new();
        for y in 0..ROOM.height as u16 {
            for message in app.click(Point::new(t.sizes.window_sidebar / 2.0, f32::from(y))) {
                if got.last() != Some(&message) {
                    got.push(message);
                }
            }
        }
        assert_eq!(
            got,
            [
                open("/home/kari"),
                open("/home/kari/Music"),
                open("/srv"),
                Msg::Trash,
                Msg::Drive
            ]
        );
    }
}

/// A sidebar with these bookmarks, then a row of the app's own with `title`.
fn labelled(bookmarks: &str, title: &str) -> App<Msg> {
    let t = embedded_face(&Theme::default());
    let places = places(Path::new(""), b"", bookmarks.as_bytes());
    let row = PlacesRow::new(title.to_owned(), Msg::Drive);
    let sidebar = places_sidebar(
        &t,
        Chrome::Window,
        "places",
        &places,
        [row],
        Path::new("/"),
        Msg::Open,
    );
    let mut app = App::new(ROOM, sidebar);
    app.operate(focusable::focus::<()>(Id::new("places")));
    app
}

fn texts(app: &mut App<Msg>) -> Vec<String> {
    app.seen().texts.into_iter().map(|(text, _)| text).collect()
}

#[test]
fn a_name_in_the_sidebar_cannot_turn_its_letters_round() {
    let controls = ['\u{61c}', '\u{200e}', '\u{200f}']
        .into_iter()
        .chain('\u{202a}'..='\u{202e}')
        .chain('\u{2066}'..='\u{2069}');
    for control in controls {
        // A label of the file, a name from the path, and a row of the app.
        let bookmarks = format!("file:///one a{control}gnp.exe\nfile:///b{control}gnp.exe");
        let mut app = labelled(&bookmarks, &format!("c{control}gnp.exe"));
        let got = texts(&mut app);
        for letter in ["a", "b", "c"] {
            let shown = format!("{letter}\u{fffd}gnp.exe");
            assert!(got.contains(&shown), "{control:?}: {got:?}");
        }
        app.press(Named::ArrowDown);
        let path = format!("/b{control}gnp.exe");
        assert_eq!(app.press(Named::Enter), [open(&path)], "the real path");
    }
}

#[test]
fn names_in_scripts_from_right_to_left_show_in_the_sidebar_as_they_are() {
    let names = ["שלום", "مرحبا ١٢", "می\u{200c}خواهم"];
    let bookmarks = format!("file:///one {}\nfile:///two {}", names[0], names[1]);
    let got = texts(&mut labelled(&bookmarks, names[2]));
    for name in names {
        assert!(got.contains(&name.to_owned()), "{name}: {got:?}");
    }
}
