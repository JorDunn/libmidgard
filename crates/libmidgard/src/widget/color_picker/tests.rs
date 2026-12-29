use super::*;

use iced::advanced::widget::operation::focusable;
use iced::advanced::widget::operation::Scrollable;
use iced::advanced::widget::{tree, Id, Operation, Tree};
use iced::advanced::{layout, mouse, Layout};
use iced::keyboard::Modifiers;
use iced::keyboard::{self, Key};
use iced::widget::{column, row};
use iced::{Event, Point, Rectangle, Size, Vector};
use Named::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, End, Enter, Escape, Home, PageUp};

use crate::style::every_theme_and_chrome;
use crate::widget::picker::State;
use crate::widget::testing::{embedded_face, App, Shot};

const ROOM: Size = Size::new(420.0, 640.0);
const START: Color = Color::rgba(40, 120, 200, 128);

const SHADE: usize = 0;
const HUE: usize = 1;
const ALPHA: usize = 2;

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Color(usize, Color),
    Typed,
}

/// An app with text fields round one or two pickers, that does what the
/// pickers say.
struct Page {
    app: App<Msg>,
    theme: Theme,
    cx: Chrome,
    colors: Vec<Color>,
    /// Space over the first picker.
    top: f32,
    /// Every color that a picker has reported.
    said: Vec<(usize, Color)>,
    /// Whether the last character stayed from the page under the widgets.
    captured: bool,
}

fn view(t: &Theme, cx: Chrome, colors: &[Color], top: f32) -> Element<'static, Msg> {
    let field = || text_input("", "").on_input(|_| Msg::Typed);
    let mut page = column![Space::new().height(top), field()].spacing(8.0);
    for (i, color) in colors.iter().enumerate() {
        page = page.push(color_picker(t, cx, *color, move |c| Msg::Color(i, c)));
    }
    page.push(field()).into()
}

impl Page {
    fn new(colors: &[Color]) -> Self {
        Self::with(Theme::default(), Chrome::Window, colors, 0.0, ROOM)
    }

    fn with(theme: Theme, cx: Chrome, colors: &[Color], top: f32, room: Size) -> Self {
        let theme = embedded_face(&theme);
        Self {
            app: App::new(room, view(&theme, cx, colors, top)),
            theme,
            cx,
            colors: colors.to_vec(),
            top,
            said: Vec::new(),
            captured: false,
        }
    }

    /// A page whose first picker is open.
    fn open() -> Self {
        let mut page = Self::new(&[START]);
        page.focus_button();
        page.key(Enter);
        assert!(page.is_open());
        page
    }

    fn show(&mut self) {
        let view = view(&self.theme, self.cx, &self.colors, self.top);
        self.app.show(view);
    }

    fn answer(&mut self, messages: Vec<Msg>) {
        for message in messages {
            if let Msg::Color(i, color) = message {
                self.colors[i] = color;
                self.said.push((i, color));
            }
        }
        self.show();
    }

    fn key(&mut self, key: Named) {
        let got = self.app.press(key);
        self.answer(got);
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

    fn popover(&mut self) -> Rectangle {
        popover(&mut self.app).bounds()
    }

    /// The bounds of the targets of the four parts.
    fn parts(&mut self) -> Vec<Rectangle> {
        let node = popover(&mut self.app);
        let popover = Layout::new(&node);
        // The page that keeps the focus in view, its scrollable, the column.
        let column = popover.child(0).child(0).child(0);
        column.children().map(|part| part.bounds()).collect()
    }

    /// Where the buttons of the pickers are.
    fn button(&mut self, i: usize) -> Rectangle {
        self.app.seen().stops[1 + i]
    }

    /// The part with the focus, as text for a readable failure.
    fn focus(&mut self) -> &'static str {
        let (focused, total) = self.app.stops();
        let names: &[&str] = match total {
            3 => &["before", "button", "after"],
            7 => &[
                "before", "button", "shade", "hue", "alpha", "field", "after",
            ],
            _ => panic!("{total} stops"),
        };
        focused.map_or("nowhere", |i| names[i])
    }

    fn select_all(&mut self) {
        let ctrl = Modifiers::CTRL;
        self.app.hold(ctrl);
        self.character("a", ctrl);
        self.app.hold(Modifiers::empty());
    }

    fn character(&mut self, text: &str, modifiers: Modifiers) {
        use iced::keyboard::key::{Code, Physical};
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
        self.captured = self.app.captured;
        self.answer(got);
    }

    /// Writes `text` in place of what the hex field holds.
    fn write(&mut self, text: &str) {
        for _ in 0..7 {
            if self.focus() != "field" {
                self.app.tab();
            }
        }
        assert_eq!(self.focus(), "field");
        self.select_all();
        for c in text.chars() {
            self.character(&c.to_string(), Modifiers::empty());
        }
    }

    fn state(&mut self) -> &mut Shades {
        &mut state(&mut self.app.tree).expect("a picker").choice
    }

