use std::collections::HashMap;
use std::os::unix::ffi::OsStringExt as _;
use std::time::UNIX_EPOCH;

use iced::advanced::widget::operation::focusable;
use iced::keyboard::key::{NativeCode, Physical};
use iced::{Color, Point};

use super::*;
use crate::convert::ColorExt;
use crate::style::every_theme_and_chrome;
use crate::widget::testing::{embedded_face, App, Shot};
use crate::widget::{DirectoryEvent, EntryKind, SelectionMode, Sort};

const ROOM: Size = Size::new(500.0, 38.0 * 11.0);
/// In the name column of the first row, under the heads.
const FIRST: Point = Point::new(60.0, 38.0 + 19.0);

/// `value` for as long as the test runs, for an element that borrows it.
fn keep<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

/// An app with one view, which answers each message as an app does.
struct Files {
    app: App<DirectoryAction>,
    directory: Directory,
    look: Look,
    t: &'static Theme,
    cx: Chrome,
    images: Option<&'static HashMap<OsString, ThumbnailImage>>,
    events: Vec<DirectoryEvent>,
    /// How many messages the view has sent.
    messages: usize,
    /// The time of each click and letter. It is ahead of the real one, so that
    /// a slow machine does not make a pause between them.
    clock: Instant,
}

fn element(files: &Files) -> Element<'static, DirectoryAction> {
    let directory = keep(files.directory.clone());
    let make = match files.look {
        Look::List => directory_list,
        Look::Grid => directory_grid,
    };
    let view = make(files.t, files.cx, "files", directory, |action| action);
    match files.images {
        Some(images) => view.thumbnails(|entry| images.get(&entry.name)).into(),
        None => view.into(),
    }
}

impl Files {
    fn new(look: Look, directory: Directory) -> Self {
        Self::styled(look, directory, &Theme::default(), Chrome::Window)
    }

    fn styled(look: Look, directory: Directory, t: &Theme, cx: Chrome) -> Self {
        let mut files = Self {
            app: App::new(ROOM, space()),
            directory,
            look,
            t: keep(embedded_face(t)),
            cx,
            images: None,
            events: Vec::new(),
            messages: 0,
            clock: Instant::now() + Duration::from_secs(3600),
        };
        files.show();
        files
    }

    /// Draws the directory as it is now.
    fn show(&mut self) {
        self.app.rebuild(element(self));
        self.redraw();
    }

    fn redraw(&mut self) {
        let event = Event::Window(iced::window::Event::RedrawRequested(Instant::now()));
        let messages = self.app.send(event, None);
        self.answer(messages);
    }

    fn answer(&mut self, messages: Vec<DirectoryAction>) {
        if messages.is_empty() {
            return;
        }
        self.messages += messages.len();
        for DirectoryAction(mut act) in messages {
            if let Act::Type(_, at) = &mut act {
                *at = self.clock;
            }
            self.events
                .extend(self.directory.perform(DirectoryAction(act)));
        }
        self.show();
    }

    fn focus(&mut self) {
        self.app.operate(focusable::focus::<()>("files".into()));
        self.redraw();
    }

    fn key(&mut self, key: Named, modifiers: Modifiers) {
        let messages = self.app.press_with(key, modifiers, false);
        self.answer(messages);
    }

