use super::*;

use iced::advanced::widget::operation::focusable;
use iced::advanced::widget::{tree, Tree};
use iced::advanced::{layout, mouse, Layout};
use iced::keyboard::key::{Code, Physical};
use iced::keyboard::{self, Key, Modifiers};
use iced::widget::{column, scrollable, text_input};
use iced::{touch, Event, Point, Rectangle, Size, Vector};
use Named::{ArrowDown, ArrowUp, Backspace, Enter, Escape, PageDown, PageUp};

use crate::style::every_theme_and_chrome;
use crate::widget::keep_focus_in_view;
use crate::widget::picker::State;
use crate::widget::testing::{embedded_face, App, Shot};

const ROOM: Size = Size::new(520.0, 640.0);

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Font(String),
    Typed,
}

/// An app with a text field at each side of a picker, that does what the
/// picker says.
struct Page {
    app: App<Msg>,
    theme: Theme,
    cx: Chrome,
    current: String,
    families: Option<FontFamilies>,
    /// Space over the picker.
    top: f32,
    /// Every family that the picker has reported.
    said: Vec<String>,
}

fn view(
    t: &Theme,
    cx: Chrome,
    current: &str,
    families: Option<&FontFamilies>,
    top: f32,
) -> Element<'static, Msg> {
    let field = || text_input("", "").on_input(|_| Msg::Typed);
    column![
        Space::new().height(top),
        field(),
        font_picker(t, cx, current, families, Msg::Font),
        field(),
    ]
    .spacing(8.0)
    .into()
}

/// `count` families, from "Family 0000".
fn many(count: usize) -> FontFamilies {
    (0..count).map(|i| format!("Family {i:04}")).collect()
}

fn few() -> FontFamilies {
    ["Arial", "Fira Sans", "Inter", "Noto Sans", "Noto Sans Mono"]
        .into_iter()
        .collect()
}

impl Page {
    fn new(current: &str, families: Option<FontFamilies>) -> Self {
        Self::with(
            Theme::default(),
            Chrome::Window,
            current,
            families,
            0.0,
            ROOM,
        )
    }

    fn with(
        theme: Theme,
        cx: Chrome,
        current: &str,
        families: Option<FontFamilies>,
        top: f32,
        room: Size,
    ) -> Self {
        let theme = embedded_face(&theme);
        let page = view(&theme, cx, current, families.as_ref(), top);
        Self {
            app: App::new(room, page),
            theme,
            cx,
            current: current.to_owned(),
            families,
            top,
            said: Vec::new(),
        }
    }

    fn open(mut self) -> Self {
        self.focus_button();
        self.key(Enter);
        assert!(self.is_open());
        self
    }

    fn show(&mut self) {
        let families = self.families.as_ref();
        let view = view(&self.theme, self.cx, &self.current, families, self.top);
        self.app.show(view);
    }

    fn answer(&mut self, messages: Vec<Msg>) {
        for message in messages {
            if let Msg::Font(name) = message {
                self.current.clone_from(&name);
                self.said.push(name);
            }
        }
        self.show();
    }

    fn key(&mut self, key: Named) {
        let got = self.app.press(key);
        self.answer(got);
    }

    fn write(&mut self, text: &str) {
        for c in text.chars() {
            self.character(&c.to_string(), Modifiers::empty());
        }
    }