    fn draw(&mut self) -> Shot {
        let base = self.theme.ground(self.cx).surface.base.into_iced();
        self.app.draw(base, None)
    }
}

/// The state of the first picker.
fn state(tree: &mut Tree) -> Option<&mut State<Shades>> {
    if tree.tag == tree::Tag::of::<State<Shades>>() {
        return Some(tree.state.downcast_mut());
    }
    tree.children.iter_mut().find_map(state)
}

/// The layout of the open popover of the first picker.
fn popover(app: &mut App<Msg>) -> layout::Node {
    let state = state(&mut app.tree).expect("a picker");
    let open = state.open.as_ref().expect("an open picker");
    open.node.clone().expect("a layout")
}

/// A point at a share of a part's target.
fn at(part: Rectangle, x: f32, y: f32) -> Point {
    Point::new(part.x + part.width * x, part.y + part.height * y)
}

#[test]
fn the_button_opens_the_picker_and_closes_it() {
    let mut page = Page::new(&[START]);
    assert!(!page.is_open());
    let button = page.button(0).center();
    page.click(button);
    assert!(page.is_open());
    assert_eq!(page.focus(), "shade");
    page.click(button);
    assert!(!page.is_open());
    assert_eq!(page.focus(), "button");
    for key in [Enter, Named::Space] {
        page.key(key);
        assert!(page.is_open());
        page.key(Enter);
        assert!(!page.is_open());
    }
    assert_eq!(page.said, [], "nothing was chosen");
}

#[test]
fn the_enter_that_opens_the_picker_does_not_close_it_when_held() {
    let mut page = Page::open();
    page.app.press_with(Enter, Modifiers::empty(), true);
    assert!(page.is_open());
    assert!(page.app.captured);
}

#[test]
fn tab_reaches_every_part_in_the_place_of_the_button() {
    let mut page = Page::open();
    for part in ["shade", "hue", "alpha", "field"] {
        assert_eq!(page.focus(), part);
        page.app.tab();
    }
    // Past the last part the picker closes and keeps the color.
    assert_eq!(page.focus(), "after");
    assert!(!page.is_open());

    // Past the first part too, with the focus on the button.
    let mut page = Page::open();
    assert_eq!(page.focus(), "shade");
    page.app.shift_tab();
    assert_eq!(page.focus(), "button");
    assert!(!page.is_open());
    page.app.shift_tab();
    assert_eq!(page.focus(), "before");
    assert_eq!(page.said, [], "nothing was chosen");
}

#[test]
fn arrow_keys_change_the_choice_in_steps() {
    let mut page = Page::open();
    let steps = [
        (ArrowRight, 0.01, 0.0),
        (ArrowLeft, -0.01, 0.0),
        (ArrowUp, 0.0, 0.01),
        (ArrowDown, 0.0, -0.01),
        (PageUp, 0.0, 0.1),
    ];
    for (key, s, v) in steps {
        let before = page.state().hsv;
        page.key(key);
        let after = page.state().hsv;
        assert!((after.s - before.s - s).abs() < 1e-4, "{key:?}");
        assert!((after.v - before.v - v).abs() < 1e-4, "{key:?}");
        assert_eq!(after.h, before.h);
        assert_eq!(page.said.last(), Some(&(0, after.color(START.a))));
    }
    page.key(Home);
    assert_eq!(page.state().hsv.s, 0.0);
    page.key(End);
    assert_eq!(page.state().hsv.s, 1.0);

    page.app.tab();
    page.key(Home);
    assert_eq!(page.state().hsv.h, 0.0);
    page.key(ArrowRight);
    assert!((page.state().hsv.h - 0.01).abs() < 1e-4);
}

#[test]
fn a_step_in_the_alpha_can_be_taken_back() {
    let mut page = Page::open();
    page.app.tab();
    page.app.tab();
    page.key(End);
    assert_eq!(page.colors[0], START.with_alpha(255));
    let mut seen = vec![255];
    for _ in 0..100 {
        page.key(ArrowLeft);
        seen.push(page.colors[0].a);
    }
    assert_eq!(seen.last(), Some(&0));
    for alpha in seen.iter().rev().skip(1) {
        page.key(ArrowRight);
        assert_eq!(page.colors[0], START.with_alpha(*alpha));
    }
}

#[test]
fn keys_in_one_batch_add_up() {
    let mut page = Page::open();
    let s = page.state().hsv.s;
    // The app has not shown the first color when the second key comes.
    let mut got = page.app.press(ArrowRight);
    got.extend(page.app.press(ArrowRight));
    assert_eq!(got.len(), 2);
    page.answer(got);
    assert!((page.state().hsv.s - s - 0.02).abs() < 1e-4);
}

