use super::*;

use iced::advanced::widget::{tree, Tree};
use iced::keyboard::key::Named::{
    self, ArrowDown, ArrowUp, End, Enter, Escape, Home, PageDown, PageUp, Space,
};
use iced::keyboard::key::{Code, Physical};
use iced::keyboard::{self, Key, Modifiers};
use iced::widget::{column, text_input, Space as Gap};
use iced::{mouse, window, Event, Point, Rectangle, Size};

use crate::convert::ColorExt;
use crate::style::every_theme_and_chrome;
use crate::widget::picker::State;
use crate::widget::tab_bar::TitleState;
use crate::widget::testing::{embedded_face, App};

const ROOM: Size = Size::new(400.0, 600.0);
const LONG: &str = "A choice with a very long name that no field of this width could show";

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Chose(String),
    Typed,
}

/// An app with a text field at each side of a pick list, that does what the
/// pick list says.
struct Page {
    app: App<Msg>,
    theme: Theme,
    cx: Chrome,
    options: Vec<String>,
    selected: Option<String>,
    /// Space over the pick list.
    top: f32,
    /// Every choice that the pick list has reported.
    said: Vec<String>,
    /// Whether the last key stayed with the pick list.
    captured: bool,
}

fn view(
    t: &Theme,
    cx: Chrome,
    options: &[String],
    selected: Option<String>,
    top: f32,
) -> Element<'static, Msg> {
    let field = || text_input("", "").on_input(|_| Msg::Typed);
    column![
        Gap::new().height(top),
        field(),
        pick_list(t, cx, options.to_vec(), selected, "Choose one", Msg::Chose),
        field(),
    ]
    .spacing(8.0)
    .into()
}

fn few() -> Vec<String> {
    ["Light", "Dark", "Auto"].map(str::to_owned).into()
}

fn many(count: usize) -> Vec<String> {
    (0..count).map(|i| format!("Choice {i:03}")).collect()
}

impl Page {
    fn new(options: Vec<String>, selected: Option<&str>) -> Self {
        Self::with(
            Theme::default(),
            Chrome::Window,
            options,
            selected,
            0.0,
            ROOM,
        )
    }

    fn with(
        theme: Theme,
        cx: Chrome,
        options: Vec<String>,
        selected: Option<&str>,
        top: f32,
        room: Size,
    ) -> Self {
        let theme = embedded_face(&theme);
        let selected = selected.map(str::to_owned);
        let page = view(&theme, cx, &options, selected.clone(), top);
        Self {
            app: App::new(room, page),
            theme,
            cx,
            options,
            selected,
            top,
            said: Vec::new(),
            captured: false,
        }
    }

    fn show(&mut self) {
        let selected = self.selected.clone();
        let view = view(&self.theme, self.cx, &self.options, selected, self.top);
        self.app.show(view);
    }

    fn answer(&mut self, messages: Vec<Msg>) {
        for message in messages {
            if let Msg::Chose(choice) = message {
                self.selected = Some(choice.clone());
                self.said.push(choice);
            }
        }
        self.show();
    }

    fn key(&mut self, key: Named) {
        let got = self.app.press(key);
        self.captured = self.app.captured;
        self.answer(got);
    }