    fn letter(&mut self, letter: &str) {
        let key = Key::Character(letter.into());
        let messages = self.app.send(
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: key.clone(),
                modified_key: key,
                physical_key: Physical::Unidentified(NativeCode::Unidentified),
                location: keyboard::Location::Standard,
                modifiers: Modifiers::empty(),
                text: Some(letter.into()),
                repeat: false,
            }),
            None,
        );
        self.answer(messages);
    }

    fn click(&mut self, at: Point) {
        for event in [
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            let messages = self.app.send(Event::Mouse(event), Some(at));
            self.answer(messages);
        }
        let state = self.app.tree.state.downcast_mut::<State>();
        if let Some((_, at)) = &mut state.clicked {
            *at = self.clock;
        }
    }

    fn selected(&self) -> Vec<String> {
        let name = |entry: &DirectoryEntry| entry.name.to_string_lossy().into_owned();
        self.directory.selected().map(name).collect()
    }

    fn state(&self) -> &State {
        self.app.tree.state.downcast_ref()
    }

    fn built(&self) -> Range<usize> {
        self.state().shown.as_ref().expect("entries").built.clone()
    }

    /// Whether all of the entry at this place is on the screen.
    fn is_whole_in_view(&self, place: usize) -> bool {
        let state = self.state();
        let on = state.shown.as_ref().expect("entries").on;
        let top = on.geometry.corner(place).y - state.offset;
        self.built().contains(&place) && top >= 0.0 && top + on.geometry.item.height <= on.view
    }

    fn texts(&mut self) -> Vec<String> {
        let seen = self.app.seen();
        seen.texts.into_iter().map(|(text, _)| text).collect()
    }

    fn draw(&mut self) -> Shot {
        // A color that no theme has.
        self.app.draw(Color::from_rgb8(255, 0, 255), None)
    }
}

/// `count` files, named by their place.
fn numbered(mode: SelectionMode, count: usize) -> Directory {
    let mut directory = Directory::new(mode);
    directory.set_entries((0..count).map(|i| DirectoryEntry::new(i.to_string(), EntryKind::File)));
    directory
}

fn multiple(look: Look, count: usize) -> Files {
    Files::new(look, numbered(SelectionMode::Multiple, count))
}

const NONE: Modifiers = Modifiers::empty();
const LOOKS: [Look; 2] = [Look::List, Look::Grid];

#[test]
fn only_the_rows_near_the_screen_are_built_however_far_it_scrolls() {
    for look in LOOKS {
        let mut files = multiple(look, 100_000);
        assert_eq!(files.built().start, 0);
        assert!(files.built().len() < 50, "{look:?}: {:?}", files.built());
        assert!(files.texts().len() < 100);
        for scroll in [-1_000.0, -1_000_000.0, -9_000_000.0, 300_000.0] {
            files.app.wheel(Point::new(50.0, 200.0), scroll);
            let state = files.state();
            let on = state.shown.as_ref().expect("entries").on;
            let on_screen = on.geometry.on_screen(state.offset, on.view, 100_000);
            let built = files.built();
            assert!(!on_screen.is_empty() && on_screen.start > 0);
            assert!(built.start <= on_screen.start && on_screen.end <= built.end);
            assert!(built.len() < 50, "{look:?}: {built:?}");
        }
        assert_eq!(files.messages, 0, "scrolling is not the app's business");
    }
}

#[test]
fn the_cursor_comes_into_view_from_rows_that_were_not_built() {
    for look in LOOKS {
        let mut files = multiple(look, 100_000);
        files.focus();
        files.key(Named::End, NONE);
        assert_eq!(files.selected(), ["99999"]);
        assert!(files.is_whole_in_view(99_999), "{look:?}");
        files.key(Named::ArrowUp, NONE);
        let above = files.directory.cursor().expect("a cursor");
        assert!(above < 99_999 && files.is_whole_in_view(above));
        files.key(Named::Home, NONE);
        assert!(files.is_whole_in_view(0));
        assert!(files.directory.select("5432"));
        files.show();
        assert!(files.is_whole_in_view(5432), "{look:?}");
        // The wheel can leave the cursor behind, and the next key goes back.
        files.app.wheel(Point::new(50.0, 200.0), 200_000.0);
        assert!(!files.is_whole_in_view(5432));
        files.key(Named::ArrowDown, NONE);
        assert!(files.is_whole_in_view(files.directory.cursor().expect("a cursor")));
    }
}