#[test]
fn the_pointer_chooses_and_drags_past_the_edge() {
    use mouse::{Button::Left, Event::*};
    let mut page = Page::open();
    let parts = page.parts();
    page.click(at(parts[HUE], 0.0, 0.5) + Vector::new(1.0, 0.0));
    assert_eq!(page.state().hsv.h, 0.0);
    assert_eq!(page.focus(), "hue");
    page.click(at(parts[SHADE], 0.5, 0.5));
    let Hsv { s, v, .. } = page.state().hsv;
    assert!((s - 0.5).abs() < 0.01 && (v - 0.5).abs() < 0.01, "{s} {v}");
    assert_eq!(page.focus(), "shade");
    // Anywhere in the target is on the strip.
    let top = at(parts[ALPHA], 0.5, 0.0) + Vector::new(0.0, 1.0);
    page.click(top);
    assert!(page.colors[0].a.abs_diff(128) <= 1);

    let got = page.app.send(Event::Mouse(ButtonPressed(Left)), Some(top));
    page.answer(got);
    let position = Point::new(ROOM.width - 1.0, ROOM.height - 1.0);
    let moved = Event::Mouse(CursorMoved { position });
    let got = page.app.send(moved.clone(), Some(position));
    page.answer(got);
    assert_eq!(page.colors[0].a, 255);
    page.app
        .send(Event::Mouse(ButtonReleased(Left)), Some(position));
    assert_eq!(page.app.send(moved, Some(top)), [], "let go");
    assert!(page.is_open());
}

#[test]
fn a_finger_chooses() {
    let mut page = Page::open();
    let parts = page.parts();
    let got = page.app.tap(at(parts[SHADE], 0.5, 0.5));
    page.answer(got);
    assert!((page.state().hsv.s - 0.5).abs() < 0.01);
    page.app.tap(Point::new(ROOM.width - 1.0, 1.0));
    assert!(!page.is_open());
}

#[test]
fn escape_brings_back_the_color_from_before() {
    let mut page = Page::open();
    page.key(PageUp);
    page.app.tab();
    page.key(PageUp);
    page.write("#010203");
    assert_eq!(page.colors, [Color::rgb(1, 2, 3)]);
    page.key(Escape);
    assert_eq!(page.said.last(), Some(&(0, START)));
    assert!(!page.is_open());
    assert_eq!(page.focus(), "button");

    // With nothing to undo it only closes.
    page.said.clear();
    page.key(Enter);
    page.key(Escape);
    assert!(!page.is_open());
    assert_eq!(page.said, []);
    // Closed, it leaves Escape to the app.
    assert_eq!(page.app.press(Escape), []);
    assert!(!page.app.captured);
}

#[test]
fn escape_with_a_modifier_does_not_take_the_focus_from_the_field() {
    let mut page = Page::open();
    page.write("#010203");
    page.app.press_with(Escape, Modifiers::SHIFT, false);
    assert!(!page.app.captured, "it is the app's");
    assert!(page.is_open());
    assert_eq!(page.focus(), "field");
}

#[test]
fn a_letter_does_not_reach_the_page_from_any_part() {
    let mut page = Page::open();
    for part in ["shade", "hue", "alpha", "field"] {
        assert_eq!(page.focus(), part);
        for (text, modifiers) in [
            ("q", Modifiers::empty()),
            ("/", Modifiers::empty()),
            ("Q", Modifiers::SHIFT),
        ] {
            page.character(text, modifiers);
            assert!(page.captured, "{text} on the {part}");
        }
        page.app.press(Named::Space);
        assert!(page.app.captured, "Space on the {part}");
        page.app.tab();
    }
    assert!(page.said.is_empty());
}

#[test]
fn a_shortcut_with_ctrl_alt_or_super_reaches_the_page_from_the_parts() {
    let mut page = Page::open();
    // The field takes some of these for itself.
    for part in ["shade", "hue", "alpha"] {
        assert_eq!(page.focus(), part);
        for modifiers in [
            Modifiers::CTRL,
            Modifiers::ALT,
            Modifiers::LOGO,
            Modifiers::CTRL | Modifiers::SHIFT,
        ] {
            page.character("q", modifiers);
            assert!(!page.captured, "{modifiers:?} on the {part}");
        }
        page.app.tab();
    }
}

#[test]
fn enter_accepts_from_every_part() {
    for tabs in 0..4 {
        let mut page = Page::open();
        page.key(ArrowUp);
        let chosen = page.colors[0];
        assert_ne!(chosen, START);
        (0..tabs).for_each(|_| page.app.tab());
        page.key(Enter);
        assert!(!page.is_open());
        assert_eq!(page.colors, [chosen]);
        assert_eq!(page.focus(), "button");
        // The next Escape goes back to this color, not to the first one.
        page.key(Enter);
        page.key(ArrowUp);
        page.key(Escape);
        assert_eq!(page.colors, [chosen]);
    }
}