    /// Presses a key that types `text`.
    fn character(&mut self, text: &str, modifiers: Modifiers) {
        let key = Key::Character(text.into());
        let event = Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: Physical::Code(Code::KeyA),
            location: keyboard::Location::Standard,
            modifiers,
            text: Some(text.into()),
            repeat: false,
        });
        let got = self.app.send(event, None);
        self.captured = self.app.captured;
        self.answer(got);
    }

    fn click(&mut self, at: Point) {
        let got = self.app.click(at);
        self.answer(got);
    }

    fn focus_field(&mut self) {
        self.app.tab();
        self.app.tab();
        assert_eq!(self.app.stops().0, Some(1));
        self.app.redraw();
    }

    fn open(mut self) -> Self {
        self.focus_field();
        self.key(Enter);
        assert!(self.is_open());
        self.app.redraw();
        self
    }

    /// The tree of the pick list, before the last text field. The space over
    /// it is not there when it has no height.
    fn tree(&self) -> &Tree {
        let all = &self.app.tree.children;
        &all[all.len() - 2]
    }

    fn state(&self) -> &State<Menu> {
        self.tree().state.downcast_ref()
    }

    fn is_open(&self) -> bool {
        self.state().open.is_some()
    }

    /// The highlighted choice.
    fn at(&self) -> Option<usize> {
        self.state().choice.cursor
    }

    /// The field, without the room that its stop keeps.
    fn field(&mut self) -> Rectangle {
        let reach = crate::widget::focus::ring_reach(&self.theme);
        self.app.seen().stops[1].shrink(reach)
    }

    fn menu(&self) -> Rectangle {
        let open = self.state().open.as_ref().expect("open");
        open.node.as_ref().expect("laid out").bounds()
    }

    /// A point in the middle of row `row` of a menu that is not scrolled.
    fn row(&self, row: usize) -> Point {
        let menu = self.menu();
        let inset = super::ends(&self.theme);
        let y = menu.y + inset + (row as f32 + 0.5) * self.theme.sizes.list_row;
        Point::new(menu.center_x(), y)
    }
}

/// What every title under `tree` shows.
fn shown(tree: &Tree) -> Vec<String> {
    type Para = <iced::Renderer as iced::advanced::text::Renderer>::Paragraph;
    let mut all = Vec::new();
    if tree.tag == tree::Tag::of::<TitleState<Para>>() {
        let title = tree.state.downcast_ref::<TitleState<Para>>().shown();
        all.push(title.content().to_owned());
    }
    all.extend(tree.children.iter().flat_map(shown));
    all
}

#[test]
fn enter_and_space_open_the_menu() {
    for key in [Enter, Space] {
        let mut page = Page::new(few(), Some("Dark"));
        page.focus_field();
        page.key(key);
        assert!(page.is_open(), "{key:?}");
        assert_eq!(page.said, Vec::<String>::new());
    }
}

#[test]
fn up_and_down_leave_a_closed_pick_list_and_its_value_alone() {
    let mut page = Page::new(few(), Some("Dark"));
    page.focus_field();
    for key in [ArrowUp, ArrowDown] {
        page.key(key);
        assert!(!page.captured, "{key:?} is the page's");
    }
    assert!(!page.is_open());
    assert_eq!(page.said, Vec::<String>::new());
}

#[test]
fn the_menu_opens_at_the_current_choice_and_enter_chooses() {
    let mut page = Page::new(few(), Some("Dark")).open();
    assert_eq!(page.at(), Some(1));
    page.key(ArrowDown);
    assert_eq!(page.said, Vec::<String>::new(), "moving chooses nothing");
    page.key(Enter);
    assert_eq!(page.said, ["Auto"]);
    assert!(!page.is_open());
    assert_eq!(page.app.stops().0, Some(1), "the focus stays");
    page.key(Enter);
    assert_eq!(page.at(), Some(2));
}

#[test]
fn space_chooses_too() {
    let mut page = Page::new(few(), Some("Dark")).open();
    page.key(ArrowUp);
    page.key(Space);
    assert_eq!(page.said, ["Light"]);
}

#[test]
fn a_held_enter_or_space_does_not_choose() {
    let mut page = Page::new(few(), Some("Dark")).open();
    for key in [Enter, Space] {
        let got = page.app.press_with(key, Modifiers::empty(), true);
        page.answer(got);
    }
    assert!(page.is_open());
    assert_eq!(page.said, Vec::<String>::new());
}

#[test]
fn the_highlight_stays_inside_the_list() {
    let mut page = Page::new(few(), Some("Light")).open();
    page.key(ArrowUp);
    assert_eq!(page.at(), Some(0));
    for _ in 0..5 {
        page.key(ArrowDown);
    }
    assert_eq!(page.at(), Some(2));
    page.key(Home);
    assert_eq!(page.at(), Some(0));
    page.key(End);
    assert_eq!(page.at(), Some(2));
    page.key(PageUp);
    assert_eq!(page.at(), Some(0));
    page.key(PageDown);
    assert_eq!(page.at(), Some(2));
}