#[test]
fn the_keys_move_by_a_row_a_tile_and_a_page() {
    // The list shows ten rows. The grid has four columns and less than three
    // rows, and a page of it is two.
    let steps = [
        (Named::ArrowDown, 0, 0),
        (Named::ArrowDown, 1, 4),
        (Named::PageDown, 11, 12),
        (Named::ArrowRight, 11, 13),
        (Named::ArrowLeft, 11, 12),
        (Named::ArrowUp, 10, 8),
        (Named::PageUp, 0, 0),
        (Named::End, 99, 99),
        (Named::Home, 0, 0),
    ];
    let mut list = multiple(Look::List, 100);
    let mut grid = multiple(Look::Grid, 100);
    list.focus();
    grid.focus();
    for (key, in_list, in_grid) in steps {
        list.key(key, NONE);
        grid.key(key, NONE);
        assert_eq!(list.selected(), [in_list.to_string()], "{key:?}");
        assert_eq!(grid.selected(), [in_grid.to_string()], "{key:?}");
    }
    list.key(Named::ArrowDown, Modifiers::SHIFT);
    assert_eq!(list.selected(), ["0", "1"]);
    grid.key(Named::ArrowDown, Modifiers::SHIFT);
    assert_eq!(grid.selected(), ["0", "1", "2", "3", "4"]);
}

#[test]
fn clicks_select_and_a_second_one_activates() {
    let row = |i: f32| Point::new(FIRST.x, FIRST.y + 38.0 * i);
    let mut files = multiple(Look::List, 20);
    files.click(row(1.0));
    assert_eq!(files.selected(), ["1"]);
    files.app.hold(Modifiers::CTRL);
    files.click(row(3.0));
    files.click(row(3.0));
    files.click(row(3.0));
    assert_eq!(files.selected(), ["1", "3"]);
    files.app.hold(Modifiers::SHIFT);
    files.click(row(5.0));
    assert_eq!(files.selected(), ["3", "4", "5"]);
    assert_eq!(
        files.events,
        [],
        "a click with a modifier is no double-click"
    );
    files.app.hold(NONE);
    files.click(row(2.0));
    assert_eq!(files.events, []);
    files.click(row(2.0));
    assert_eq!(files.events, [DirectoryEvent::Activated]);
    files.click(row(2.0));
    assert_eq!(files.events.len(), 1, "a third click starts again");
    assert_eq!(files.selected(), ["2"]);

    let mut grid = multiple(Look::Grid, 20);
    // The second tile of the second row.
    let tile = Point::new(12.0 + 108.0 + 48.0, 12.0 + 142.0 + 48.0);
    grid.click(tile);
    grid.click(tile);
    assert_eq!(grid.selected(), ["5"]);
    assert_eq!(grid.events, [DirectoryEvent::Activated]);
}

#[test]
fn two_clicks_are_a_double_click_only_on_one_entry_and_in_time() {
    let click = |state: &mut State, name: &str, at| state.click(name.into(), at);
    let is_double = |act| matches!(act, Act::DoubleClick(_));
    let mut state = State::default();
    let start = Instant::now();
    assert!(!is_double(click(&mut state, "a", start)));
    assert!(!is_double(click(&mut state, "b", start)));
    let late = start + DOUBLE_CLICK + Duration::from_millis(1);
    assert!(!is_double(click(&mut state, "b", late)));
    assert!(is_double(click(&mut state, "b", late + DOUBLE_CLICK)));
}

#[test]
fn a_press_that_a_refresh_moves_to_another_entry_is_no_click() {
    let mut files = multiple(Look::List, 3);
    let press = mouse::Event::ButtonPressed(mouse::Button::Left);
    files.app.send(Event::Mouse(press), Some(FIRST));
    let entry = |name: &str| DirectoryEntry::new(name, EntryKind::File);
    files.directory.set_entries(["!", "0", "1"].map(entry));
    files.show();
    let release = mouse::Event::ButtonReleased(mouse::Button::Left);
    let messages = files.app.send(Event::Mouse(release), Some(FIRST));
    assert_eq!(messages, []);
}