#[test]
fn a_hex_value_is_taken_as_it_is_typed() {
    for (text, color) in [
        ("#102030", Color::rgb(16, 32, 48)),
        ("#10203040", Color::rgba(16, 32, 48, 64)),
        ("#abcdefAB", Color::rgba(171, 205, 239, 171)),
        ("#808080", Color::rgb(128, 128, 128)),
        ("#00000000", Color::rgba(0, 0, 0, 0)),
    ] {
        let mut page = Page::open();
        page.write(text);
        assert_eq!(page.colors, [color]);
        assert_eq!(page.state().text, text, "the field keeps the user's text");
        assert!(!page.state().is_wrong());
        // Going through the parts changes nothing.
        page.app.shift_tab();
        page.app.shift_tab();
        page.key(Enter);
        assert_eq!(page.colors, [color]);
    }
}

#[test]
fn a_wrong_hex_value_is_marked_and_changes_nothing() {
    let long = "#".repeat(300);
    for text in ["", "#", "#12345", "102030", "#10203G", "#1020304", &long] {
        let mut page = Page::open();
        page.write("#");
        page.said.clear();
        page.write(text);
        if text.is_empty() {
            page.select_all();
            page.key(Named::Backspace);
        }
        let last = page.colors[0];
        assert!(page.state().is_wrong(), "{text}");
        assert_eq!(page.state().color, last);
        page.key(Enter);
        assert!(page.is_open(), "Enter does not drop what the user typed");
        // A choice by eye puts it right.
        page.app.shift_tab();
        page.key(Home);
        assert!(!page.state().is_wrong());
        let color = page.colors[0];
        assert_eq!(page.state().text, hex(color));
    }
    let mut page = Page::open();
    page.write("#12");
    assert_eq!(page.said, [], "no color on the way");
    page.key(Escape);
    page.key(Enter);
    assert!(!page.state().is_wrong(), "a new start");
}

#[test]
fn a_way_out_of_grey_keeps_the_hue() {
    let mut page = Page::open();
    let hue = page.state().hsv.h;
    for grey in ["#808080", "#FFFFFF", "#000000"] {
        page.write(grey);
        assert_eq!(page.state().hsv.h, hue, "{grey}");
        (0..3).for_each(|_| page.app.shift_tab());
        page.key(PageUp);
        page.key(End);
        let color = page.colors[0];
        assert!(color.b > color.r, "{grey} went to {color}");
        page.key(Named::PageDown);
    }
}

#[test]
fn a_new_color_from_the_app_wins() {
    let mut page = Page::open();
    let other = Color::rgb(1, 100, 2);
    page.colors[0] = other;
    page.show();
    assert!(page.is_open());
    assert_eq!(page.state().color, other);
    assert_eq!(page.state().text, "#016402FF");
}

#[test]
fn a_press_outside_closes_and_keeps_the_color() {
    let mut page = Page::open();
    page.key(ArrowUp);
    let chosen = page.colors[0];
    page.click(Point::new(ROOM.width - 1.0, ROOM.height - 1.0));
    assert!(!page.is_open());
    assert_eq!(page.colors, [chosen]);
}

#[test]
fn a_press_beside_the_parts_keeps_the_focus() {
    let mut page = Page::open();
    page.app.tab();
    let popover = page.popover();
    page.click(popover.position() + Vector::new(3.0, 3.0));
    assert!(page.is_open());
    assert_eq!(page.focus(), "hue");
    assert_eq!(page.said, []);
}

#[test]
fn only_one_picker_is_open_at_a_time() {
    let room = Size::new(600.0, 640.0);
    let mut page = Page::with(
        Theme::default(),
        Chrome::Window,
        &[START, Color::WHITE],
        0.0,
        room,
    );
    // The second button, under the popover of the first, sticks out of it.
    let (first, second) = (page.button(0), page.button(1));
    page.click(second.center());
    assert!(page.is_open());
    page.click(first.center());
    let popover = page.popover();
    assert!((popover.y - first.y - first.height - 4.0).abs() <= 0.5);
    page.key(ArrowUp);
    assert_eq!(page.said.last().map(|(i, _)| *i), Some(0));
    assert_eq!(page.app.stops().1, 8, "the parts of one picker");
}

#[test]
fn the_popover_grows_away_from_the_button_and_stays_in_the_window() {
    // Room below; room above only; more room below, but not enough.
    for (top, height, down) in [
        (0.0, 640.0, true),
        (500.0, 640.0, false),
        (0.0, 300.0, true),
        (160.0, 340.0, false),
    ] {
        let room = Size::new(ROOM.width, height);
        let mut page = Page::with(Theme::default(), Chrome::Window, &[START], top, room);
        page.focus_button();
        page.key(Enter);
        let (button, popover) = (page.button(0), page.popover());
        assert!(!popover.intersects(&button), "{top} {height}");
        assert_eq!(popover.y > button.y, down, "{top} {height}");
        assert!(popover.y >= 0.0 && popover.y + popover.height <= height);
        // Each part comes into view with the focus.
        for part in SHADE..=3 {
            let shown = page.parts()[part];
            let y = shown.y - scrolled(&mut page);
            if shown.height <= popover.height {
                assert!(y >= popover.y - 0.5, "{top} {height} {part}");
                assert!(y + shown.height <= popover.y + popover.height + 0.5);
            }
            page.app.tab();
        }
    }
}