    /// Presses a key that types `text`. Returns whether it stayed from the page
    /// under the widgets.
    fn character(&mut self, text: &str, modifiers: Modifiers) -> bool {
        let key = Key::Character(text.into());
        let event = Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: Physical::Code(Code::KeyA),
            location: keyboard::Location::Standard,
            modifiers,
            text: modifiers.is_empty().then(|| text.into()),
            repeat: false,
        });
        let got = self.app.send(event, None);
        let captured = self.app.captured;
        self.answer(got);
        captured
    }

    fn click(&mut self, at: Point) {
        let got = self.app.click(at);
        self.answer(got);
    }

    fn focus_button(&mut self) {
        self.app.operate(focusable::unfocus::<()>());
        self.app.tab();
        self.app.tab();
    }

    fn is_open(&mut self) -> bool {
        self.app.has_overlay()
    }

    fn focus(&mut self) -> &'static str {
        let (focused, total) = self.app.stops();
        let names: &[&str] = match total {
            3 => &["before", "button", "after"],
            4 => &["before", "button", "search", "after"],
            5 => &["before", "button", "search", "clear", "after"],
            _ => panic!("{total} stops"),
        };
        focused.map_or("nowhere", |i| names[i])
    }

    fn state(&mut self) -> &mut State<Search> {
        state(&mut self.app.tree).expect("a picker")
    }

    fn search(&mut self) -> &mut Search {
        &mut self.state().choice
    }

    /// The highlighted family.
    fn highlighted(&mut self) -> Option<String> {
        let search = self.search();
        let family = search.matches[search.cursor?];
        let families = search.given.families.as_ref().expect("a list");
        Some(families.name(family).to_owned())
    }

    fn button(&mut self) -> Rectangle {
        self.app.seen().stops[1]
    }

    fn node(&mut self) -> layout::Node {
        let open = self.state().open.as_ref().expect("an open picker");
        open.node.clone().expect("a layout")
    }

    fn popover(&mut self) -> Rectangle {
        self.node().bounds()
    }

    /// The bounds of the search field and of the room for the rows.
    fn parts(&mut self) -> [Rectangle; 2] {
        let node = self.node();
        // The scrolling part, and the column in it.
        let column = Layout::new(&node).child(0).child(0);
        [column.child(0).bounds(), column.child(1).bounds()]
    }

    /// The middle of a row, counted from the first row in view, in a list that
    /// is not scrolled between rows.
    fn row(&mut self, i: usize) -> Point {
        let [_, rows] = self.parts();
        let height = self.theme.sizes.list_row_touch;
        Point::new(rows.x + 60.0, rows.y + (i as f32 + 0.5) * height)
    }

    /// The names that the list has built, by their row.
    fn built(&mut self) -> Vec<(usize, String)> {
        let open = self.state().open.as_ref().expect("an open picker");
        let rows = rows(&open.tree).expect("rows");
        let names = rows.names.borrow();
        names
            .iter()
            .map(|(row, name)| (*row, name.shown().content().to_owned()))
            .collect()
    }

    fn draw(&mut self) -> Shot {
        let base = self.theme.ground(self.cx).surface.base.into_iced();
        self.app.draw(base, None)
    }

    /// The text on the page, the popover not counted.
    fn texts(&mut self) -> Vec<String> {
        let texts = self.app.seen().texts;
        texts.into_iter().map(|(text, _)| text).collect()
    }
}

fn state(tree: &mut Tree) -> Option<&mut State<Search>> {
    if tree.tag == tree::Tag::of::<State<Search>>() {
        return Some(tree.state.downcast_mut());
    }
    tree.children.iter_mut().find_map(state)
}

fn rows(tree: &Tree) -> Option<&list::State> {
    if tree.tag == tree::Tag::of::<list::State>() {
        return Some(tree.state.downcast_ref());
    }
    tree.children.iter().find_map(rows)
}

#[test]
fn the_button_shows_the_family_and_opens_the_list_at_it() {
    let mut page = Page::new("Inter", Some(few()));
    assert_eq!(page.texts(), ["Inter"]);
    let button = page.button().center();
    page.click(button);
    assert!(page.is_open());
    assert_eq!(page.focus(), "search");
    assert_eq!(page.highlighted().as_deref(), Some("Inter"));
    page.click(button);
    assert!(!page.is_open());
    assert_eq!(page.focus(), "button");
    for key in [Enter, Named::Space] {
        page.key(key);
        assert!(page.is_open());
        page.key(Escape);
    }
    assert_eq!(page.said, [""; 0], "nothing was chosen");
}