#[test]
fn enter_activates_the_selection_once_and_is_else_left_to_the_app() {
    let mut files = multiple(Look::List, 3);
    files.focus();
    assert_eq!(files.app.press(Named::Enter), []);
    assert!(!files.app.captured, "nothing is selected");
    files.key(Named::ArrowDown, NONE);
    let messages = files.app.press(Named::Enter);
    assert!(files.app.captured);
    files.answer(messages);
    assert_eq!(files.events, [DirectoryEvent::Activated]);
    // The app opens a directory while the user still holds the key.
    files.directory.start_loading();
    files.show();
    let held = files.app.press_with(Named::Enter, NONE, true);
    assert_eq!(held, []);
    assert!(files.app.captured, "a held key does not accept the dialog");
}

#[test]
fn enter_right_after_a_first_selection_is_for_that_entry() {
    let down = |files: &mut Files| files.app.press(Named::ArrowDown);
    let click = |files: &mut Files| files.app.click(FIRST);
    let actions: [fn(&mut Files) -> Vec<DirectoryAction>; 2] = [down, click];
    for select in actions {
        let mut files = multiple(Look::List, 3);
        files.focus();
        // Both events come before the app handles a message.
        let mut messages = select(&mut files);
        messages.extend(files.app.press(Named::Enter));
        assert!(files.app.captured, "not for the button of a dialog");
        files.answer(messages);
        assert_eq!(files.events, [DirectoryEvent::Activated]);
        assert_eq!(files.selected(), ["0"]);

        // What the view sent for one directory says nothing about the next.
        files.directory = numbered(SelectionMode::Multiple, 3);
        files.show();
        assert_eq!(files.app.press(Named::Enter), []);
        assert!(!files.app.captured, "nothing is selected");
    }
}

#[test]
fn other_keys_and_all_keys_without_the_focus_are_left_to_the_app() {
    let mut files = multiple(Look::List, 3);
    assert_eq!(files.app.press(Named::ArrowDown), []);
    assert!(!files.app.captured);
    files.focus();
    for (key, modifiers) in [
        (Named::Escape, NONE),
        (Named::Backspace, NONE),
        (Named::ArrowLeft, NONE),
        (Named::ArrowRight, NONE),
        (Named::ArrowUp, Modifiers::ALT),
        (Named::Home, Modifiers::CTRL),
        (Named::End, Modifiers::CTRL | Modifiers::SHIFT),
    ] {
        assert_eq!(files.app.press_with(key, modifiers, false), []);
        assert!(!files.app.captured, "{key:?} with {modifiers:?}");
    }
}

#[test]
fn letters_go_to_the_next_name_that_starts_with_them() {
    let entry = |name: &str| DirectoryEntry::new(name, EntryKind::File);
    let names = ["a b", "ab", "b", "ba"];
    let mut files = multiple(Look::Grid, 0);
    files.directory.set_entries(names.map(entry));
    files.show();
    files.focus();
    files.letter(" ");
    assert!(!files.app.captured, "a space starts no search");
    files.letter("B");
    assert_eq!(files.selected(), ["b"]);
    files.letter("a");
    assert_eq!(files.selected(), ["ba"]);
    files.key(Named::End, NONE);
    files.letter("a");
    files.letter(" ");
    assert_eq!(files.selected(), ["a b"]);
}

#[test]
fn a_press_on_a_head_sorts_and_turns_the_order_round() {
    let mut files = multiple(Look::List, 3);
    let head = Point::new(FIRST.x - 40.0, 19.0);
    for descending in [true, false] {
        files.click(head);
        let key = SortKey::Name;
        assert_eq!(files.directory.sort(), Sort { key, descending });
    }
    files.click(Point::new(ROOM.width - 160.0, 19.0));
    assert_eq!(files.directory.sort().key, SortKey::Modified);
}