#[test]
fn with_no_choice_nothing_is_highlighted() {
    for (key, first) in [(ArrowDown, 0), (ArrowUp, 2)] {
        let mut page = Page::new(few(), None).open();
        assert_eq!(page.at(), None);
        page.key(Enter);
        assert!(page.is_open());
        assert_eq!(page.said, Vec::<String>::new());
        page.key(key);
        assert_eq!(page.at(), Some(first));
    }
}

#[test]
fn escape_closes_without_a_change_and_keeps_the_focus() {
    let mut page = Page::new(few(), Some("Dark")).open();
    page.key(ArrowDown);
    page.key(Escape);
    assert!(!page.is_open());
    assert_eq!(page.said, Vec::<String>::new());
    assert_eq!(page.app.stops().0, Some(1));
}

#[test]
fn a_click_outside_closes_without_a_change() {
    let mut page = Page::new(few(), Some("Dark")).open();
    page.key(ArrowDown);
    page.click(Point::new(200.0, 500.0));
    assert!(!page.is_open());
    assert_eq!(page.said, Vec::<String>::new());
}

#[test]
fn the_tab_key_closes_the_menu() {
    let mut page = Page::new(few(), Some("Dark")).open();
    page.app.tab();
    assert!(!page.is_open());
    assert_eq!(page.app.stops().0, Some(2));
}

#[test]
fn no_key_of_an_open_menu_reaches_the_page() {
    let mut page = Page::new(few(), Some("Dark")).open();
    for key in [
        Space,
        ArrowUp,
        ArrowDown,
        Named::ArrowLeft,
        Named::ArrowRight,
        PageUp,
        PageDown,
        Home,
        End,
    ] {
        if !page.is_open() {
            page.key(Enter);
            page.app.redraw();
        }
        page.key(key);
        assert!(page.captured, "{key:?}");
    }
}

#[test]
fn a_letter_of_an_open_menu_does_not_reach_the_page() {
    let mut page = Page::new(few(), Some("Dark")).open();
    for (text, modifiers) in [
        ("q", Modifiers::empty()),
        ("/", Modifiers::empty()),
        ("Q", Modifiers::SHIFT),
    ] {
        page.character(text, modifiers);
        assert!(page.captured, "{text}");
    }
    page.app.press_with(Named::Space, Modifiers::SHIFT, false);
    assert!(page.app.captured, "Shift+Space");
    assert!(page.is_open());
    assert_eq!(page.said, Vec::<String>::new());
}

#[test]
fn a_shortcut_with_ctrl_alt_or_super_still_reaches_the_page() {
    let mut page = Page::new(few(), Some("Dark")).open();
    for modifiers in [
        Modifiers::CTRL,
        Modifiers::ALT,
        Modifiers::LOGO,
        Modifiers::CTRL | Modifiers::SHIFT,
    ] {
        page.character("q", modifiers);
        assert!(!page.captured, "{modifiers:?}");
    }
    assert!(page.is_open());
}

#[test]
fn a_letter_of_a_closed_pick_list_is_the_pages() {
    let mut page = Page::new(few(), Some("Dark"));
    page.focus_field();
    page.character("q", Modifiers::empty());
    assert!(!page.captured);
}

#[test]
fn a_pointer_opens_the_menu_and_chooses() {
    let mut page = Page::new(few(), Some("Dark"));
    let field = page.field();
    page.click(field.center());
    assert!(page.is_open());
    let row = page.row(2);
    page.click(row);
    assert_eq!(page.said, ["Auto"]);
    assert!(!page.is_open());
}