#[test]
fn a_family_that_is_not_installed_is_shown_and_marked() {
    let mut page = Page::new("Gone Sans", Some(few()));
    assert_eq!(page.texts(), ["Not installed:", "Gone Sans"]);
    // Without a list nobody knows that it is missing.
    page.families = None;
    page.show();
    assert_eq!(page.texts(), ["Gone Sans"]);

    // Nothing is highlighted, so an Enter too many does not change the font.
    page.families = Some(few());
    page.show();
    page.focus_button();
    page.key(Enter);
    page.key(Enter);
    assert_eq!(page.said, [""; 0]);
    assert!(page.is_open());
    page.key(ArrowDown);
    page.key(Enter);
    assert_eq!(page.said, ["Arial"]);
    assert_eq!(page.texts(), ["Arial"]);
}

#[test]
fn a_long_name_does_not_push_out_the_mark() {
    let long = "A family with a name that is much too long for any button";
    for width in [520.0, 260.0] {
        let mut page = Page::with(
            Theme::default(),
            Chrome::Window,
            long,
            Some(few()),
            0.0,
            Size::new(width, 640.0),
        );
        let button = page.button();
        assert!(button.x + button.width <= width, "{button:?}");
        for (text, bounds) in page.app.seen().texts {
            assert!(bounds.width > 40.0, "{text}: {bounds:?}");
            // Clear of the chevron.
            let end = button.x + button.width - PADDINGS.pill_button[1] - 16.0;
            assert!(bounds.x + bounds.width <= end, "{text}: {bounds:?}");
        }
    }
}

#[test]
fn typing_searches_and_enter_chooses() {
    let mut page = Page::new("Inter", Some(few())).open();
    page.write("mono no");
    assert_eq!(page.highlighted().as_deref(), Some("Noto Sans Mono"));
    assert_eq!(page.search().matches.len(), 1);
    page.key(Enter);
    assert_eq!(page.said, ["Noto Sans Mono"]);
    assert!(!page.is_open());
    assert_eq!(page.focus(), "button");
    // The next search starts anew.
    page.key(Enter);
    assert_eq!(page.search().query, "");
    assert_eq!(page.highlighted().as_deref(), Some("Noto Sans Mono"));
}

#[test]
fn a_search_without_a_match_chooses_nothing() {
    let mut page = Page::new("Inter", Some(few())).open();
    page.write("xyz");
    assert_eq!(page.highlighted(), None);
    page.key(ArrowDown);
    page.key(Enter);
    assert!(page.is_open());
    assert_eq!(page.said, [""; 0]);
    (0..3).for_each(|_| page.key(Backspace));
    assert_eq!(page.highlighted().as_deref(), Some("Inter"));
}

#[test]
fn the_keys_move_the_highlight_and_stop_at_the_ends() {
    let mut page = Page::new("Family 0020", Some(many(30))).open();
    for (key, family) in [
        (ArrowDown, "Family 0021"),
        (ArrowUp, "Family 0020"),
        (PageUp, "Family 0010"),
        (PageUp, "Family 0000"),
        (ArrowUp, "Family 0000"),
        (PageDown, "Family 0010"),
        (PageDown, "Family 0020"),
        (PageDown, "Family 0029"),
        (ArrowDown, "Family 0029"),
    ] {
        let got = page.app.press(key);
        assert!(page.app.captured, "{key:?}");
        page.answer(got);
        assert_eq!(page.highlighted().as_deref(), Some(family), "{key:?}");
        assert_eq!(page.focus(), "search");
    }
    assert_eq!(page.said, [""; 0], "moving chooses nothing");
}

#[test]
fn escape_changes_nothing_and_returns_the_focus() {
    let mut page = Page::new("Inter", Some(few())).open();
    page.write("noto");
    page.key(ArrowDown);
    page.key(Escape);
    assert!(!page.is_open());
    assert_eq!(page.focus(), "button");
    assert_eq!(page.said, [""; 0]);
    // Closed, it leaves Escape to the app.
    assert_eq!(page.app.press(Escape), []);
    assert!(!page.app.captured);
}

#[test]
fn a_held_enter_opens_the_list_and_chooses_nothing() {
    let mut page = Page::new("Inter", Some(few())).open();
    let got = page.app.press_with(Enter, Modifiers::empty(), true);
    assert_eq!(got, []);
    assert!(page.is_open());
}

