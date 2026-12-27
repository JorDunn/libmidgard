//! Drives a widget in a test as iced's runtime does, over the software
//! renderer and with no window.

use iced::advanced::renderer::Headless;
use iced::advanced::widget::operation::{self, focusable, Operation, Outcome, Scrollable};
use iced::advanced::widget::{Id, Tree};
use iced::advanced::{clipboard, layout, mouse, renderer, Layout, Renderer as _, Shell};
use iced::keyboard::{self, key, Modifiers};
use iced::{touch, window, Element, Event, Point, Rectangle, Size, Vector};
use midgard_theme::Theme;

/// `t` with iced's embedded face, so widths do not depend on the machine.
pub(super) fn embedded_face(t: &Theme) -> Theme {
    let mut t = t.clone();
    t.typography.families.ui = "Fira Sans".to_owned();
    t.typography.families.display = "Fira Sans".to_owned();
    t
}

pub(super) struct App<M: 'static> {
    pub element: Element<'static, M>,
    pub tree: Tree,
    pub node: layout::Node,
    pub room: Size,
    renderer: iced::Renderer,
    pub captured: bool,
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
        self.element = element.into();
        self.tree.diff(self.element.as_widget());
        self.lay_out();
        self.redraw();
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

    pub fn send(&mut self, event: Event, at: Option<Point>) -> Vec<M> {
        let mut messages = Vec::new();
        let mut shell = Shell::new(&mut messages);
        self.element.as_widget_mut().update(
            &mut self.tree,
            &event,
            Layout::new(&self.node),
            at.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available),
            &self.renderer,
            &mut clipboard::Null,
            &mut shell,
            &Rectangle::with_size(self.room),
        );
        self.captured = shell.is_event_captured();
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
        let size = Size::new(self.room.width as u32, self.room.height as u32);
        Shot {
            width: size.width as usize,
            pixels: self.renderer.screenshot(size, 1.0, ground),
        }
    }
}

/// A picture, four bytes a pixel.
pub(super) struct Shot {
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
pub(super) struct Seen {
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