/// Names that a file can have on Linux, or that an app can make up.
fn hostile() -> Vec<OsString> {
    vec![
        "a".into(),
        "".into(),
        "wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww".into(),
        "x".repeat(100_000).into(),
        "名".repeat(255).into(),
        "e\u{301}\u{302}".repeat(500).into(),
        "two\nlines\r\n\u{2028}and\ttabs\0\u{1b}[31m".into(),
        "\n".repeat(200).into(),
        "\u{202e}gnp.exe".into(),
        OsString::from_vec(vec![0xff; 255]),
        OsString::from_vec(vec![b'a', 0xc3, b'\n', 0xf0, 0x9f]),
    ]
}

#[test]
fn no_name_changes_the_height_of_a_row_or_a_tile() {
    for (t, cx) in every_theme_and_chrome() {
        for look in LOOKS {
            let mut directory = Directory::new(SelectionMode::Multiple);
            directory.set_entries(hostile().into_iter().map(|name| {
                let mut entry = DirectoryEntry::new(name, EntryKind::File);
                entry.is_symlink = true;
                entry.size = u64::MAX;
                entry.modified = Some(UNIX_EPOCH);
                entry
            }));
            let mut files = Files::styled(look, directory, &t, cx);
            files.app.resize(Size::new(500.0, 900.0));
            assert_eq!(files.built().len(), hostile().len());

            let line = match look {
                Look::List => t.typography.roles.body.size,
                Look::Grid => t.typography.roles.secondary.size,
            };
            for (text, bounds) in files.app.seen().texts {
                assert!(bounds.height < 2.0 * line, "{text:?} has one line");
                assert!(!text.contains(char::is_control));
                if text.starts_with("xxx") || text.starts_with("名") {
                    assert!(text.ends_with('…'), "{text:?} is cut");
                }
            }
            let height = |node: &layout::Node| node.size().height;
            // The view, its column, the scrollable, the items.
            let items = &files.app.node.children()[0].children()[1].children()[0];
            let expected = match look {
                Look::List => t.sizes.list_row,
                Look::Grid => t.sizes.grid_tile + t.sizes.grid_tile_label,
            };
            assert_eq!(items.children().len(), hostile().len());
            assert!(items.children().iter().all(|item| height(item) == expected));
            files.draw();
            files.focus();
            files.letter("w");
            assert_eq!(files.selected().len(), 1);
        }
    }
}

/// Files with these names, in a view that is high enough for all of them.
fn named(look: Look, names: &[&str]) -> Files {
    let mut directory = Directory::new(SelectionMode::Single);
    directory.set_entries((names.iter()).map(|name| DirectoryEntry::new(*name, EntryKind::File)));
    let mut files = Files::new(look, directory);
    files.app.resize(Size::new(500.0, 900.0));
    assert_eq!(files.built().len(), names.len());
    files
}

#[test]
fn a_name_cannot_turn_its_letters_round() {
    let controls = ['\u{61c}', '\u{200e}', '\u{200f}']
        .into_iter()
        .chain('\u{202a}'..='\u{202e}')
        .chain('\u{2066}'..='\u{2069}');
    for look in LOOKS {
        for control in controls.clone() {
            let name = format!("a{control}gnp.exe");
            let mut files = named(look, &[&name]);
            let texts = files.texts();
            let shown = "a\u{fffd}gnp.exe".to_owned();
            assert!(texts.contains(&shown), "{look:?}, {control:?}: {texts:?}");
            files.focus();
            files.key(Named::Home, NONE);
            assert_eq!(files.selected(), [name], "the app gets the real name");
        }
    }
}

#[test]
fn names_in_scripts_from_right_to_left_show_as_they_are() {
    let names = ["שלום.txt", "مرحبا ١٢.pdf", "می\u{200c}خواهم.md"];
    for look in LOOKS {
        let texts = named(look, &names).texts();
        for name in names {
            assert!(texts.contains(&name.to_owned()), "{name}: {texts:?}");
        }
    }
}

