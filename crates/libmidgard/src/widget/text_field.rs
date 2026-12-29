//! A field for a line of text in a form: [`text_field`] and
//! [`text_field_disabled`].

#[cfg(test)]
mod tests;

use iced::widget::text::LineHeight;
use iced::widget::{container, text_input, Id, TextInput};
use iced::{Element, Padding};
use midgard_theme::{Chrome, Theme, TypeRole, PADDINGS};

use super::focus::ring_reach;
use super::still::Still;
use crate::convert::font;
use crate::style;

/// A field for one line of text in a form, such as a name on a settings page.
///
/// `value` is the text that the app has now. `on_input` gets the whole new
/// text after each change: the app keeps it, and answers with a view that has
/// the new `value`. `on_submit` is the message for Enter; with `None`, Enter
/// is left to the app. `id` is for `iced::widget::operation::focus`, and no
/// two fields of a window can have the same one.
///
/// The field has the look of
/// [`style::text_input::rest`](crate::style::text_input::rest), with text in
/// the `body` role, and is `sizes.field_height` tall. Keyboard focus draws its
/// ring.
///
/// **Size.** It fills the width; put it in a container for another width.
/// Round the field it keeps the room that a
/// [`focus_stop`](super::focus_stop) keeps, so it takes the same place as a
/// [`pick_list`](super::pick_list): their edges and heights line up. Do not
/// wrap it in a `focus_stop` or in [`stop_room`](super::stop_room).
///
/// The field takes the focus itself. The Tab key is up to the app.
///
/// For a field that cannot be changed, use [`text_field_disabled`].
///
/// ```no_run
/// use iced::widget::Id;
/// use midgard::{widget, Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     Name(String),
///     Save,
/// }
///
/// let t = Theme::default();
/// let _name = widget::text_field(
///     &t,
///     Chrome::Window,
///     "Name of the theme",
///     "Dusk",
///     Message::Name,
///     Some(Message::Save),
///     Id::new("theme-name"),
/// );
/// ```
pub fn text_field<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    placeholder: &str,
    value: &str,
    on_input: impl Fn(String) -> M + 'a,
    on_submit: Option<M>,
    id: Id,
) -> Element<'a, M> {
    let input = input(t, cx, placeholder, value)
        .id(id)
        .on_input(on_input)
        .on_submit_maybe(on_submit);
    with_room(t, input)
}

/// The disabled [`text_field`]: the value, or the placeholder, in
/// `text.disabled`, at the same size.
///
/// It takes no key or focus, so the Tab key passes it, and its text cannot be
/// selected or copied. A value that does not fit shows its start.
///
/// The pointer keeps its arrow over it. A click or a tap on it stops there, so
/// in a `stack!` it does not reach the layer under it, and a finger drag that
/// starts on it does not scroll, as with an enabled field. The wheel and the
/// pointer's moves go on: in a `stack!` the layer under it gets them.
pub fn text_field_disabled<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    placeholder: &str,
    value: &str,
) -> Element<'a, M> {
    let input = input(t, cx, placeholder, value);
    with_room(t, Element::new(Still(input.into())))
}

/// Puts round the field the room that a
/// [`focus_stop`](super::focus_stop) keeps round a control of its height, so
/// that the field takes the place that a pick list does.
fn with_room<'a, M: 'a>(t: &Theme, field: impl Into<Element<'a, M>>) -> Element<'a, M> {
    let side = ring_reach(t);
    // A stop is at least this tall, with the control in the middle.
    let end = side + (t.sizes.hit_target_bar - t.sizes.field_height).max(0.0) / 2.0;
    container(field).padding(Padding::from([end, side])).into()
}

/// iced's field with the size and look of a form field, and no messages.
fn input<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    placeholder: &str,
    value: &str,
) -> TextInput<'a, M> {
    let size = t.typography.role(TypeRole::Body).size;
    let line_height = LineHeight::default();
    // iced's field has no height of its own.
    let vertical = (t.sizes.field_height - line_height.to_absolute(size.into()).0) / 2.0;
    text_input(placeholder, value)
        .font(font(t, TypeRole::Body))
        .size(size)
        .line_height(line_height)
        .padding(Padding::from([vertical, PADDINGS.pill_button[1]]))
        .style(style::text_input::rest(t, cx))
}