#[test]
fn the_pointer_takes_the_highlight_only_when_it_moves() {
    let mut page = Page::new(many(100), Some("Choice 000")).open();
    let at = page.row(2);
    let moved = Event::Mouse(mouse::Event::CursorMoved { position: at });
    let got = page.app.send(moved, Some(at));
    page.answer(got);
    assert_eq!(page.at(), Some(2));
    // It rests there while the keyboard scrolls the rows under it.
    let got = page.app.press_at(End, Modifiers::empty(), false, Some(at));
    page.answer(got);
    let now = std::time::Instant::now();
    let frame = Event::Window(window::Event::RedrawRequested(now));
    let got = page.app.send(frame, Some(at));
    page.answer(got);
    assert_eq!(page.at(), Some(99));
    // And moves over the row that is there now.
    let moved = Event::Mouse(mouse::Event::CursorMoved { position: at });
    let got = page.app.send(moved, Some(at));
    page.answer(got);
    assert!(
        page.at().is_some_and(|row| (80..99).contains(&row)),
        "{:?}",
        page.at()
    );
}

#[test]
fn a_menu_at_the_edge_of_the_window_lines_up_with_its_field() {
    let mut page = Page::new(few(), None).open();
    assert!(page.field().x < page.theme.sizes.island_gap);
    assert_eq!(page.menu().x, page.field().x);
}

#[test]
fn a_press_on_the_field_closes_the_menu() {
    let mut page = Page::new(few(), Some("Dark")).open();
    let field = page.field();
    page.click(field.center());
    assert!(!page.is_open());
    assert_eq!(page.said, Vec::<String>::new());
}

#[test]
fn the_menu_is_as_wide_as_the_field_and_under_it() {
    let mut page = Page::new(few(), Some("Dark")).open();
    let (field, menu) = (page.field(), page.menu());
    assert_eq!((menu.x, menu.width), (field.x, field.width));
    assert!(menu.y >= field.y + field.height, "{menu:?} {field:?}");
    // The button in the stop of the pick list.
    let stops = page.app.node.children();
    let button = stops[stops.len() - 2].children()[0].bounds();
    assert_eq!(button.height, page.theme.sizes.field_height);
}

#[test]
fn near_the_bottom_the_menu_opens_over_the_field() {
    let mut page = Page::with(Theme::default(), Chrome::Window, many(8), None, 460.0, ROOM).open();
    let (field, menu) = (page.field(), page.menu());
    assert!(menu.y + menu.height <= field.y, "{menu:?} {field:?}");
    assert!(menu.y >= 0.0);
}

#[test]
fn a_long_list_keeps_the_highlight_in_view() {
    let mut page = Page::new(many(100), Some("Choice 060")).open();
    assert!(page.menu().height < ROOM.height);
    assert!(page.state().choice.seen.get(), "opens at the choice");
    for key in [End, Home, PageDown, PageDown, ArrowDown] {
        page.key(key);
        page.app.redraw();
        assert!(page.state().choice.seen.get(), "{key:?}");
    }
}

#[test]
fn enter_first_brings_back_a_highlight_that_the_wheel_has_hidden() {
    let mut page = Page::new(many(100), Some("Choice 000")).open();
    let middle = page.menu().center();
    page.app.wheel(middle, -600.0);
    assert!(!page.state().choice.seen.get());
    page.key(Enter);
    assert!(page.is_open());
    page.app.redraw();
    assert!(page.state().choice.seen.get());
    page.key(Enter);
    assert_eq!(page.said, ["Choice 000"]);
}

#[test]
fn an_empty_list_opens_and_closes_without_a_choice() {
    let mut page = Page::new(Vec::new(), None).open();
    for key in [ArrowDown, ArrowUp, End, Enter] {
        page.key(key);
    }
    assert_eq!(page.at(), None);
    assert!(page.is_open());
    page.key(Escape);
    assert!(!page.is_open());
    assert_eq!(page.said, Vec::<String>::new());
}

#[test]
fn a_new_list_that_is_shorter_takes_a_highlight_past_its_end_away() {
    let mut page = Page::new(few(), Some("Auto")).open();
    page.options.truncate(1);
    page.show();
    assert_eq!(page.at(), None);
}

fn owned(choices: &[&str]) -> Vec<String> {
    choices.iter().map(|&choice| choice.to_owned()).collect()
}