#[test]
fn tab_goes_past_the_search_field_and_closes() {
    let mut page = Page::new("Inter", Some(few())).open();
    page.app.tab();
    assert_eq!(page.focus(), "after");
    assert!(!page.is_open());
    let mut page = Page::new("Inter", Some(few())).open();
    page.app.shift_tab();
    assert_eq!(page.focus(), "button");
}

#[test]
fn one_shift_tab_from_the_search_field_closes_the_list() {
    let mut page = Page::new("Inter", Some(few())).open();
    assert_eq!(page.focus(), "search");
    page.app.shift_tab();
    assert_eq!(page.focus(), "button");
    assert!(!page.is_open());
    page.app.shift_tab();
    assert_eq!(page.focus(), "before");
}

#[test]
fn the_clear_button_clears_from_the_keyboard_and_chooses_no_font() {
    for key in [Enter, Named::Space] {
        let mut page = Page::new("Inter", Some(few())).open();
        page.write("noto");
        page.app.tab();
        assert_eq!(page.focus(), "clear");
        page.key(key);
        assert_eq!(page.said, [""; 0], "{key:?}");
        assert!(page.is_open());
        assert_eq!(page.search().query, "");
        assert_eq!(page.focus(), "search");
        page.write("fira");
        assert_eq!(page.search().query, "fira");
    }
}

#[test]
fn a_letter_on_the_clear_button_does_not_reach_the_page() {
    let mut page = Page::new("Inter", Some(few())).open();
    page.write("noto");
    page.app.tab();
    assert_eq!(page.focus(), "clear");
    for (text, modifiers) in [
        ("q", Modifiers::empty()),
        ("/", Modifiers::empty()),
        ("Q", Modifiers::SHIFT),
    ] {
        assert!(page.character(text, modifiers), "{text}");
    }
    assert_eq!(page.search().query, "noto");
    for modifiers in [
        Modifiers::CTRL,
        Modifiers::ALT,
        Modifiers::LOGO,
        Modifiers::CTRL | Modifiers::SHIFT,
    ] {
        assert!(!page.character("q", modifiers), "{modifiers:?}");
    }
    assert!(page.is_open());
}

#[test]
fn space_on_the_focused_button_closes_the_list() {
    use iced::mouse::{Button::Left, Event::*};
    let mut page = Page::new("Inter", Some(few())).open();
    let button = page.button().center();
    let far = Point::new(ROOM.width - 1.0, ROOM.height - 1.0);
    page.app
        .send(Event::Mouse(ButtonPressed(Left)), Some(button));
    page.app.send(Event::Mouse(ButtonReleased(Left)), Some(far));
    page.show();
    assert_eq!(page.focus(), "button");
    page.key(Named::Space);
    assert!(!page.is_open());
}

#[test]
fn a_click_on_the_clear_button_keeps_the_list_and_the_search_field() {
    let mut page = Page::new("Inter", Some(few())).open();
    page.write("noto");
    // Its stop, which the popover reports in the place of the button: find
    // it from the field.
    let [field, _] = page.parts();
    let at = Point::new(field.x + field.width - 19.0, field.center_y());
    page.click(at);
    assert!(page.is_open());
    assert_eq!(page.search().query, "");
    assert_eq!(page.focus(), "search");
}

#[test]
fn tab_past_the_clear_button_closes() {
    let mut page = Page::new("Inter", Some(few())).open();
    page.write("noto");
    page.app.tab();
    page.app.tab();
    assert_eq!(page.focus(), "after");
    assert!(!page.is_open());
}

#[test]
fn the_pointer_highlights_and_chooses() {
    let mut page = Page::new("Inter", Some(few())).open();
    let at = page.row(1);
    let moved = Event::Mouse(mouse::Event::CursorMoved { position: at });
    let got = page.app.send(moved, Some(at));
    page.answer(got);
    assert_eq!(page.highlighted().as_deref(), Some("Fira Sans"));
    page.click(at);
    assert_eq!(page.said, ["Fira Sans"]);
    assert!(!page.is_open());
    assert_eq!(page.focus(), "button");

    // Let go on another row, it chooses nothing.
    use mouse::{Button::Left, Event::*};
    page.key(Enter);
    let (from, to) = (page.row(0), page.row(2));
    page.app.send(Event::Mouse(ButtonPressed(Left)), Some(from));
    let got = page.app.send(Event::Mouse(ButtonReleased(Left)), Some(to));
    assert_eq!(got, []);
    assert!(page.is_open());
    assert_eq!(page.focus(), "search");
}