/// How far the popover is scrolled down.
fn scrolled(page: &mut Page) -> f32 {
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
    let state = state(&mut page.app.tree).expect("a picker");
    let mut content = content(&page.theme, page.cx, &state.choice, None);
    let open = state.open.as_mut().expect("an open picker");
    let layout = Layout::new(open.node.as_ref().expect("a layout"));
    let mut find = Find(0.0);
    content
        .as_widget_mut()
        .operate(&mut open.tree, layout, &page.app.renderer, &mut find);
    find.0
}

#[test]
fn a_narrow_window_moves_and_narrows_the_popover() {
    let button = row![
        Space::new().width(200),
        color_picker(&Theme::default(), Chrome::Window, START, |c| Msg::Color(
            0, c
        )),
    ];
    let mut app = App::new(Size::new(340.0, 640.0), button);
    app.tab();
    app.press(Enter);
    for width in [340.0, 200.0] {
        app.resize(Size::new(width, 640.0));
        let popover = popover(&mut app).bounds();
        assert!(popover.x >= 0.0 && popover.x + popover.width <= width);
    }
}

#[test]
fn a_page_that_scrolls_keeps_the_button_in_view() {
    let t = Theme::default();
    let page = scrollable(column![
        Space::new().height(900),
        color_picker(&t, Chrome::Window, START, |c| Msg::Color(0, c)),
        Space::new().height(900),
    ]);
    let mut app = App::new(ROOM, keep_focus_in_view(page));
    app.tab();
    let before = app.seen().scrolls[0].1;
    assert!(before > 0.0);
    app.press(Enter);
    for _ in 0..3 {
        app.tab();
        app.redraw();
        assert_eq!(app.seen().scrolls[0].1, before);
    }
    assert!(app.has_overlay());
}

/// Pages in which the button of an open picker can go out of view, each with a
/// point to turn the wheel at that is beside the popover.
fn scrolling_pages() -> [(&'static str, Element<'static, Msg>, Point); 4] {
    let picker = || {
        color_picker(&Theme::default(), Chrome::Window, START, |c| {
            Msg::Color(0, c)
        })
    };
    let tall = |before: f32| {
        scrollable(column![
            Space::new().height(before),
            picker(),
            Space::new().height(2000),
        ])
        .width(Fill)
    };
    let beside = Point::new(ROOM.width - 20.0, 150.0);
    [
        ("page", keep_focus_in_view(tall(900.0).height(Fill)), beside),
        (
            "inner list",
            column![Space::new().height(100), tall(150.0).height(200)].into(),
            beside,
        ),
        (
            "list in a page that is scrolled",
            keep_focus_in_view(
                scrollable(column![
                    Space::new().height(700),
                    tall(150.0).height(200),
                    Space::new().height(700),
                ])
                .height(300),
            ),
            beside,
        ),
        (
            "sideways",
            scrollable(row![
                Space::new().width(200),
                picker(),
                Space::new().width(2000),
            ])
            .direction(Direction::Horizontal(Scrollbar::new()))
            .height(120)
            .into(),
            Point::new(ROOM.width - 20.0, 20.0),
        ),
    ]
}

fn turn(app: &mut App<Msg>, at: Point, by: Vector) {
    let delta = mouse::ScrollDelta::Pixels { x: by.x, y: by.y };
    let wheel = mouse::Event::WheelScrolled { delta };
    app.send(Event::Mouse(wheel), Some(at));
    app.draw(iced::Color::WHITE, None);
    app.redraw();
}

fn assert_in_window(app: &mut App<Msg>, label: &str) {
    let (b, room) = (popover(app).bounds(), app.room);
    let inside =
        b.x >= 0.0 && b.y >= 0.0 && b.x + b.width <= room.width && b.y + b.height <= room.height;
    assert!(inside, "{label}: {b:?}");
}

#[test]
fn the_picker_closes_when_its_button_goes_out_of_view() {
    for i in 0..4 {
        for back in [false, true] {
            let (name, page, at) = scrolling_pages().into_iter().nth(i).expect("a page");
            let label = format!("{name}, back {back}");
            let mut app = App::new(ROOM, page);
            app.tab();
            // Start with the button in view, whatever holds it.
            if i == 2 {
                turn(&mut app, Point::new(400.0, 290.0), Vector::ZERO);
            }
            app.press(Enter);
            app.draw(iced::Color::WHITE, None);
            app.redraw();
            assert!(app.has_overlay(), "{label}: opens");
            let mut said = app.press(ArrowUp);
            assert_eq!(said.len(), 1, "{label}");
            let by = if back { 40.0 } else { -40.0 };
            let by = if name == "sideways" {
                Vector::new(by, 0.0)
            } else {
                Vector::new(0.0, by)
            };
            for _ in 0..30 {
                turn(&mut app, at, by);
                if !app.has_overlay() {
                    break;
                }
                assert_in_window(&mut app, &label);
                said.extend(app.press(ArrowUp));
            }
            // To the other side the short lists end before the button is out.
            if back && i > 0 {
                continue;
            }
            assert!(!app.has_overlay(), "{label}: closes");
            assert_eq!(app.press(ArrowUp), [], "{label}: no choice out of view");
            assert_eq!(app.stops().0, None, "{label}");
            // It keeps the last color that it reported.
            let last = said.last().cloned();
            let kept = state(&mut app.tree).expect("a picker").choice.color;
            assert_eq!(last, Some(Msg::Color(0, kept)), "{label}");
        }
    }
}

