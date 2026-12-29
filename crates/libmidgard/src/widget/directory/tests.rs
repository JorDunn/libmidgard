use std::time::Duration;

use super::*;

fn file(name: &str) -> DirectoryEntry {
    DirectoryEntry::new(name, EntryKind::File)
}

/// A directory of files with these names.
fn directory(mode: SelectionMode, names: &[&str]) -> Directory {
    let mut directory = Directory::new(mode);
    directory.set_entries(names.iter().map(|name| file(name)));
    directory
}

fn many(names: &[&str]) -> Directory {
    directory(SelectionMode::Multiple, names)
}

fn text<'a>(entries: impl Iterator<Item = &'a DirectoryEntry>) -> Vec<String> {
    let name = |entry: &DirectoryEntry| entry.name.to_string_lossy().into_owned();
    entries.map(name).collect()
}

fn selected(directory: &Directory) -> Vec<String> {
    text(directory.selected())
}

fn at_cursor(directory: &Directory) -> Option<String> {
    let (entry, _) = directory.at(directory.cursor()?)?;
    Some(entry.name.to_string_lossy().into_owned())
}

fn act(directory: &mut Directory, act: Act) -> Option<DirectoryEvent> {
    directory.perform(DirectoryAction(act))
}

fn click(directory: &mut Directory, name: &str, toggle: bool, extend: bool) {
    let name = name.into();
    let click = Act::Click {
        name,
        toggle,
        extend,
    };
    assert_eq!(act(directory, click), None);
}

fn go(directory: &mut Directory, motion: Motion, extend: bool) {
    assert_eq!(act(directory, Act::Move { motion, extend }), None);
}

const DOWN: Motion = Motion::Rows { by: 1, columns: 1 };
const UP: Motion = Motion::Rows { by: -1, columns: 1 };

#[test]
fn hidden_files_and_the_filter_of_the_app_both_leave_entries_out() {
    let mut files = many(&[".b.png", "a.png", "c.txt"]);
    assert_eq!(text(files.entries()), ["a.png", "c.txt"]);
    files.set_show_hidden(true);
    assert_eq!(text(files.entries()), [".b.png", "a.png", "c.txt"]);
    files.set_filter(|entry| entry.name.as_bytes().ends_with(b".png"));
    assert_eq!(text(files.entries()), [".b.png", "a.png"]);
    files.set_show_hidden(false);
    assert_eq!(text(files.entries()), ["a.png"]);
    // The filter is for the entries of a refresh too.
    files.set_entries([file("d.png"), file("d.txt")]);
    assert_eq!(text(files.entries()), ["d.png"]);
    files.clear_filter();
    assert_eq!(text(files.entries()), ["d.png", "d.txt"]);
}

#[test]
fn a_directory_says_why_it_shows_nothing() {
    let mut files = Directory::new(SelectionMode::Single);
    assert_eq!(files.notice(), Some("Loading…"));
    files.set_entries([]);
    assert_eq!(files.notice(), Some("This folder is empty"));
    files.set_entries([file(".profile")]);
    assert_eq!(files.notice(), Some("No items to show"));
    files.set_show_hidden(true);
    assert_eq!(files.notice(), None);
    files.set_error("Permission denied");
    assert_eq!(files.notice(), Some("Permission denied"));
    assert_eq!(files.entries().len(), 0);
    files.start_loading();
    assert_eq!(files.notice(), Some("Loading…"));
}

#[test]
fn another_directory_keeps_the_order_and_what_shows_but_no_selection() {
    let mut files = many(&["a", "b"]);
    let sort = Sort {
        key: SortKey::Name,
        descending: true,
    };
    files.set_sort(sort);
    files.set_show_hidden(true);
    assert!(files.select("a"));
    files.start_loading();
    files.set_entries([file("a"), file(".b")]);
    assert_eq!(text(files.entries()), ["a", ".b"]);
    assert_eq!((files.sort(), files.show_hidden()), (sort, true));
    assert_eq!((selected(&files), files.cursor()), (vec![], None));
}