#[test]
fn a_long_name_without_any_width_is_cut_before_it_is_shaped() {
    for look in LOOKS {
        for letter in ["\u{301}", "\u{200b}", "\u{200d}"] {
            // The text of the widget is what it shapes.
            let texts = named(look, &[&letter.repeat(20_000)]).texts();
            let name = (texts.iter().find(|text| text.contains(letter))).expect("the name");
            assert!(name.chars().count() <= 256, "{letter:?}");
            assert!(name.ends_with('…'), "{letter:?} is cut");
            // As long as a name can be on Linux.
            let whole = letter.repeat(255 / letter.len());
            assert!(named(look, &[&whole]).texts().contains(&whole));
        }
    }
}

#[test]
fn the_size_and_the_date_do_not_read_as_one_value() {
    for (t, cx) in every_theme_and_chrome() {
        let mut directory = Directory::new(SelectionMode::Single);
        directory.set_entries([80_794, 1023 * 1024 + 900].map(|size| {
            let mut entry = DirectoryEntry::new(size.to_string(), EntryKind::File);
            entry.size = size;
            entry.modified = Some(UNIX_EPOCH);
            entry
        }));
        let texts = Files::styled(Look::List, directory, &t, cx)
            .app
            .seen()
            .texts;
        let sizes = texts.iter().filter(|(text, _)| text.ends_with(" KB"));
        let dates = texts.iter().filter(|(text, _)| text.starts_with("1970"));
        let pairs: Vec<_> = sizes.zip(dates).collect();
        assert_eq!(pairs.len(), 2);
        for ((size, at), (_, date)) in pairs {
            let apart = date.x - (at.x + at.width);
            // More than two letters of the mono family.
            let least = 1.5 * t.typography.roles.secondary.size;
            assert!(apart >= least, "{size:?} is {apart} from its date");
        }
    }
}

#[test]
fn a_name_in_wide_letters_stays_in_its_column() {
    for (look, room) in [(Look::List, 192.0), (Look::Grid, 88.0)] {
        for is_symlink in [false, true] {
            let mut entry = DirectoryEntry::new("W".repeat(40), EntryKind::File);
            entry.is_symlink = is_symlink;
            let mut directory = Directory::new(SelectionMode::Single);
            directory.set_entries([entry]);
            let texts = Files::new(look, directory).app.seen().texts;
            let (_, bounds) = (texts.iter())
                .find(|(text, _)| text.starts_with("WWW"))
                .expect("the name");
            assert!(bounds.width <= room, "{look:?}: {bounds:?}");
        }
    }
}

#[test]
fn a_narrow_low_or_unlimited_view_still_builds_a_few_rows() {
    for look in LOOKS {
        let mut files = multiple(look, 100_000);
        files.focus();
        files.key(Named::End, NONE);
        for (width, height) in [
            (0.0, 0.0),
            (30.0, 30.0),
            (500.0, 39.0),
            (f32::INFINITY, f32::INFINITY),
        ] {
            files.app.resize(Size::new(width, height));
            assert!(files.built().len() < 200, "{width} by {height}");
        }
    }
}

#[test]
fn a_change_of_size_or_look_keeps_the_place() {
    let mut files = multiple(Look::Grid, 1000);
    files.focus();
    assert!(files.directory.select("500"));
    files.show();
    files.app.resize(Size::new(250.0, 200.0));
    assert!(files.is_whole_in_view(500), "the cursor stays in view");
    files.app.resize(ROOM);
    assert!(files.is_whole_in_view(500));
    files.look = Look::List;
    files.show();
    assert!(files.is_whole_in_view(500));
    assert!(files.state().focused);

    // Scrolled away from the cursor, the first item stays.
    files.app.wheel(Point::new(50.0, 200.0), 38.0 * 300.0);
    let first = (files.state().offset / 38.0) as usize;
    files.look = Look::Grid;
    files.show();
    assert!(files.is_whole_in_view(first));
}

