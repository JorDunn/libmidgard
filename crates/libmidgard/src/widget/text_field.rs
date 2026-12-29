//! A field for a line of text in a form: [`text_field`] and
//! [`text_field_disabled`], with [`password_field`] for a password and
//! [`mono_field`] for an address or a path.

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
/// For a field that cannot be changed, use [`text_field_disabled`]. For a
/// password use [`password_field`], and for an address or a path
/// [`mono_field`].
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
    let input = input(t, cx, TypeRole::Body, placeholder, value);
    enabled(t, input, on_input, on_submit, id)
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
    disabled(t, input(t, cx, TypeRole::Body, placeholder, value))
}

/// A [`text_field`] for a password: each character shows as a dot.
///
/// The arguments, the size and the keys are those of [`text_field`], but the
/// text cannot be copied or cut, and Ctrl with an arrow key moves to the end
/// of the field, not by words. Paste works.
///
/// **What the app must do.** The field only hides the text on screen. The app
/// holds it as a plain `String`, and every change sends all of it in the
/// message of `on_input`:
///
/// - Do not print or log it. A message type that derives `Debug` prints the
///   password with it, so keep it in a type of your own whose `Debug` leaves
///   the text out. iced's debugging tools can show messages too.
/// - Clear it when you no longer need it. Nothing here wipes it from memory,
///   and iced keeps copies of its own.
/// - A password that the user pastes is still on the clipboard.
///
/// ```no_run
/// use iced::widget::Id;
/// use midgard::{widget, Chrome, Theme};
///
/// #[derive(Clone)]
/// struct Password(String);
///
/// impl std::fmt::Debug for Password {
///     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
///         f.write_str("Password(hidden)")
///     }
/// }
///
/// #[derive(Debug, Clone)]
/// enum Message {
///     Password(Password),
///     Connect,
/// }
///
/// let t = Theme::default();
/// let held = Password(String::new());
/// let _password = widget::password_field(
///     &t,
///     Chrome::Window,
///     "Password",
///     &held.0,
///     |text| Message::Password(Password(text)),
///     Some(Message::Connect),
///     Id::new("password"),
/// );
/// ```
pub fn password_field<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    placeholder: &str,
    value: &str,
    on_input: impl Fn(String) -> M + 'a,
    on_submit: Option<M>,
    id: Id,
) -> Element<'a, M> {
    let input = input(t, cx, TypeRole::Body, placeholder, value).secure(true);
    enabled(t, input, on_input, on_submit, id)
}

/// The disabled [`password_field`]: a [`text_field_disabled`] that shows each
/// character as a dot.
pub fn password_field_disabled<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    placeholder: &str,
    value: &str,
) -> Element<'a, M> {
    disabled(
        t,
        input(t, cx, TypeRole::Body, placeholder, value).secure(true),
    )
}

/// A [`text_field`] for text that is read character by character, such as an
/// address or a path: the text and the placeholder are in the `code` type
/// role, which is in the theme's `mono` family.
///
/// The arguments, the size and the keys are those of [`text_field`].
pub fn mono_field<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    placeholder: &str,
    value: &str,
    on_input: impl Fn(String) -> M + 'a,
    on_submit: Option<M>,
    id: Id,
) -> Element<'a, M> {
    let input = input(t, cx, TypeRole::Code, placeholder, value);
    enabled(t, input, on_input, on_submit, id)
}

/// The disabled [`mono_field`]: a [`text_field_disabled`] in the `code` type
/// role.
pub fn mono_field_disabled<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    placeholder: &str,
    value: &str,
) -> Element<'a, M> {
    disabled(t, input(t, cx, TypeRole::Code, placeholder, value))
}

/// `input` as a field that can be changed.
fn enabled<'a, M: Clone + 'a>(
    t: &Theme,
    input: TextInput<'a, M>,
    on_input: impl Fn(String) -> M + 'a,
    on_submit: Option<M>,
    id: Id,
) -> Element<'a, M> {
    let input = input.id(id).on_input(on_input).on_submit_maybe(on_submit);
    with_room(t, input)
}

/// `input` as a field that cannot be changed.
fn disabled<'a, M: Clone + 'a>(t: &Theme, input: TextInput<'a, M>) -> Element<'a, M> {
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
    role: TypeRole,
    placeholder: &str,
    value: &str,
) -> TextInput<'a, M> {
    let size = t.typography.role(role).size;
    let line_height = LineHeight::default();
    // iced's field has no height of its own.
    let vertical = (t.sizes.field_height - line_height.to_absolute(size.into()).0) / 2.0;
    text_input(placeholder, value)
        .font(font(t, role))
        .size(size)
        .line_height(line_height)
        .padding(Padding::from([vertical, PADDINGS.pill_button[1]]))
        .style(style::text_input::rest(t, cx))
}