#[test]
fn single_mode_selects_one_whatever_the_modifiers() {
    let mut files = directory(SelectionMode::Single, &["a", "b", "c"]);
    click(&mut files, "a", false, false);
    click(&mut files, "c", true, false);
    assert_eq!(selected(&files), ["c"]);
    click(&mut files, "a", false, true);
    assert_eq!(selected(&files), ["a"]);
    go(&mut files, DOWN, true);
    assert_eq!(selected(&files), ["b"]);
}

#[test]
fn multiple_mode_toggles_and_extends_from_where_the_range_started() {
    let mut files = many(&["a", "b", "c", "d", "e"]);
    click(&mut files, "a", false, false);
    click(&mut files, "c", true, false);
    assert_eq!(selected(&files), ["a", "c"]);
    click(&mut files, "e", false, true);
    assert_eq!(selected(&files), ["c", "d", "e"]);
    // Back over the start, which stays.
    click(&mut files, "b", false, true);
    assert_eq!(selected(&files), ["b", "c"]);
    go(&mut files, DOWN, true);
    go(&mut files, DOWN, true);
    assert_eq!(selected(&files), ["c", "d"]);
    click(&mut files, "c", true, false);
    assert_eq!(selected(&files), ["d"]);
    go(&mut files, Motion::Last, true);
    assert_eq!(selected(&files), ["c", "d", "e"]);
    go(&mut files, UP, false);
    assert_eq!(selected(&files), ["d"]);
}

#[test]
fn the_selection_and_the_cursor_stay_on_their_entries_in_another_order() {
    for mode in [SelectionMode::Single, SelectionMode::Multiple] {
        let mut files = directory(mode, &["a", "b", "c", "d"]);
        click(&mut files, "a", false, false);
        click(&mut files, "b", true, false);
        let expected = match mode {
            SelectionMode::Single => vec!["b"],
            SelectionMode::Multiple => vec!["b", "a"],
        };
        // Twice the same column: the other way round.
        assert_eq!(act(&mut files, Act::SortBy(SortKey::Name)), None);
        assert_eq!(text(files.entries()), ["d", "c", "b", "a"]);
        assert_eq!(selected(&files), expected, "{mode:?}");
        assert_eq!(at_cursor(&files).as_deref(), Some("b"));
        // A refresh, in which every entry has another index.
        files.set_entries(["0", "d", "b", "a"].map(file));
        assert_eq!(selected(&files), expected, "{mode:?}");
        assert_eq!(at_cursor(&files).as_deref(), Some("b"));
        if mode == SelectionMode::Multiple {
            click(&mut files, "0", false, true);
            assert_eq!(selected(&files), ["b", "a", "0"], "the range starts at b");
        }
    }
}

#[test]
fn a_column_sorts_up_first_and_down_when_pressed_again() {
    let mut files = many(&["a"]);
    for (key, descending) in [
        (SortKey::Size, false),
        (SortKey::Size, true),
        (SortKey::Size, false),
        (SortKey::Modified, false),
    ] {
        assert_eq!(act(&mut files, Act::SortBy(key)), None);
        assert_eq!(files.sort(), Sort { key, descending });
    }
}

#[test]
fn an_entry_that_is_gone_is_not_selected_and_leaves_the_cursor_near() {
    let mut files = many(&["a", "b", "c", "d"]);
    click(&mut files, "c", false, false);
    click(&mut files, "d", true, false);
    files.set_entries(["a", "b"].map(file));
    assert_eq!(selected(&files), Vec::<String>::new());
    assert_eq!(at_cursor(&files).as_deref(), Some("b"));
    // The entry that took the place was not chosen, so Enter does not open it.
    assert_eq!(act(&mut files, Act::Enter), None);
    go(&mut files, UP, true);
    assert_eq!(selected(&files), ["a", "b"]);
    files.set_entries([]);
    assert_eq!(files.cursor(), None);
}

#[test]
fn a_filter_that_hides_the_selection_and_the_cursor_drops_them() {
    let mut files = many(&["a.png", "b.txt", "c.png"]);
    click(&mut files, "a.png", false, false);
    click(&mut files, "b.txt", true, false);
    files.set_filter(|entry| entry.name.as_bytes().ends_with(b".png"));
    assert_eq!(selected(&files), ["a.png"]);
    assert_eq!(at_cursor(&files).as_deref(), Some("c.png"));
    files.clear_filter();
    assert_eq!(selected(&files), ["a.png"]);
    files.set_filter(|_| false);
    assert_eq!((selected(&files), files.cursor()), (vec![], None));
    for motion in [DOWN, UP, Motion::First, Motion::Last, Motion::Next] {
        go(&mut files, motion, true);
    }
    assert_eq!(files.cursor(), None);
}