#[test]
fn many_changes_of_size_do_not_move_the_first_items_away() {
    let mut files = multiple(Look::Grid, 100_000);
    /// The items of the first row on the screen.
    fn first_row(files: &Files) -> Range<usize> {
        let on = files.state().shown.as_ref().expect("entries").on;
        let on_screen = (on.geometry).on_screen(files.state().offset, on.view, 100_000);
        on_screen.start..on_screen.start + on.geometry.columns
    }
    files.app.wheel(Point::new(50.0, 200.0), -710_050.0);
    // Once more from where the user scrolls to in between.
    for room in [ROOM, Size::new(400.0, 300.0)] {
        files.app.resize(room);
        files.app.wheel(Point::new(50.0, 200.0), -5000.0);
        let (top, offset) = (first_row(&files).start, files.state().offset);
        assert!(top > 0);
        for step in 0..160_u8 {
            let width = 130.0 + 60.0 * f32::from(step % 13);
            files.app.resize(Size::new(width, 300.0 + f32::from(step)));
            let row = first_row(&files);
            assert!(row.contains(&top), "{width} wide, step {step}: {row:?}");
            let before = files.state().offset;
            files.show();
            assert_eq!(files.state().offset, before, "only a change of size moves");
        }
        files.app.resize(room);
        assert_eq!(files.state().offset, offset);
    }
}

#[test]
fn a_refresh_keeps_the_scrolling_and_another_directory_starts_at_the_top() {
    let mut files = multiple(Look::List, 1000);
    files.app.wheel(Point::new(50.0, 200.0), -5000.0);
    let refresh =
        |count: usize| (0..count).map(|i| DirectoryEntry::new(i.to_string(), EntryKind::File));
    files.directory.set_entries(refresh(990));
    files.show();
    assert_eq!(files.state().offset, 5000.0);
    // Fewer entries than it was scrolled past.
    files.directory.set_entries(refresh(20));
    files.show();
    assert_eq!(files.state().offset, 20.0 * 38.0 - 380.0);
    assert!(files.is_whole_in_view(19));
    files.directory.start_loading();
    files.directory.set_entries(refresh(1000));
    files.show();
    assert_eq!(files.state().offset, 0.0);
}

#[test]
fn a_view_with_nothing_to_show_says_why_and_keeps_the_focus() {
    for look in LOOKS {
        let mut files = Files::new(look, Directory::new(SelectionMode::Single));
        assert_eq!(files.texts(), ["Loading…"]);
        files.app.tab();
        assert_eq!(files.app.stops(), (Some(0), 1));
        files.key(Named::ArrowDown, NONE);
        files.directory.set_error("Permission denied");
        files.show();
        assert_eq!(files.texts(), ["Permission denied"]);
        files.directory.set_entries([]);
        files.show();
        assert_eq!(files.texts(), ["This folder is empty"]);
        files.key(Named::End, NONE);
        files.letter("a");
        assert_eq!(files.messages, 0);

        // One entry.
        files.directory = numbered(SelectionMode::Single, 1);
        files.show();
        assert_eq!(files.app.stops(), (Some(0), 1));
        files.key(Named::End, NONE);
        files.key(Named::ArrowDown, NONE);
        files.key(Named::PageDown, NONE);
        assert_eq!(files.selected(), ["0"]);
        files.click(Point::new(ROOM.width + 5.0, 5.0));
        assert_eq!(files.app.stops().0, None, "a press outside");
    }
}

fn rgba(color: midgard_theme::Color) -> [u8; 4] {
    color.into_iced().into_rgba8()
}