#[test]
fn a_press_outside_closes_and_changes_nothing() {
    let mut page = Page::new("Inter", Some(few())).open();
    page.key(ArrowDown);
    page.click(Point::new(ROOM.width - 1.0, ROOM.height - 1.0));
    assert!(!page.is_open());
    assert_eq!(page.said, [""; 0]);
}

#[test]
fn a_finger_taps_a_row_or_scrolls_the_list() {
    let mut page = Page::new("Family 0000", Some(many(100))).open();
    page.draw();
    let start = page.row(4);
    let id = touch::Finger(0);
    page.app.send(
        Event::Touch(touch::Event::FingerPressed {
            id,
            position: start,
        }),
        Some(start),
    );
    let position = start - Vector::new(0.0, 96.0);
    for event in [
        touch::Event::FingerMoved { id, position },
        touch::Event::FingerLifted { id, position },
    ] {
        assert_eq!(page.app.send(Event::Touch(event), Some(position)), []);
    }
    page.draw();
    assert!(page.is_open());
    assert_eq!(page.built()[0].0, 2, "two rows on");

    let at = page.row(1);
    let got = page.app.tap(at);
    page.answer(got);
    assert_eq!(page.said, ["Family 0003"]);
    assert!(!page.is_open());
}

#[test]
fn only_the_rows_in_view_are_built() {
    let mut page = Page::new("Family 0500", Some(many(1000))).open();
    page.draw();
    let [_, rows] = page.parts();
    let most = (rows.height / page.theme.sizes.list_row_touch).ceil() as usize + 1;
    assert!(most < 15);
    let check = |page: &mut Page, family: &str| {
        page.draw();
        let built = page.built();
        assert!(built.len() <= most, "{family}: {} rows", built.len());
        assert!(built.iter().any(|(_, name)| name == family), "{built:?}");
    };
    // The list opens at the current family.
    check(&mut page, "Family 0500");
    for _ in 0..30 {
        page.key(PageDown);
    }
    check(&mut page, "Family 0800");
    let over = rows.center();
    page.app.wheel(over, -480.0);
    check(&mut page, "Family 0810");
    page.write("09");
    check(&mut page, "Family 0009");
}

#[test]
fn the_highlighted_row_stays_in_view() {
    let mut page = Page::new("Family 0050", Some(many(100))).open();
    let row = page.theme.sizes.list_row_touch;
    let keys = [
        ArrowDown, ArrowDown, PageDown, PageDown, PageUp, PageUp, PageUp, ArrowUp,
    ];
    for key in keys {
        page.key(key);
        page.draw();
        let cursor = page.search().cursor.expect("a highlight");
        let [_, rows] = page.parts();
        let scrolled = page.scrolled();
        let top = cursor as f32 * row - scrolled;
        assert!(top >= 0.0 && top + row <= rows.height + 0.5, "{key:?}");
    }
    // Also in a window that becomes lower.
    page.key(PageDown);
    page.app.resize(Size::new(ROOM.width, 300.0));
    let cursor = page.search().cursor.expect("a highlight");
    let top = cursor as f32 * row - page.scrolled();
    let [_, rows] = page.parts();
    assert!(top >= 0.0 && top + row <= rows.height + 0.5);
}