#[test]
fn the_first_step_goes_to_the_first_entry() {
    let across = Motion::Rows { by: 3, columns: 4 };
    for motion in [DOWN, UP, across, Motion::Next, Motion::Previous] {
        let mut files = many(&["a", "b", "c"]);
        go(&mut files, motion, false);
        assert_eq!(selected(&files), ["a"], "{motion:?}");
    }
}

#[test]
fn a_row_step_keeps_its_column_and_stops_at_the_ends() {
    // Rows of three: 0 1 2, 3 4 5, 6 7.
    let mut files = many(&["0", "1", "2", "3", "4", "5", "6", "7"]);
    let rows = |by| Motion::Rows { by, columns: 3 };
    for (from, by, to) in [
        ("1", 1, "4"),
        ("4", 1, "7"),
        ("7", 1, "7"),
        ("5", 1, "7"),
        ("2", -1, "2"),
        ("7", -1, "4"),
        ("7", -9, "1"),
        ("0", 9, "6"),
        ("0", isize::MAX, "6"),
        ("7", isize::MIN, "1"),
    ] {
        assert!(files.select(from));
        go(&mut files, rows(by), false);
        assert_eq!(selected(&files), [to], "{by} rows from {from}");
    }
}

#[test]
fn a_double_click_selects_its_entry_and_enter_takes_the_selection() {
    let mut files = many(&["a", "b"]);
    assert_eq!(act(&mut files, Act::Enter), None, "nothing is selected");
    let event = act(&mut files, Act::DoubleClick("b".into()));
    assert_eq!(event, Some(DirectoryEvent::Activated));
    assert_eq!(selected(&files), ["b"]);
    click(&mut files, "a", true, false);
    assert_eq!(act(&mut files, Act::Enter), Some(DirectoryEvent::Activated));
    assert_eq!(selected(&files), ["a", "b"]);
}

#[test]
fn an_action_on_an_entry_that_is_gone_does_nothing() {
    let mut files = many(&["a", "b"]);
    click(&mut files, "a", false, false);
    files.set_entries([file("a")]);
    click(&mut files, "b", false, false);
    assert_eq!(act(&mut files, Act::DoubleClick("b".into())), None);
    assert!(!files.select("b"));
    assert_eq!(selected(&files), ["a"]);
}

#[test]
fn typing_selects_the_name_and_another_action_ends_the_search() {
    let mut files = many(&["bed", "do", "eel"]);
    let now = Instant::now();
    let letter = |files: &mut Directory, letter: &str| {
        assert_eq!(act(files, Act::Type(letter.into(), now)), None);
        selected(files)
    };
    assert_eq!(letter(&mut files, "d"), ["do"]);
    assert!(files.is_searching(now));
    assert!(!files.is_searching(now + Duration::from_secs(1)));
    assert_eq!(letter(&mut files, "x"), ["do"], "nothing starts with x");
    go(&mut files, Motion::First, false);
    assert!(!files.is_searching(now));
    assert_eq!(letter(&mut files, "e"), ["eel"]);
}

#[test]
fn what_is_in_view_follows_the_view_of_this_directory_only() {
    let mut files = many(&["a", "b", "c"]);
    let old = files.epoch();
    let in_view = |epoch, places| Act::InView { epoch, places };
    act(&mut files, in_view(old, 1..3));
    assert_eq!(text(files.in_view()), ["b", "c"]);
    files.set_entries(["a", "b"].map(file));
    assert_eq!(text(files.in_view()), ["b"]);
    files.start_loading();
    files.set_entries(["x", "y"].map(file));
    act(&mut files, in_view(old, 0..2));
    assert_eq!(files.in_view().count(), 0);
}

#[test]
fn a_directory_can_go_to_another_thread() {
    fn check<T: Send + Sync + Clone>(_: &T) {}
    check(&many(&[]));
}