/// An open picker 200 down a page that scrolls and does not follow the focus.
fn open_in_a_page() -> App<Msg> {
    let picker = color_picker(&Theme::default(), Chrome::Window, START, |c| {
        Msg::Color(0, c)
    });
    let page = column![Space::new().height(200), picker, Space::new().height(2000)];
    let mut app = App::new(ROOM, scrollable(page).width(Fill).height(Fill));
    app.tab();
    app.press(Enter);
    app
}

fn resize(app: &mut App<Msg>, width: f32, height: f32) {
    app.resize(Size::new(width, height));
    app.draw(iced::Color::WHITE, None);
    app.redraw();
}

#[test]
fn a_smaller_window_keeps_the_picker_in_it_or_closes_it() {
    let mut app = open_in_a_page();
    for (width, height) in [(420.0, 500.0), (300.0, 420.0), (200.0, 300.0)] {
        resize(&mut app, width, height);
        assert!(app.has_overlay(), "{width} {height}");
        assert_in_window(&mut app, "smaller");
        assert_eq!(app.stops().0, Some(1), "the area keeps the focus");
    }
    // The button is below the window.
    resize(&mut app, 300.0, 180.0);
    assert!(!app.has_overlay());
}

#[test]
fn a_drag_ends_with_the_picker_that_goes_out_of_view() {
    use mouse::{Button::Left, Event::*};
    let mut app = open_in_a_page();
    let start = popover(&mut app).bounds().center();
    let got = app.send(Event::Mouse(ButtonPressed(Left)), Some(start));
    let color = state(&mut app.tree).expect("a picker").choice.color;
    assert_eq!(got, [Msg::Color(0, color)]);
    resize(&mut app, 300.0, 180.0);
    assert!(!app.has_overlay());
    let moved = |position| Event::Mouse(CursorMoved { position });
    let at = Point::new(20.0, 20.0);
    assert_eq!(app.send(moved(at), Some(at)), []);
    app.send(Event::Mouse(ButtonReleased(Left)), Some(at));
    assert_eq!(state(&mut app.tree).expect("a picker").choice.color, color);
    // Opened again, it does not go on with the drag.
    resize(&mut app, ROOM.width, ROOM.height);
    app.tab();
    app.press(Enter);
    assert!(app.has_overlay());
    assert_eq!(app.send(moved(start), Some(start)), []);
}

#[test]
fn a_press_on_the_hidden_part_of_the_button_is_a_press_outside() {
    let (_, page, at) = scrolling_pages().into_iter().nth(1).expect("a page");
    let mut app = App::new(ROOM, page);
    app.tab();
    app.press(Enter);
    // The list starts at 100, and the button now ends at 120.
    turn(&mut app, at, Vector::new(0.0, -170.0));
    assert!(app.has_overlay());
    app.click(Point::new(30.0, 90.0));
    assert!(!app.has_overlay());
}

#[test]
fn a_press_on_the_button_let_go_elsewhere_moves_the_focus_to_it() {
    use mouse::{Button::Left, Event::*};
    let mut page = Page::open();
    page.app.tab();
    let button = page.button(0).center();
    let far = Point::new(ROOM.width - 1.0, ROOM.height - 1.0);
    page.app
        .send(Event::Mouse(ButtonPressed(Left)), Some(button));
    page.app.send(Event::Mouse(ButtonReleased(Left)), Some(far));
    page.show();
    assert!(page.is_open());
    assert_eq!(page.focus(), "button");
    page.app.tab();
    assert_eq!(page.focus(), "shade");
    page.app.shift_tab();
    assert_eq!(page.focus(), "button");
}

#[test]
fn space_on_the_focused_button_closes_the_picker() {
    use mouse::{Button::Left, Event::*};
    let mut page = Page::open();
    let button = page.button(0).center();
    let far = Point::new(ROOM.width - 1.0, ROOM.height - 1.0);
    page.app
        .send(Event::Mouse(ButtonPressed(Left)), Some(button));
    page.app.send(Event::Mouse(ButtonReleased(Left)), Some(far));
    page.show();
    assert_eq!(page.focus(), "button");
    page.character("q", Modifiers::empty());
    assert!(page.captured);
    page.app.press_with(Named::Space, Modifiers::SHIFT, false);
    assert!(page.app.captured, "Shift+Space is not the button's");
    assert!(page.is_open());
    page.key(Named::Space);
    assert!(!page.is_open());
}