impl Page {
    /// How far the list is scrolled down.
    fn scrolled(&mut self) -> f32 {
        use iced::advanced::widget::operation::Scrollable;
        use iced::advanced::widget::Operation;
        struct Find(f32);
        impl Operation for Find {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn scrollable(
                &mut self,
                _id: Option<&Id>,
                _bounds: Rectangle,
                _content: Rectangle,
                translation: Vector,
                _state: &mut dyn Scrollable,
            ) {
                self.0 = translation.y;
            }
        }
        let state = state(&mut self.app.tree).expect("a picker");
        let mut content = state.choice.content(&self.theme, self.cx, None);
        let open = state.open.as_mut().expect("an open picker");
        let layout = Layout::new(open.node.as_ref().expect("a layout"));
        let mut find = Find(0.0);
        content
            .as_widget_mut()
            .operate(&mut open.tree, layout, &self.app.renderer, &mut find);
        find.0
    }
}

/// The height of a popover with room for `rows` rows.
fn height_of(t: &Theme, rows: usize) -> f32 {
    let s = t.sizes;
    2.0 * s.popover_padding + s.list_row + s.gap_tight + rows as f32 * s.list_row_touch
}

#[test]
fn the_popover_is_as_tall_as_the_matches_and_keeps_its_side() {
    // Opens down and up. One match would also fit under the second button.
    for top in [0.0, 400.0] {
        let t = Theme::default();
        let mut page = Page::with(
            t.clone(),
            Chrome::Window,
            "Family 0000",
            Some(many(200)),
            top,
            ROOM,
        )
        .open();
        let button = page.button();
        let down = top == 0.0;
        let most = page.popover().height;
        let check = |page: &mut Page, rows: usize, what: &str| {
            let popover = page.popover();
            assert_eq!(popover.height, height_of(&t, rows).min(most), "{what}");
            assert_eq!(popover.y > button.y, down, "{top} {what}");
            // It stays at the button.
            let gap = if down {
                popover.y - button.y - button.height
            } else {
                button.y - popover.y - popover.height
            };
            assert!((gap - t.sizes.gap_tight).abs() <= 0.5, "{what}: {gap}");
            assert_eq!(page.focus(), "search");
        };
        check(&mut page, 200, "all");
        for text in ["01", "9", "x"] {
            page.write(text);
            // Without a match there is one line that says so.
            let rows = page.search().matches.len().max(1);
            check(&mut page, rows, text);
        }
        page.key(Backspace);
        page.key(Backspace);
        check(&mut page, many(200).search("01").len(), "01 again");
    }
}

#[test]
fn a_pointer_at_rest_does_not_take_the_highlight_when_the_popover_moves() {
    let mut page = Page::with(
        Theme::default(),
        Chrome::Window,
        "Family 0000",
        Some(many(200)),
        400.0,
        ROOM,
    )
    .open();
    let at = page.row(3);
    let moved = Event::Mouse(mouse::Event::CursorMoved { position: at });
    let got = page.app.send(moved, Some(at));
    page.answer(got);
    assert_eq!(page.highlighted().as_deref(), Some("Family 0003"));
    page.write("01");
    assert_eq!(page.highlighted().as_deref(), Some("Family 0001"));
    let base = iced::Color::WHITE;
    page.app.draw(base, Some(at));
    page.key(Enter);
    assert_eq!(page.said, ["Family 0001"]);
}

#[test]
fn the_side_follows_the_room_of_a_new_window_size() {
    let theme = Theme::default();
    let mut page = Page::with(
        theme,
        Chrome::Window,
        "Family 0000",
        Some(many(200)),
        400.0,
        ROOM,
    )
    .open();
    page.write("0199");
    let button = page.button();
    assert!(page.popover().y < button.y);
    for (height, down) in [(1200.0, true), (640.0, false), (500.0, false)] {
        page.app.resize(Size::new(ROOM.width, height));
        let popover = page.popover();
        assert_eq!(popover.y > button.y, down, "{height}");
        assert!(!popover.intersects(&button), "{height}");
        // The search does not change the side in the new window either.
        (0..4).for_each(|_| page.key(Backspace));
        assert_eq!(page.popover().y > button.y, down, "{height}");
        page.write("0199");
    }
}