#[test]
fn the_highlight_stays_on_its_choice_when_the_choices_change() {
    let mut page = Page::new(few(), Some("Light")).open();
    page.key(ArrowDown);
    for (options, at) in [
        (&["System", "Light", "Dark", "Auto"][..], 2),
        (&["Dark", "Light"][..], 0),
        (&["Light", "Auto", "Dark"][..], 2),
    ] {
        page.options = owned(options);
        page.show();
        assert_eq!(page.at(), Some(at), "{options:?}");
    }
    page.key(Enter);
    assert_eq!(page.said, ["Dark"]);
}

#[test]
fn the_highlight_stays_on_the_same_one_of_two_choices_with_one_label() {
    let mut page = Page::new(owned(&["Mono", "Sans", "Mono"]), None).open();
    page.key(End);
    page.options = owned(&["Serif", "Mono", "Sans", "Mono"]);
    page.show();
    assert_eq!(page.at(), Some(3));
}

#[test]
fn a_highlighted_choice_that_is_gone_gives_way_to_the_selected_one() {
    let mut page = Page::new(few(), Some("Auto")).open();
    page.key(ArrowUp);
    page.options = owned(&["Auto", "Light"]);
    page.show();
    assert_eq!(page.at(), Some(0));
}

#[test]
fn with_the_highlighted_choice_gone_and_none_selected_nothing_is_highlighted() {
    let mut page = Page::new(few(), None).open();
    page.key(ArrowDown);
    page.options = owned(&["Dark", "Auto"]);
    page.show();
    assert_eq!(page.at(), None);
    page.key(Enter);
    assert!(page.is_open());
    assert_eq!(page.said, Vec::<String>::new());
}

#[test]
fn a_highlight_that_new_choices_move_stays_in_view() {
    let mut page = Page::new(many(100), Some("Choice 000")).open();
    page.key(ArrowDown);
    let mut longer: Vec<_> = (0..50).map(|i| format!("Earlier {i}")).collect();
    longer.extend(many(100));
    page.options = longer;
    page.show();
    page.app.redraw();
    assert_eq!(page.at(), Some(51));
    assert!(page.state().choice.seen.get());
}

#[test]
fn a_long_label_ends_in_an_ellipsis_in_the_field_and_in_the_menu() {
    let page = Page::new(vec![LONG.to_owned(), "Dark".to_owned()], Some(LONG));
    let field = shown(page.tree());
    assert!(field[0].ends_with('…'), "{field:?}");
    let page = page.open();
    let menu = shown(&page.state().open.as_ref().expect("open").tree);
    assert!(menu[0].ends_with('…'), "{menu:?}");
    assert_eq!(menu[1], "Dark");
}

#[test]
fn the_field_shows_the_placeholder_until_there_is_a_choice() {
    let page = Page::new(few(), None);
    assert_eq!(shown(page.tree()), ["Choose one"]);
}

#[test]
fn the_open_menu_has_the_focus_ring_in_every_theme_and_chrome() {
    for (theme, cx) in every_theme_and_chrome() {
        let ground = theme.ground(cx).surface.base.into_iced();
        let mut page = Page::with(theme, cx, few(), Some("Dark"), 0.0, ROOM).open();
        let menu = page.menu();
        let ring = page.theme.ground(cx).interaction.focus;
        let pixel = page
            .app
            .draw(ground, None)
            .at(Point::new(menu.x + 1.0, menu.center_y()));
        for (got, want) in pixel.iter().zip([ring.r, ring.g, ring.b]) {
            assert!(
                got.abs_diff(want) <= 2,
                "{} {cx:?} {pixel:?}",
                page.theme.name
            );
        }
    }
}

#[test]
fn shift_tab_goes_back_to_the_field_and_the_next_one_leaves() {
    let mut page = Page::new(few(), Some("Dark")).open();
    page.app.shift_tab();
    assert_eq!(page.app.stops().0, Some(1), "on the field");
    assert!(!page.is_open(), "one press closes the menu");
    page.app.shift_tab();
    assert_eq!(page.app.stops().0, Some(0));
    assert!(!page.is_open());
}