#[test]
fn escape_puts_the_picker_back_before_the_app_answers() {
    // A grey does not show its hue, but the hue comes back too.
    for start in [START, Color::rgb(128, 128, 128)] {
        let mut page = Page::new(&[start]);
        page.focus_button();
        page.key(Enter);
        let hsv = page.state().hsv;
        page.key(PageUp);
        page.app.tab();
        page.key(PageUp);
        assert_eq!(page.app.press(Escape), [Msg::Color(0, start)]);
        assert_eq!(page.state().color, start);
        assert_eq!(page.state().hsv, hsv);
    }
}

#[test]
fn escape_goes_back_past_a_change_from_the_app() {
    let mut page = Page::open();
    page.colors[0] = Color::WHITE;
    page.show();
    page.key(Escape);
    assert_eq!(page.colors, [START]);
}

#[test]
fn a_low_popover_shows_the_whole_ring_of_a_wrong_field() {
    for (t, cx) in every_theme_and_chrome() {
        let room = Size::new(ROOM.width, 340.0);
        let mut page = Page::with(t.clone(), cx, &[START], 0.0, room);
        page.focus_button();
        page.key(Enter);
        page.write("#12");
        page.app.redraw();
        let focus = t.ground(cx).interaction.focus.into_iced().into_rgba8();
        let field = page.parts()[3];
        let bottom = field.y + field.height - scrolled(&mut page);
        let shot = page.draw();
        let x = field.x + field.width * 0.4;
        let ring = (1..4u8)
            .filter(|y| shot.at(Point::new(x, bottom - f32::from(*y))) == focus)
            .count();
        assert!(ring >= 2, "{} {cx:?}: {ring}", t.name);
    }
}

#[test]
fn a_translucent_color_shows_a_checker() {
    for (t, cx) in every_theme_and_chrome() {
        for (alpha, checker) in [(255, false), (128, true), (0, true)] {
            let color = START.with_alpha(alpha);
            let mut page = Page::with(t.clone(), cx, &[color], 0.0, ROOM);
            let button = page.button(0);
            let reserved = ring_reach(&t);
            let left = button.x + reserved + PADDINGS.pill_button[1];
            let shot = page.draw();
            // The middle square and the one on its left.
            let middle = shot.at(Point::new(left + 12.0, button.center_y()));
            let beside = shot.at(Point::new(left + 4.0, button.center_y()));
            let apart = (0..3).map(|i| middle[i].abs_diff(beside[i])).max();
            if checker {
                assert!(apart >= Some(30), "{} {cx:?} {alpha}: {apart:?}", t.name);
            } else {
                let Color { r, g, b, .. } = color;
                assert_eq!(middle, [r, g, b, 255]);
                assert_eq!(beside, middle);
            }
        }
    }
}

#[test]
fn the_picture_shows_the_color_that_it_chooses() {
    for (t, cx) in every_theme_and_chrome() {
        let mut page = Page::with(t.clone(), cx, &[Color::rgb(0, 0, 255)], 0.0, ROOM);
        page.focus_button();
        page.key(Enter);
        let shade = page.parts()[SHADE];
        let shot = page.draw();
        for (x, y) in [(0.3, 0.3), (0.7, 0.4), (0.5, 0.8)] {
            let point = at(shade, x, y);
            let pixel = Point::new(point.x.floor(), point.y.floor());
            let seen = shot.at(pixel);
            page.click(pixel + Vector::new(0.5, 0.5));
            let Color { r, g, b, .. } = page.colors[0];
            for (seen, chosen) in seen.into_iter().zip([r, g, b]) {
                assert!(seen.abs_diff(chosen) <= 2, "{} {seen} {chosen}", t.name);
            }
        }
    }
}

/// The area alone, `side` wide, with its picture `pad` in from the corner.
/// The mark is at the lower left, away from where the tests look.
fn area(t: &Theme, side: f32, pad: f32) -> (App<Act>, Hsv) {
    let hsv = Hsv {
        h: 0.6,
        s: 0.1,
        v: 0.1,
    };
    let track = Track {
        part: Part::Shade,
        look: Look::new(t, Chrome::Window),
        hsv,
        alpha: 255,
        pad,
    };
    let room = side + 2.0 * pad;
    (App::new(Size::new(room, room), track), hsv)
}

/// The color that the area of `side` chooses at a place in its picture.
fn chosen(hsv: Hsv, side: f32, x: f32, y: f32) -> [u8; 3] {
    let share = |at: f32| ((at - 8.0) / (side - 16.0)).clamp(0.0, 1.0);
    let color = Hsv {
        s: share(x),
        v: 1.0 - share(y),
        ..hsv
    };
    let Color { r, g, b, .. } = color.color(255);
    [r, g, b]
}

fn most_apart(seen: [u8; 4], want: [u8; 3]) -> u8 {
    (0..3).map(|i| seen[i].abs_diff(want[i])).max().unwrap_or(0)
}