#[test]
fn a_press_is_forgotten_when_other_families_come_under_it() {
    use mouse::{Button::Left, Event::*};
    let mut page = Page::new("Inter", Some(few())).open();
    let at = page.row(1);
    page.app.send(Event::Mouse(ButtonPressed(Left)), Some(at));
    page.write("noto");
    let got = page.app.send(Event::Mouse(ButtonReleased(Left)), Some(at));
    assert_eq!(got, []);
    assert!(page.is_open());

    // Also when the app brings another list.
    let mut page = Page::new("Inter", Some(few())).open();
    page.app.send(Event::Mouse(ButtonPressed(Left)), Some(at));
    page.families = Some(many(9));
    page.show();
    let got = page.app.send(Event::Mouse(ButtonReleased(Left)), Some(at));
    assert_eq!(got, []);
}

#[test]
fn only_the_finger_that_pressed_a_row_chooses_it() {
    let mut page = Page::new("Inter", Some(few())).open();
    let position = page.row(1);
    let id = touch::Finger(0);
    let down = touch::Event::FingerPressed { id, position };
    page.app.send(Event::Touch(down), Some(position));
    let id = touch::Finger(1);
    let up = touch::Event::FingerLifted { id, position };
    assert_eq!(page.app.send(Event::Touch(up), Some(position)), []);
    assert!(page.is_open());
}

#[test]
fn enter_first_shows_a_highlighted_row_that_the_wheel_moved_away() {
    let mut page = Page::new("Family 0000", Some(many(100))).open();
    page.draw();
    let over = page.row(2);
    page.app.wheel(over, -960.0);
    page.draw();
    assert_eq!(page.built()[0].0, 20);
    page.key(Enter);
    assert_eq!(page.said, [""; 0]);
    page.draw();
    assert_eq!(page.built()[0].0, 0, "back in view");
    page.key(Enter);
    assert_eq!(page.said, ["Family 0000"]);
}

#[test]
fn a_low_window_shows_the_search_field_and_then_the_row() {
    for height in [420.0, 330.0, 300.0, 270.0, 250.0] {
        let room = Size::new(ROOM.width, height);
        let theme = Theme::default();
        let top = height / 2.0 - 60.0;
        let mut page = Page::with(
            theme,
            Chrome::Window,
            "Family 0050",
            Some(many(100)),
            top,
            room,
        )
        .open();
        let (t, cx) = (page.theme.clone(), page.cx);
        let focus = t.ground(cx).interaction.focus.into_iced().into_rgba8();
        let selection = t.ground(cx).interaction.selection.into_iced().into_rgba8();
        // How much of a color there is down through the popover.
        let count = |page: &mut Page, color: [u8; 4]| {
            let (popover, shot) = (page.popover(), page.draw());
            let x = popover.x + 300.0;
            (popover.y as u32..(popover.y + popover.height) as u32)
                .filter(|y| shot.at(Point::new(x, *y as f32)) == color)
                .count()
        };
        // Both edges of the ring of the field.
        assert!(count(&mut page, focus) >= 4, "{height}");
        let mut presses = 0;
        while page.is_open() {
            let seen = count(&mut page, selection);
            page.key(Enter);
            presses += 1;
            assert!(page.is_open() || seen >= 30, "{height}: chose with {seen}");
            assert!(presses <= 3, "{height}: no choice");
        }
        assert_eq!(page.said, ["Family 0050"]);

        // Typing brings the field back.
        page.key(Enter);
        page.key(ArrowDown);
        page.draw();
        page.write("7");
        assert!(count(&mut page, focus) >= 4, "{height}");
    }
}

#[test]
fn escape_with_a_modifier_keeps_the_focus_in_the_field() {
    let mut page = Page::new("Inter", Some(few())).open();
    page.app.press_with(Escape, Modifiers::SHIFT, false);
    assert!(!page.app.captured);
    assert!(page.is_open());
    assert_eq!(page.focus(), "search");
}

#[test]
fn a_list_that_comes_late_fills_the_open_popover() {
    let mut page = Page::new("Inter", None).open();
    page.write("noto");
    page.key(Enter);
    assert!(page.is_open(), "there is nothing to choose yet");
    page.families = Some(few());
    page.show();
    assert_eq!(page.highlighted().as_deref(), Some("Noto Sans"));
    // The same list again, in a new view, keeps the highlight.
    page.key(ArrowDown);
    page.families = Some(few());
    page.show();
    assert_eq!(page.highlighted().as_deref(), Some("Noto Sans Mono"));
}

