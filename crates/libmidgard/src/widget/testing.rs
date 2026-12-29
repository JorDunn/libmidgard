//! Drives a widget in a test as iced's runtime does, over the software
//! renderer and with no window.

use iced::advanced::renderer::Headless;
use iced::advanced::widget::operation::{self, focusable, Operation, Outcome, Scrollable};
use iced::advanced::widget::{Id, Tree};
use iced::advanced::{clipboard, layout, mouse, overlay, renderer};
use iced::advanced::{Layout, Renderer as _, Shell};
use iced::keyboard::{self, key, Modifiers};
use iced::{touch, window, Element, Event, Point, Rectangle, Size, Vector};
use midgard_theme::Theme;

/// `t` with iced's embedded face, so widths do not depend on the machine.
pub(crate) fn embedded_face(t: &Theme) -> Theme {
    let mut t = t.clone();
    t.typography.families.ui = "Fira Sans".to_owned();
    t.typography.families.display = "Fira Sans".to_owned();
    t
}

type Over<'a, M> = overlay::Nested<'a, M, iced::Theme, iced::Renderer>;

pub(crate) struct App<M: 'static> {
    pub element: Element<'static, M>,
    pub tree: Tree,
    pub node: layout::Node,
    pub room: Size,
    pub renderer: iced::Renderer,
    pub captured: bool,
    pub clipboard: Board,
}

/// A clipboard that keeps what is written to it, and always holds `paste`.
#[derive(Default)]
pub(crate) struct Board {
    pub written: Vec<String>,
}

impl clipboard::Clipboard for Board {
    fn read(&self, _kind: clipboard::Kind) -> Option<String> {
        Some("pasted".to_owned())
    }

    fn write(&mut self, _kind: clipboard::Kind, contents: String) {
        self.written.push(contents);
    }
}

impl<M> App<M> {
    pub fn new(room: Size, element: impl Into<Element<'static, M>>) -> Self {
        let renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            iced::Font::DEFAULT,
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("the software renderer needs no display");
        let element = element.into();
        let mut app = Self {
            tree: Tree::new(element.as_widget()),
            element,
            node: layout::Node::default(),
            room,
            renderer,
            captured: false,
            clipboard: Board::default(),
        };
        app.lay_out();
        app.redraw();
        app
    }

    fn lay_out(&mut self) {
        let limits = layout::Limits::new(Size::ZERO, self.room);
        self.node = self
            .element
            .as_widget_mut()
            .layout(&mut self.tree, &self.renderer, &limits);
    }

    /// What an app does after a message: a new view over the old tree.
    pub fn show(&mut self, element: impl Into<Element<'static, M>>) {
        self.rebuild(element);
        self.redraw();
    }

    /// [`App::show`] before the next frame, where the tasks of an update run.
    pub fn rebuild(&mut self, element: impl Into<Element<'static, M>>) {
        self.element = element.into();
        self.tree.diff(self.element.as_widget());
        self.lay_out();
    }

    pub fn resize(&mut self, room: Size) {
        self.room = room;
        self.lay_out();
        self.redraw();
    }

    pub fn redraw(&mut self) {
        let now = std::time::Instant::now();
        let event = Event::Window(window::Event::RedrawRequested(now));
        assert!(self.send(event, None).is_empty());
    }