#[test]
fn the_ring_shows_with_the_focus_only_and_inside_a_selected_item() {
    for (t, cx) in every_theme_and_chrome() {
        let g = t.ground(cx);
        let ring = t.geometry.stroke.ring;
        for look in LOOKS {
            let directory = numbered(SelectionMode::Multiple, 3);
            let mut files = Files::styled(look, directory, &t, cx);
            // The middle of the left side of the first item.
            let edge = match look {
                Look::List => Point::new(0.0, FIRST.y),
                Look::Grid => Point::new(12.0, 12.0 + 65.0),
            };
            let at = |shot: &Shot, inset: f32| shot.at(edge + Vector::new(inset, 0.0));
            files.focus();
            let view_edge = Point::new(ring / 2.0, ROOM.height / 2.0);
            let shot = files.draw();
            assert_eq!(shot.at(view_edge), rgba(g.interaction.focus), "no cursor");

            files.key(Named::Home, NONE);
            let shot = files.draw();
            assert_eq!(at(&shot, ring / 2.0), rgba(g.interaction.focus));
            assert_eq!(at(&shot, 1.5 * ring), rgba(g.interaction.on_selection));
            assert_ne!(shot.at(view_edge), rgba(g.interaction.focus));

            // Not selected: the ring at its edge.
            files.app.hold(Modifiers::CTRL);
            files.click(edge + Vector::new(20.0, 0.0));
            assert_eq!(files.selected(), Vec::<String>::new());
            let shot = files.draw();
            assert_eq!(at(&shot, ring / 2.0), rgba(g.interaction.focus));

            files.app.hold(NONE);
            files.key(Named::Home, NONE);
            files.click(Point::new(ROOM.width + 5.0, 5.0));
            let shot = files.draw();
            assert_eq!(
                at(&shot, 1.5 * ring),
                rgba(g.interaction.selection),
                "no focus"
            );
        }
    }
}

#[test]
fn a_thumbnail_takes_the_place_of_the_icon_and_the_app_knows_which_to_load() {
    let square = Size::new(96, 96);
    let pixels = [255, 0, 0, 255].repeat(96 * 96);
    let image = ThumbnailImage::new(square, pixels, square).expect("an image");
    for (look, middle) in [
        (Look::List, Point::new(8.0 + 8.0, FIRST.y)),
        (Look::Grid, Point::new(12.0 + 48.0, 12.0 + 48.0)),
    ] {
        let mut files = multiple(look, 1000);
        assert_eq!(files.directory.in_view().count(), 0, "nobody asked");
        let red = [255, 0, 0, 255];
        assert_ne!(files.draw().at(middle), red);
        files.images = Some(keep(HashMap::from([(OsString::from("0"), image.clone())])));
        files.show();
        assert_eq!(files.draw().at(middle), red);
        assert_eq!(files.messages, 1, "once, not at each frame");
        let in_view = files.directory.in_view().count();
        assert_eq!(in_view, files.built().len());

        let wheel = mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -9000.0 },
        };
        let messages = files.app.send(Event::Mouse(wheel), Some(middle));
        files.answer(messages);
        files.redraw();
        let first = files.directory.in_view().next().expect("an entry");
        assert_eq!(first.name, files.built().start.to_string().as_str());
    }
}

#[test]
fn the_app_can_write_the_dates() {
    let mut directory = Directory::new(SelectionMode::Single);
    let mut entry = DirectoryEntry::new("a", EntryKind::Directory);
    entry.modified = Some(UNIX_EPOCH);
    directory.set_entries([entry]);
    let mut files = Files::new(Look::List, directory);
    let row = |texts: Vec<String>| texts[3..].to_vec();
    assert_eq!(row(files.texts()), ["a", "", "1970-01-01 00:00"]);
    let directory = keep(files.directory.clone());
    let view = directory_list(files.t, files.cx, "files", directory, |action| action);
    files.app.show(view.dates(|_| "long ago".to_owned()));
    assert_eq!(row(files.texts()), ["a", "", "long ago"]);
}