#[test]
fn a_long_family_name_ends_in_an_ellipsis() {
    let long = "A family with a name that is much too long for the list and its popover";
    let list: FontFamilies = [long, "Inter"].into_iter().collect();
    let mut page = Page::new(long, Some(list)).open();
    page.draw();
    let shown = page.built();
    assert!(shown[0].1.ends_with('…'), "{shown:?}");
    assert_eq!(shown[1].1, "Inter");
}

#[test]
fn the_focus_and_the_highlight_show_in_every_theme() {
    for (t, cx) in every_theme_and_chrome() {
        let g = t.ground(cx);
        let mut page = Page::with(t.clone(), cx, "Inter", Some(few()), 0.0, ROOM).open();
        let [field, _] = page.parts();
        let (chosen, other) = (page.row(2), page.row(3));
        let shot = page.draw();
        let label = format!("{} {cx:?}", t.name);

        // Down through the top edge of the field.
        let focus = g.interaction.focus.into_iced().into_rgba8();
        let ring = (0..6u8)
            .filter(|y| shot.at(Point::new(field.center_x(), field.y + f32::from(*y))) == focus)
            .count();
        assert!(ring >= 2, "{label}: {ring}");

        // Between the name and the check mark.
        let far = Vector::new(200.0, 0.0);
        let selection = g.interaction.selection.into_iced().into_rgba8();
        assert_eq!(shot.at(chosen + far), selection, "{label}");
        assert_ne!(shot.at(other + far), selection, "{label}");

        // Only the current family has a check mark.
        page.key(ArrowDown);
        let shot = page.draw();
        let [_, rows] = page.parts();
        let end = rows.x + rows.width - PADDINGS.strip[1] - t.sizes.icon_row;
        let marked = |y: f32, ground: [u8; 4]| {
            (0..16 * 16).any(|i| {
                let (x, dy) = ((i % 16) as f32, (i / 16) as f32 - 8.0);
                shot.at(Point::new(end + x, y + dy)) != ground
            })
        };
        let rest = shot.at(chosen + far);
        assert!(marked(chosen.y, rest), "{label}");
        assert!(!marked(other.y, selection), "{label}");
    }
}

/// Turns the wheel beside the popover, until the button is at `top`.
fn scroll_button_to(app: &mut App<Msg>, top: f32) {
    let (stop, offset) = {
        let seen = app.seen();
        (seen.stops[0], seen.scrolls[0].1)
    };
    let at = Point::new(app.room.width - 20.0, 150.0);
    app.wheel(at, top - (stop.y - offset));
    app.draw(iced::Color::WHITE, None);
    app.redraw();
}

#[test]
fn a_page_that_scrolls_under_the_open_picker_changes_the_side_or_closes_it() {
    let t = embedded_face(&Theme::default());
    let picker = font_picker(&t, Chrome::Window, "Inter", Some(&few()), Msg::Font);
    let page = scrollable(column![
        Space::new().height(900),
        picker,
        Space::new().height(900),
    ])
    .width(Fill)
    .height(Fill);
    let mut app = App::new(Size::new(640.0, 640.0), keep_focus_in_view(page));
    app.tab();
    scroll_button_to(&mut app, 100.0);
    app.press(Enter);
    app.draw(iced::Color::WHITE, None);
    let over = |app: &mut App<Msg>| {
        let state = state(&mut app.tree).expect("a picker");
        let node = state.open.as_ref().expect("open").node.clone();
        let popover = node.expect("a layout").bounds();
        let offset = app.seen().scrolls[0].1;
        popover.y < app.seen().stops[0].y - offset
    };
    assert!(!over(&mut app), "under");
    for (top, above) in [(540.0, true), (100.0, false)] {
        scroll_button_to(&mut app, top);
        assert!(app.has_overlay(), "{top}");
        assert_eq!(over(&mut app), above, "{top}");
    }
    scroll_button_to(&mut app, -200.0);
    app.press(ArrowDown);
    assert!(!app.has_overlay());
}