    /// The overlay of the page, if one is open, with its layout.
    fn over<T>(
        &mut self,
        f: impl FnOnce(Over<'_, M>, &layout::Node, &mut iced::Renderer) -> T,
    ) -> Option<T> {
        let mut over = self
            .element
            .as_widget_mut()
            .overlay(
                &mut self.tree,
                Layout::new(&self.node),
                &self.renderer,
                &Rectangle::with_size(self.room),
                Vector::ZERO,
            )
            .map(overlay::Nested::new)?;
        let node = over.layout(&self.renderer, self.room);
        Some(f(over, &node, &mut self.renderer))
    }

    /// Sends an event to the overlay, and to the page if the overlay leaves it.
    pub fn send(&mut self, event: Event, at: Option<Point>) -> Vec<M> {
        let mut messages = Vec::new();
        let mut cursor = at.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
        let mut board = std::mem::take(&mut self.clipboard);
        let over = self.over(|mut over, node, renderer| {
            let mut shell = Shell::new(&mut messages);
            let layout = Layout::new(node);
            over.update(&event, layout, cursor, renderer, &mut board, &mut shell);
            (shell.is_event_captured(), shell.is_layout_invalid())
        });
        self.clipboard = board;
        let (captured, mut stale) = over.unwrap_or_default();
        self.captured = captured;
        if stale {
            self.lay_out();
        }
        let covers = self.over(|mut over, node, renderer| {
            over.mouse_interaction(Layout::new(node), cursor, renderer) != mouse::Interaction::None
        });
        let covers = at.is_some() && covers.unwrap_or_default();
        if covers {
            cursor = mouse::Cursor::Unavailable;
        }
        if !captured {
            let mut shell = Shell::new(&mut messages);
            self.element.as_widget_mut().update(
                &mut self.tree,
                &event,
                Layout::new(&self.node),
                cursor,
                &self.renderer,
                &mut self.clipboard,
                &mut shell,
                &Rectangle::with_size(self.room),
            );
            self.captured = shell.is_event_captured();
            stale |= shell.is_layout_invalid();
        }
        if stale {
            self.lay_out();
            self.over(|_, _, _| ());
        }
        messages
    }

    pub fn press(&mut self, named: key::Named) -> Vec<M> {
        self.press_with(named, Modifiers::empty(), false)
    }

    pub fn press_with(&mut self, named: key::Named, modifiers: Modifiers, repeat: bool) -> Vec<M> {
        self.press_at(named, modifiers, repeat, None)
    }

    /// A key press while the pointer rests at `at`.
    pub fn press_at(
        &mut self,
        named: key::Named,
        modifiers: Modifiers,
        repeat: bool,
        at: Option<Point>,
    ) -> Vec<M> {
        let key = keyboard::Key::Named(named);
        let event = Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat,
        });
        self.send(event, at)
    }

    /// The user now holds these modifier keys, and no other.
    pub fn hold(&mut self, modifiers: Modifiers) {
        let event = keyboard::Event::ModifiersChanged(modifiers);
        self.send(Event::Keyboard(event), None);
    }

    /// Presses and lets go of the left button, then draws a frame.
    pub fn click(&mut self, at: Point) -> Vec<M> {
        let button = mouse::Button::Left;
        let mut got = self.send(Event::Mouse(mouse::Event::ButtonPressed(button)), Some(at));
        got.extend(self.send(Event::Mouse(mouse::Event::ButtonReleased(button)), Some(at)));
        self.redraw();
        got
    }

    pub fn tap(&mut self, position: Point) -> Vec<M> {
        let id = touch::Finger(0);
        let down = Event::Touch(touch::Event::FingerPressed { id, position });
        let up = Event::Touch(touch::Event::FingerLifted { id, position });
        let mut got = self.send(down, Some(position));
        got.extend(self.send(up, Some(position)));
        got
    }

    pub fn wheel(&mut self, at: Point, y: f32) {
        let delta = mouse::ScrollDelta::Pixels { x: 0.0, y };
        self.send(
            Event::Mouse(mouse::Event::WheelScrolled { delta }),
            Some(at),
        );
        self.redraw();
    }

    /// Runs an operation as iced's runtime does, with those it chains.
    pub fn operate<T: 'static>(&mut self, operation: impl Operation<T> + 'static) -> Option<T> {
        let mut next: Box<dyn Operation<T>> = Box::new(operation);
        loop {
            self.element.as_widget_mut().operate(
                &mut self.tree,
                Layout::new(&self.node),
                &self.renderer,
                &mut operation::black_box(next.as_mut()),
            );
            match next.finish() {
                Outcome::None => return None,
                Outcome::Some(value) => return Some(value),
                Outcome::Chain(chained) => next = chained,
            }
        }
    }

    pub fn tab(&mut self) {
        self.operate(focusable::focus_next::<()>());
    }

    pub fn shift_tab(&mut self) {
        self.operate(focusable::focus_previous::<()>());
    }

    /// The focused stop, and how many stops there are.
    pub fn stops(&mut self) -> (Option<usize>, usize) {
        let count = self.operate(focusable::count()).expect("a count");
        (count.focused, count.total)
    }

    pub fn seen(&mut self) -> Seen {
        self.operate(Look::default()).expect("a look at the page")
    }

    pub fn has_overlay(&mut self) -> bool {
        self.element
            .as_widget_mut()
            .overlay(
                &mut self.tree,
                Layout::new(&self.node),
                &self.renderer,
                &Rectangle::with_size(self.room),
                Vector::ZERO,
            )
            .is_some()
    }

    pub fn draw(&mut self, ground: iced::Color, at: Option<Point>) -> Shot {
        self.draw_scaled(1.0, ground, at)
    }

    /// The picture in a window with this scale factor. [`Shot::at`] then takes
    /// pixels, not points.
    pub fn draw_scaled(&mut self, scale: f32, ground: iced::Color, at: Option<Point>) -> Shot {
        let now = std::time::Instant::now();
        self.send(Event::Window(window::Event::RedrawRequested(now)), at);
        // Drop what the last picture drew.
        self.renderer.reset(Rectangle::with_size(self.room));
        self.element.as_widget().draw(
            &self.tree,
            &mut self.renderer,
            &iced::Theme::Dark,
            &renderer::Style {
                text_color: iced::Color::WHITE,
            },
            Layout::new(&self.node),
            at.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available),
            &Rectangle::with_size(self.room),
        );
        self.over(|mut over, node, renderer| {
            over.draw(
                renderer,
                &iced::Theme::Dark,
                &renderer::Style {
                    text_color: iced::Color::WHITE,
                },
                Layout::new(node),
                at.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available),
            );
        });
        let pixels = |length: f32| (length * scale).round() as u32;
        let size = Size::new(pixels(self.room.width), pixels(self.room.height));
        Shot {
            width: size.width as usize,
            pixels: self.renderer.screenshot(size, scale, ground),
        }
    }
}

/// A picture, four bytes a pixel.
pub(crate) struct Shot {
    pub width: usize,
    pub pixels: Vec<u8>,
}

impl Shot {
    pub fn at(&self, p: Point) -> [u8; 4] {
        let i = (p.y as usize * self.width + p.x as usize) * 4;
        self.pixels[i..i + 4].try_into().expect("four channels")
    }
}

/// What a page holds, in layout order. The bounds do not count scrolling.
#[derive(Debug, Clone, Default)]
pub(crate) struct Seen {
    pub stops: Vec<Rectangle>,
    pub texts: Vec<(String, Rectangle)>,
    /// The bounds of each scrolling part, and how far it is scrolled.
    pub scrolls: Vec<(Rectangle, f32)>,
}

#[derive(Default)]
struct Look(Seen);

impl Operation<Seen> for Look {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Seen>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        _content: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.0.scrolls.push((bounds, translation.y));
    }

    fn focusable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        _state: &mut dyn operation::Focusable,
    ) {
        self.0.stops.push(bounds);
    }

    fn text(&mut self, _id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.0.texts.push((text.to_owned(), bounds));
    }

    fn finish(&self) -> Outcome<Seen> {
        Outcome::Some(self.0.clone())
    }
}