/// A GPU eases between the stops of a gradient and the software renderer does
/// not, so a picture here proves nothing about a gradient. Solid cells are the
/// same in every renderer: the pixels of each cell are equal, across and down.
#[test]
fn the_area_is_solid_cells_that_change_evenly() {
    let side = 202.0;
    let (mut app, hsv) = area(&Theme::default(), side, 0.0);
    let shot = app.draw(iced::Color::WHITE, None);
    // Clear of the round corners and of the mark.
    // Even, so that `x` and `x + 1` are in one cell.
    for x in [60.0, 120.0, 180.0] {
        let mut before: Option<[u8; 4]> = None;
        for cell in 8..93u8 {
            let y = f32::from(cell) * 2.0;
            let seen = shot.at(Point::new(x, y));
            assert_eq!(shot.at(Point::new(x, y + 1.0)), seen, "{x} {y}");
            assert_eq!(shot.at(Point::new(x + 1.0, y)), seen, "{x} {y}");
            let want = chosen(hsv, side, x + 0.5, y + 1.0);
            assert!(most_apart(seen, want) <= 2, "{x} {y}: {seen:?} {want:?}");
            if let Some(before) = before {
                for i in 0..3 {
                    let fall = i16::from(before[i]) - i16::from(seen[i]);
                    assert!((0..=3).contains(&fall), "{x} {y}: {fall}");
                }
            }
            before = Some(seen);
        }
    }
}

/// A cell that ends between two pixels must not let the ground through.
#[test]
fn the_area_has_no_gaps_at_a_fractional_scale() {
    for (t, _) in every_theme_and_chrome() {
        for (side, pad) in [(202.0, 0.0), (202.0, 4.3), (90.0, 4.0)] {
            let (mut app, hsv) = area(&t, side, pad);
            for scale in [1.0, 1.25, 1.5, 1.75] {
                let shot = app.draw_scaled(scale, iced::Color::BLACK, None);
                // Clear of the outline, the round corners and the mark.
                let pixels = |at: f32| ((pad + at) * scale).ceil() as u16;
                for py in pixels(20.0)..pixels(side - 30.0) {
                    for px in pixels(40.0)..pixels(side - 20.0) {
                        let (px, py) = (f32::from(px), f32::from(py));
                        let seen = shot.at(Point::new(px, py));
                        let x = (px + 0.5) / scale - pad;
                        let y = (py + 0.5) / scale - pad;
                        let want = chosen(hsv, side, x, y);
                        let apart = most_apart(seen, want);
                        let most = if side > 100.0 { 3 } else { 4 };
                        assert!(
                            apart <= most,
                            "{} {side} {scale} at {px} {py}: {seen:?} {want:?}",
                            t.name
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn every_part_shows_a_focus_ring() {
    for (t, cx) in every_theme_and_chrome() {
        let focus = t.ground(cx).interaction.focus.into_iced().into_rgba8();
        assert!(t.geometry.stroke.ring >= 2.0);
        let mut page = Page::with(t.clone(), cx, &[START], 0.0, ROOM);
        page.focus_button();
        page.key(Enter);
        let parts = page.parts();
        let check = |page: &mut Page, focused: usize| {
            let shot = page.draw();
            for (i, part) in parts.iter().enumerate() {
                // Down through the top edge, beside any mark or text.
                let x = part.x + part.width * 0.4;
                let ring = (0..12u8)
                    .filter(|y| shot.at(Point::new(x, part.y + f32::from(*y))) == focus)
                    .count();
                let label = format!("{} {cx:?}: focus {focused}, part {i}", t.name);
                assert_eq!(ring >= 2, i == focused, "{label}: {ring}");
            }
        };
        for i in 0..4 {
            check(&mut page, i);
            page.app.tab();
        }
        // A wrong field has a danger ring, and the focus goes round it.
        page.focus_button();
        page.key(Enter);
        page.write("#12");
        check(&mut page, 3);
    }
}

#[test]
fn the_field_never_looks_disabled() {
    for (t, cx) in every_theme_and_chrome() {
        let g = t.ground(cx);
        let mut page = Page::with(t.clone(), cx, &[START], 0.0, ROOM);
        page.focus_button();
        page.key(Enter);
        let draw = |page: &mut Page| {
            let field = page.parts()[3];
            let shot = page.draw();
            // At the bottom, clear of the text, and on the edge under it.
            let bottom = field.y + field.height - t.sizes.gap_tight;
            (0..8)
                .map(|y| shot.at(Point::new(field.center_x(), bottom - 0.5 - y as f32)))
                .collect::<Vec<_>>()
        };
        page.write("#12");
        let danger = g.status.danger.into_iced().into_rgba8();
        assert!(draw(&mut page).contains(&danger), "{} {cx:?}", t.name);
        page.app.shift_tab();
        assert!(draw(&mut page).contains(&danger), "{} {cx:?}", t.name);
    }
}
