//! Bundled widgets: constructors that pair an iced widget with its Midgard
//! style *and* the size token the style implies, so consumers can't get one
//! half right and the other wrong.
//!
//! The style helpers in [`crate::style`] deliberately stop at styling —
//! but a hairline's thickness is a *size argument* to `rule::horizontal`/
//! `rule::vertical`, not part of `rule::Style`, so a style helper alone
//! can't guarantee a 1 px rule. [`hairline`] and [`vertical_hairline`]
//! close that gap by constructing the `Rule` themselves — and the rest of
//! this module extends the same principle to the composite shapes every
//! consumer was assembling by hand (a pill button is a style *plus* a
//! height token *plus* a padding token *plus* a centering container).
//!
//! Beyond pairing tokens with styles, these constructors absorb the three
//! iced 0.14 workarounds the consumers had each re-documented inline:
//!
//! 1. **Buttons don't center their content.** `iced_core::layout::padded`
//!    places a button's content flush at the padding's top-left corner and
//!    never aligns it — a shrink-height label inside a fixed-height button
//!    floats to the top. The fix is always the same sandwich, promoted here
//!    as [`centered`] (saola-panel `popovers/mod.rs` wrote it once and used
//!    it seven times; saola-capture and saola-files each carried inline
//!    copies of the same comment).
//! 2. **Hover paint order.** iced paints a container's background first and
//!    its content on top — so a hover fill can only be *seen* if the
//!    hover-carrying button sits **inside** the ink-drawing container, never
//!    the other way around. [`hover_pill`] owns that layering (saola-panel
//!    `main.rs`'s island pill, with a 16-line teaching comment and an
//!    acknowledged copy at its `claude_island_pill`).
//! 3. **An `Svg` icon's tint is fixed at build time** — the icon's style
//!    closure never sees the surrounding button's `Status`, so hover/disabled
//!    tints cannot ride the button style. Constructors that place an icon
//!    ([`icon_button`], [`menu_row`]) therefore take the tint from the
//!    caller, who knows the app state (saola-files `header.rs::nav_button`
//!    and `sidebar.rs::row_button` document the constraint; [`role`] picks
//!    the tint for the common cases).
//!
//! Text roles (pre-sized, pre-fonted, pre-colored `Text` constructors) live
//! in the [`text`] submodule.

mod agent;
mod at_least;
mod banner;
mod clearable;
mod color_picker;
mod cursor_ring;
mod directory;
mod directory_view;
mod disclosure_row;
mod focus;
mod font_picker;
#[cfg(test)]
mod footer_tests;
mod panel;
mod path_bar;
mod pick_list;
mod picker;
mod places;
mod places_sidebar;
mod settings_row;
mod shown_name;
mod sidebar_list;
mod split_view;
mod still;
mod tab_bar;
#[cfg(test)]
pub(crate) mod testing;
pub mod text;
mod text_field;
mod thumbnail;

pub use crate::style::container::BannerStatus;
pub use agent::{agent_badge, agent_tile};
pub use banner::{banner, Banner};
pub use color_picker::color_picker;
pub use cursor_ring::{row_cursor_ring, tile_cursor_ring};
pub use directory::{
    Directory, DirectoryAction, DirectoryEntry, DirectoryEvent, EntryKind, SelectionMode, Sort,
    SortKey,
};
pub use directory_view::{directory_grid, directory_list, DirectoryView};
pub(crate) use disclosure_row::build as disclosure_row_with;
pub use disclosure_row::{disclosure_row, Disclosure, DisclosureRow};
pub(crate) use focus::button_stop;
pub use focus::{focus_stop, keep_focus_in_view, show_in_view, stop_room};
pub use font_picker::font_picker;
pub use panel::{panel, Dock, PanelSpec};
pub use path_bar::path_bar;
pub use pick_list::pick_list;
pub use places::{places, read_places, Place, PlaceKind};
pub use places_sidebar::{places_sidebar, PlacesRow};
pub use settings_row::{
    settings_group, settings_group_with, settings_row, SettingsGroup, SettingsRow,
};
pub use sidebar_list::{sidebar_list, SidebarEntry};
pub use split_view::split_view;
pub use tab_bar::{tab_bar, TabSpec};
pub use text_field::{
    mono_field, mono_field_disabled, password_field, password_field_disabled, text_field,
    text_field_disabled,
};
pub use thumbnail::{thumbnail, Thumbnail, ThumbnailError, ThumbnailImage};

use std::borrow::Cow;

use at_least::AtLeast;

use iced::widget::scrollable::{Anchor, Direction, Scrollbar};
use iced::widget::text as text_widget;
use iced::widget::text::{IntoFragment, Wrapping};
use iced::widget::{
    button, column, container, progress_bar, row, rule, scrollable, stack, text_input, Column,
    Container, ProgressBar, Row, Rule, Space,
};
use iced::{Center, Element, Fill};
use midgard_theme::schema::Case;
use midgard_theme::Chrome;
use midgard_theme::{Theme, TypeRole, PADDINGS};

use crate::convert::{font, ui_font, ui_font_regular, ColorExt};
use crate::icon::{icon, Icon};
use crate::overflow::{truncate, unit_budget};
use crate::style;

// ---------------------------------------------------------------------------
// Rules
// ---------------------------------------------------------------------------

/// A horizontal hairline rule: `stroke.hairline` thick, in the ground's
/// `rule.hairline` role ([`style::rule::rest`]). It fills the available
/// width, like any horizontal `Rule`.
///
/// ```no_run
/// use midgard::{widget, Chrome, Theme};
///
/// let t = Theme::default();
/// let divider: iced::widget::Rule<'_> = widget::hairline(&t, Chrome::Window);
/// ```
pub fn hairline<'a>(t: &Theme, cx: Chrome) -> Rule<'a> {
    rule::horizontal(t.geometry.stroke.hairline).style(style::rule::rest(t, cx))
}

/// The vertical counterpart of [`hairline`]: `stroke.hairline` wide,
/// filling the available height. iced names the two orientations as
/// separate constructors (`rule::horizontal` / `rule::vertical`), so this
/// crate does too.
pub fn vertical_hairline<'a>(t: &Theme, cx: Chrome) -> Rule<'a> {
    rule::vertical(t.geometry.stroke.hairline).style(style::rule::rest(t, cx))
}

/// A [`hairline`] wrapped in `sizes.popover_separator_gap` of vertical
/// padding — the divider row a menu or popover puts between sections.
/// Full width.
///
/// Promoted from saola-panel, where `tray_menu::separator` and
/// `claude_usage::separator` were byte-identical (both reserving
/// `island_gap / 2` around the rule — the flagged gap that became the
/// `popover_separator_gap` token).
pub fn separator<'a, M: 'a>(t: &Theme, cx: Chrome) -> Element<'a, M> {
    container(hairline(t, cx))
        .padding(iced::padding::vertical(t.sizes.popover_separator_gap))
        .width(Fill)
        .into()
}

// ---------------------------------------------------------------------------
// Progress
// ---------------------------------------------------------------------------

/// The determinate progress rule at the canonical `sizes.progress_girth`
/// thickness: fills the available width, styled [`style::progress::bar`].
/// Exists so a consumer never hand-picks a girth for an ordinary
/// `progress_bar` the way [`hairline`] exists so nobody hand-picks a
/// hairline's thickness.
///
/// `value` is already-normalized `0.0..=1.0` progress — matching
/// [`crate::motion::life_fraction`]'s convention — rather than
/// `progress_bar`'s own doc example range of `0.0..=100.0`.
///
/// Pairs with [`crate::indeterminate::indeterminate_rule`], the
/// §7 indeterminate sibling wired to the same `sizes.progress_girth` token,
/// so a boot menu can swap between the determinate and indeterminate rule
/// without either one picking a different height.
///
/// ```no_run
/// use midgard::{widget, Chrome, Theme};
///
/// let t = Theme::default();
/// let _rule: iced::widget::ProgressBar<'_> = widget::progress_rule(&t, Chrome::Window, 0.4);
/// ```
pub fn progress_rule<'a>(t: &Theme, cx: Chrome, value: f32) -> ProgressBar<'a> {
    progress_bar(0.0..=1.0, value)
        .length(Fill)
        .girth(t.sizes.progress_girth)
        .style(style::progress::bar(t, cx))
}

/// Clamp a used-capacity fraction to `0.0..=1.0`; `NaN` reads as empty.
fn clamp_fraction(used_fraction: f32) -> f32 {
    if used_fraction.is_nan() {
        0.0
    } else {
        used_fraction.clamp(0.0, 1.0)
    }
}

/// A static capacity meter (disk usage, quota): the [`progress_rule`] shape
/// at `sizes.progress_girth`, but with a **neutral** fill
/// ([`style::progress::meter`]) — `active` means on or live, and "how full"
/// is not a live state (style guide §8). Not animated.
///
/// `used_fraction` is clamped to `0.0..=1.0`; `NaN` renders empty. The bar
/// fills the available width, so give it a fixed-width container when it
/// sits in a [`status_bar`] slot: `sizes.meter_width` wide.
///
/// ```no_run
/// use midgard::{widget, Chrome, Theme};
///
/// let t = Theme::default();
/// let meter = widget::capacity_meter(&t, Chrome::Window, 0.62);
/// let _in_status_bar: iced::widget::Container<'_, ()> =
///     iced::widget::container(meter).width(t.sizes.meter_width);
/// ```
pub fn capacity_meter<'a>(t: &Theme, cx: Chrome, used_fraction: f32) -> ProgressBar<'a> {
    progress_bar(0.0..=1.0, clamp_fraction(used_fraction))
        .length(Fill)
        .girth(t.sizes.progress_girth)
        .style(style::progress::meter(t, cx))
}

/// A notification card's bottom-edge life rule: an iced `progress_bar` at
/// `value` (`0.0..=1.0`, from [`crate::motion::life_fraction`]), styled by
/// [`style::notification::life_rule`] at `sizes.life_rule`.
///
/// The rule runs along the straight part of the card's bottom edge: it is
/// inset from each side by `radius.card`, so that neither the bar nor its
/// track shows outside a rounded corner. A square card has no inset. iced
/// clips only to rectangles, so clipping the card does not do this.
///
/// Make it the last child of a
/// [`style::container::notification_card`] that has no padding. As there,
/// the urgent card gets no rule.
///
/// ```no_run
/// use midgard::{motion, style, widget, Chrome, Theme};
/// use std::time::Duration;
///
/// let t = Theme::default();
/// let life = motion::life_fraction(&t, Duration::from_millis(400));
/// let _card: iced::Element<'_, ()> = iced::widget::container(iced::widget::column![
///     "Screenshot saved",
///     widget::life_rule(&t, Chrome::Shell, life, 1.0),
/// ])
/// .style(style::container::notification_card(&t, Chrome::Shell, 1.0))
/// .width(t.sizes.notification_card_width)
/// .into();
/// ```
pub fn life_rule<'a, M: 'a>(t: &Theme, cx: Chrome, value: f32, alpha: f32) -> Element<'a, M> {
    let rule = iced::widget::progress_bar(0.0..=1.0, value)
        .length(Fill)
        .girth(t.sizes.life_rule)
        .style(style::notification::life_rule(t, cx, alpha));
    container(rule)
        .padding([0.0, t.geometry.radius.card])
        .into()
}

// ---------------------------------------------------------------------------
// Centering & envelopes
// ---------------------------------------------------------------------------

/// Vertically center a widget inside a fixed-height parent — the antidote
/// to iced 0.14 workaround #1 (see the module docs): a `button` lays its
/// content out at the padding origin and never aligns it, so a
/// shrink-height child of any fixed-height button needs this sandwich or it
/// pins to the top edge.
///
/// Width is deliberately left alone: a `Container` adopts its content's
/// width hint, so a `Fill`-wide row still fills and a bare label still
/// shrinks; callers who also want horizontal centering chain
/// `.width(Fill).align_x(Center)` themselves. (Verbatim from saola-panel
/// `popovers/mod.rs::centered`, used seven-plus times there and copied
/// inline by saola-capture and saola-files.)
pub fn centered<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Container<'a, M> {
    container(content).height(Fill).align_y(Center)
}

/// The list-row envelope: a `sizes.list_row`-tall container that vertically
/// centers its content — the shape every fixed-rhythm row in a popover or
/// sidebar sits in. Returned as a `Container` so callers can keep chaining
/// (`.width(Fill)`, padding).
///
/// Named `list_row_container` (not `list_row`) to stay clear of
/// [`style::button::list_row`], which styles the *interactive* row this
/// envelope often wraps. Takes no `Chrome`: the envelope is pure geometry —
/// height and centering — and paints nothing surface-dependent.
pub fn list_row_container<'a, M: 'a>(
    t: &Theme,
    content: impl Into<Element<'a, M>>,
) -> Container<'a, M> {
    container(content).height(t.sizes.list_row).align_y(Center)
}

/// The bar-row envelope: the `sizes.hit_target_bar`-tall twin of
/// [`list_row_container`], for a band that is a control row rather than a
/// list row — the notification centre's header row (style guide §8), or any
/// title band that sits above a list.
/// Two pixels taller than a list row, on purpose. Pure geometry, like its
/// twin: no `Chrome`, paints nothing.
pub fn bar_row_container<'a, M: 'a>(
    t: &Theme,
    content: impl Into<Element<'a, M>>,
) -> Container<'a, M> {
    container(content)
        .height(t.sizes.hit_target_bar)
        .align_y(Center)
}

/// A quiet single-line placeholder holding a [`list_row_container`] slot —
/// the "backend absent" line that keeps a popover's fixed layout when a
/// section has nothing to say. `sizes.bar`-sized text in the `secondary`
/// role.
///
/// Promoted from saola-panel, where `quick_settings::quiet_row` and
/// `claude_usage::quiet_line` were the same function written twice.
pub fn quiet_row<'a, M: 'a>(t: &Theme, cx: Chrome, label: &'a str) -> Element<'a, M> {
    list_row_container(
        t,
        text_widget(label)
            .size(t.typography.role(TypeRole::Bar).size)
            .font(ui_font_regular(t))
            .color(t.ground(cx).text.secondary.into_iced()),
    )
    .into()
}

/// A full-bleed centered "nothing here" message: `sizes.secondary`-sized
/// regular text in the `tertiary` role, centered both ways in all the
/// space the parent gives it.
///
/// `message` is a `&str`, a `String` or a `Cow<str>`, so an app can build it
/// when it draws:
///
/// ```no_run
/// use midgard::{widget, Chrome, Theme};
///
/// let t = Theme::default();
/// let search = "tax";
/// let _none: iced::Element<'_, ()> =
///     widget::empty_state(&t, Chrome::Window, format!("Nothing matches {search}"));
/// ```
///
/// Promoted from saola-files, where `dirview::list`, `dirview::grid`, and
/// `trashview` carried three byte-identical copies.
pub fn empty_state<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    message: impl IntoFragment<'a>,
) -> Element<'a, M> {
    container(
        text_widget(message)
            .size(t.typography.role(TypeRole::Secondary).size)
            .font(ui_font_regular(t))
            .color(t.ground(cx).text.tertiary.into_iced()),
    )
    .width(Fill)
    .height(Fill)
    .align_x(Center)
    .align_y(Center)
    .into()
}

/// [`empty_state`]'s tertiary "nothing here" text, laid out as a fixed-height
/// row instead of a Fill×Fill centered box: [`quiet_row`]'s row mechanics
/// (through [`list_row_container`], `sizes.list_row` height, width `Fill`,
/// text vertically centered, no added left padding — `quiet_row` itself adds
/// none) carrying `empty_state`'s text treatment.
///
/// Exists for layer-shell surfaces that declare their height before layout
/// and so cannot give `empty_state` the Fill×Fill space it needs to center
/// in — a notification centre or popover list with nothing to show still has
/// to report one fixed-height row, not stretch to claim the whole surface.
pub fn empty_state_row<'a, M: 'a>(t: &Theme, cx: Chrome, message: &'a str) -> Element<'a, M> {
    list_row_container(
        t,
        text_widget(message)
            .size(t.typography.role(TypeRole::Secondary).size)
            .font(ui_font_regular(t))
            .color(t.ground(cx).text.tertiary.into_iced()),
    )
    .width(Fill)
    .into()
}

/// A section heading for a sidebar or settings group: the `label` type role
/// in `text.tertiary` ([`text::label`]), padded `sizes.pill_gap` all round
/// so it holds its own band in a list.
///
/// Honours the theme's `motifs.label_case` (spec section 3.6): Classic
/// upper-cases the label, as v1's callers did by hand; Index leaves it as
/// written. iced has no letter-spacing, so the role's tracking is not
/// rendered.
pub fn section_label<'a, M: 'a>(t: &Theme, cx: Chrome, label: &'a str) -> Element<'a, M> {
    let gap = t.sizes.pill_gap;
    container(text::label(t, cx, section_label_text(t, label)))
        .padding([gap, gap])
        .into()
}

/// The label as [`section_label`] shows it, after `motifs.label_case`.
fn section_label_text<'a>(t: &Theme, label: &'a str) -> Cow<'a, str> {
    match t.motifs.label_case {
        Case::Upper => std::borrow::Cow::Owned(label.to_uppercase()),
        Case::None => std::borrow::Cow::Borrowed(label),
    }
}

/// A section heading inside a window: the `section` type role in
/// `text.primary`, led by the theme's `motifs.section_mark` in
/// `text.tertiary` when there is one (spec section 3.6). With `Some(2)` and
/// the title "Display", Index (mark `"§"`) renders "§2 Display" and Classic
/// (no mark) renders "Display". Without a number the mark stands alone
/// before the title ("§ Display"). The title is shown as written. A title that
/// is wider than its room wraps, also inside a long word, and the mark stays
/// with its first line.
pub fn section_heading<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    number: Option<u32>,
    title: &'a str,
) -> Element<'a, M> {
    heading(t, cx, number, title.into())
}

/// [`section_heading`] with a title that it may own.
fn heading<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    number: Option<u32>,
    title: Cow<'a, str>,
) -> Element<'a, M> {
    let title = text::role(t, cx, TypeRole::Section, text::TextTier::Primary, title)
        .wrapping(Wrapping::WordOrGlyph);
    match section_mark_text(t, number) {
        None => title.into(),
        Some(mark) => row![
            text::role(t, cx, TypeRole::Section, text::TextTier::Tertiary, mark),
            title
        ]
        .spacing(t.sizes.pill_gap)
        .into(),
    }
}

/// The mark [`section_heading`] shows: `motifs.section_mark` followed by the
/// number, or `None` when the theme has no mark (the number is part of the
/// mark, so it goes with it).
fn section_mark_text(t: &Theme, number: Option<u32>) -> Option<String> {
    let mark = &t.motifs.section_mark;
    if mark.is_empty() {
        return None;
    }
    Some(match number {
        Some(n) => format!("{mark}{n}"),
        None => mark.clone(),
    })
}

/// Wraps a focusable control so the keyboard-focus ring sits outside it
/// (spec risk R1: iced 0.14 has no outset border). The frame reserves
/// `stroke.ring_offset + stroke.ring` of space round `content` whether or
/// not `focused` is set, so focus never shifts the layout. When
/// `stroke.ring_offset` is not positive (Classic) the ring is inset and the
/// control's own style draws it; the frame then adds nothing.
///
/// [`bare_icon_item`] draws its own ring in every theme; do not wrap it.
pub fn focus_frame<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    focused: bool,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    container(content)
        .padding(style::container::focus_frame_padding(t))
        .style(style::container::focus_frame(t, cx, focused))
        .into()
}

/// The footer band a window docks its transient chrome into (a progress
/// strip, an undo toast): a [`style::container::card`] at least
/// `sizes.ops_strip` tall, full width, `popover_padding / 2` horizontal
/// padding, content vertically centered.
///
/// **Height.** Content up to `ops_strip` tall leaves the strip at that height,
/// with no vertical padding. Taller content, such as three lines of text, makes
/// the strip taller, with the vertical padding of `PADDINGS.strip` round it.
/// Content that fills the height (`height(Fill)`, or a row that holds such a
/// widget) gets `ops_strip`, and does not make the strip taller.
///
/// Promoted from saola-files, where `dialogs::progress` and
/// `dialogs::undo_toast` built identical strips and documented that the two
/// "occupy the identical footer band and must read as one continuous piece
/// of chrome when one replaces the other".
///
/// `cx` picks the card's ground; build the content for the same `cx`
/// ([`style::container::card`] is the `surface.raised` of that ground,
/// so the ground's text roles read on it).
///
/// ```ignore
/// widget::footer_strip(&t, cx, widget::text::secondary(&t, cx, "Moving 3 items…"))
/// ```
pub fn footer_strip<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let content = Element::new(AtLeast {
        content: content.into(),
        height: t.sizes.ops_strip,
        gap: PADDINGS.strip[0],
    });
    container(content)
        .style(style::container::card(t, cx))
        .width(Fill)
        .padding([0.0, t.sizes.popover_padding / 2.0])
        .into()
}

/// What one slot of a [`status_bar`] holds: plain text or an element.
///
/// A string turns into [`StatusSlot::Text`] and an [`Element`] into
/// [`StatusSlot::Element`], so both can be passed to [`status_bar`] as they
/// are. A widget has to become an `Element` first, with `Element::from`.
pub enum StatusSlot<'a, M> {
    /// Status text, set like [`text::meta`]: metadata size, tertiary role. It
    /// stays on one line (a line break shows as a space), and what does not
    /// fit ends in `…`.
    Text(Cow<'a, str>),
    /// Any element, placed as it is. The bar does not shorten text inside it.
    Element(Element<'a, M>),
}

impl<'a, M> From<&'a str> for StatusSlot<'a, M> {
    fn from(text: &'a str) -> Self {
        Self::Text(text.into())
    }
}

impl<M> From<String> for StatusSlot<'_, M> {
    fn from(text: String) -> Self {
        Self::Text(text.into())
    }
}

impl<'a, M> From<Cow<'a, str>> for StatusSlot<'a, M> {
    fn from(text: Cow<'a, str>) -> Self {
        Self::Text(text)
    }
}

impl<'a, M> From<Element<'a, M>> for StatusSlot<'a, M> {
    fn from(element: Element<'a, M>) -> Self {
        Self::Element(element)
    }
}

impl<'a, M: 'a> StatusSlot<'a, M> {
    fn into_element(self, t: &Theme, cx: Chrome) -> Element<'a, M> {
        let text = match self {
            Self::Text(text) => text,
            Self::Element(element) => return element,
        };
        let color = t.ground(cx).text.tertiary.into_iced();
        let title = tab_bar::Title {
            content: tab_bar::one_line(text),
            font: font(t, TypeRole::Meta),
            size: t.typography.role(TypeRole::Meta).size,
            min_width: 0.0,
            max_width: f32::INFINITY,
        };
        // `Title` draws in the text color that it inherits.
        container(Element::new(title))
            .style(move |_| container::Style {
                text_color: Some(color),
                ..container::Style::default()
            })
            .into()
    }
}

/// The always-present status band at the bottom of a window (item count,
/// selection size, free space): `start` left-aligned, `end` right-aligned,
/// full width, `sizes.ops_strip` tall in total, with a hairline top edge in
/// the ground's `rule.hairline` role. Ambient chrome: no fill, no card raise, so
/// it must not read as a notification. Each slot holds plain text or an
/// element ([`StatusSlot`]).
///
/// **Too little room.** The end slot is laid out first and keeps its width.
/// The start slot gets what is left, less a `sizes.pill_gap` gap, so the start
/// text gives way first and ends in `…`. The end slot can take all of the band
/// but that gap, and then the start slot gets nothing. End text that needs more
/// ends in `…` too. An end element that needs more is laid out in that width
/// and clipped by the band.
///
/// This holds for plain text and for an end element with a width of its own.
/// An end element that fills, such as a bare [`capacity_meter`] or a `row!`
/// that holds one, shares the band with the start slot instead. Put a meter in
/// a `container` of `sizes.meter_width`.
///
/// A start *element* gets the same leftover width and is clipped to it. A
/// [`text::meta`] element wraps there and is not shortened, so pass the string
/// for text that may be long. For a meter in a slot, see [`capacity_meter`].
///
/// The band paints nothing itself, so there is no visible corner to round.
/// Its style carries the window's inner bottom radius
/// (`radius.window - stroke.window_border`) so a consumer that gives the band
/// a fill gets matching corners. Content stays clear of the corners through
/// the band's horizontal padding (`sizes.popover_padding / 2`, 10 px) plus
/// vertical centering: with Classic tokens (22 px inner radius) the arc
/// only reaches 10 px inside the edge within about 4 px of the bottom, which
/// vertically centered metadata text never gets near. `.clip(true)` is only
/// rectangular overflow clipping, so over-long content can't spill out of the
/// band; it does not follow the rounded corners.
///
/// **Coexisting with [`footer_strip`]:** both occupy the same
/// `sizes.ops_strip` band, so a transient strip *replaces* the status bar
/// while it is showing (swap one for the other in the same slot) rather
/// than stacking above it. Stacking would double the footer height and put
/// a raised card directly on top of ambient chrome.
///
/// ```no_run
/// use midgard::{widget, Chrome, Theme};
///
/// let t = Theme::default();
/// let cx = Chrome::Window;
/// let _bar: iced::Element<'_, ()> =
///     widget::status_bar(&t, cx, "12 items, 3 selected", "48 GB free");
/// ```
pub fn status_bar<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    start: impl Into<StatusSlot<'a, M>>,
    end: impl Into<StatusSlot<'a, M>>,
) -> Element<'a, M> {
    // A `Row` lays out its `Fill` children after the others, so the end slot
    // takes its width first and the start slot gets the rest.
    let start = container(start.into().into_element(t, cx))
        .width(Fill)
        .clip(true);
    // The hairline is part of the total height, so the band proper is one
    // hairline shorter.
    let band = container(
        row![start, end.into().into_element(t, cx)]
            .spacing(t.sizes.pill_gap)
            .align_y(Center)
            .width(Fill),
    )
    .style(style::container::status_bar(t, cx))
    .width(Fill)
    .height(t.sizes.ops_strip - t.geometry.stroke.hairline)
    .padding([0.0, t.sizes.popover_padding / 2.0])
    .align_y(Center)
    // Rectangular overflow clip only (see the docs above).
    .clip(true);
    column![hairline(t, cx), band].width(Fill).into()
}

// ---------------------------------------------------------------------------
// Rectangles ("draw me a shape")
// ---------------------------------------------------------------------------

/// A bare painted rectangle: a `Container` whose only child is a zero-area
/// `Space`, sized explicitly and handed a container style to draw with. A
/// `container` draws its background across its own bounds, so the swatch
/// *is* the container — the `Space` is just the child it needs to have.
///
/// This is the idiom behind every non-text mark in the shell — saola-panel's
/// column dashes (`modules::columns`) and session-status dots
/// (`modules::claude`) both spell it out, and the
/// [`style::container::dash`]/[`style::container::status_dot`] docs teach
/// the trick, which is the tell that it should be a constructor. Takes no
/// `&Theme`: the style closure carries every color, and the dimensions are
/// the caller's token to choose (`sizes.dash_height`, a width from state…).
pub fn swatch<'a, M: 'a>(
    width: f32,
    height: f32,
    style: impl Fn(&iced::Theme) -> container::Style + 'a,
) -> Element<'a, M> {
    container(Space::new())
        .width(width)
        .height(height)
        .style(style)
        .into()
}

/// A square [`swatch`] — the status-dot shape. Pair it with
/// [`style::container::status_dot`] (which supplies `radius.indicator`, so any
/// square swatch it paints is a disc) and `sizes.dash_height`.
pub fn dot<'a, M: 'a>(
    size: f32,
    style: impl Fn(&iced::Theme) -> container::Style + 'a,
) -> Element<'a, M> {
    swatch(size, size, style)
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

/// A text pill button: [`style::button::emphasis`] (`interaction.active` when
/// `emphasized`, the rest recipe for `s`/`c` otherwise) at fixed
/// `sizes.hit_target_bar` height, label centered via [`centered`],
/// horizontal padding from `PADDINGS.pill_button`. Vertical padding is zero
/// — under a fixed height the centering sandwich replaces it (the pattern
/// every consumer copy used: saola-capture `overlay.rs`/`editor.rs`/
/// `app.rs`, saola-files ×8).
///
/// `on_press: None` renders the disabled look and captures nothing — the
/// iced 0.14 rule that a button without `.on_press` reports
/// `Status::Disabled` is a feature here, not a gotcha.
///
/// ```no_run
/// use midgard::{widget, Chrome, Theme};
///
/// let t = Theme::default();
/// let _save: iced::Element<'_, ()> =
///     widget::pill_button(&t, Chrome::Window, "Save", Some(()), true);
/// ```
pub fn pill_button<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    label: &'a str,
    on_press: Option<M>,
    emphasized: bool,
) -> Element<'a, M> {
    pill_button_faded(t, cx, label, on_press, emphasized, 1.0)
}

/// [`pill_button`] at `alpha` opacity: identical geometry, styled with
/// [`style::button::emphasis_faded`] instead of [`style::button::emphasis`].
/// [`pill_button`] is the thin `alpha: 1.0` wrapper over this function.
///
/// The label needs no separate fading here: this constructor never sets a
/// `.color(...)` on the text, so it always takes the button style's
/// `text_color` — which `emphasis_faded` already scales by `alpha` — the
/// same way [`pill_button`]'s label rides `emphasis`'s color today.
///
/// `alpha` is clamped to `0.0..=1.0` (a non-finite value reads as `1.0`) by
/// `emphasis_faded`.
///
/// ```no_run
/// use midgard::{widget, Chrome, Theme};
///
/// let t = Theme::default();
/// let _fading_save: iced::Element<'_, ()> =
///     widget::pill_button_faded(&t, Chrome::Window, "Save", Some(()), true, 0.5);
/// ```
pub fn pill_button_faded<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    label: &'a str,
    on_press: Option<M>,
    emphasized: bool,
    alpha: f32,
) -> Element<'a, M> {
    let content = centered(
        text_widget(label)
            .font(ui_font(t))
            .size(t.typography.role(TypeRole::Body).size),
    );
    button(content)
        .height(t.sizes.hit_target_bar)
        .padding([0.0, PADDINGS.pill_button[1]])
        .style(style::button::emphasis_faded(t, cx, emphasized, alpha))
        .on_press_maybe(on_press)
        .into()
}

/// An icon pill button, optionally with a trailing label: the glyph at
/// `sizes.icon_row` and the label a `sizes.pill_gap` apart, centered inside
/// a quiet [`style::button::bare`] pill at `sizes.hit_target_bar` height.
/// Horizontal padding is `PADDINGS.pill_button` with a label,
/// `PADDINGS.icon_button` without.
///
/// **The caller supplies `tint`** — iced 0.14 workaround #3 (module docs):
/// an `Svg`'s color closure is baked in at build time and never re-evaluated
/// per `button::Status`, so the button style cannot dim or highlight the
/// glyph; only the caller knows whether the icon should read enabled,
/// selected, or disabled (saola-files `header.rs::nav_button` picks
/// `text.disabled` itself when the button has no `on_press`, and
/// [`role`] exists to make that choice a one-liner).
pub fn icon_button<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    kind: Icon,
    label: Option<&'a str>,
    tint: iced::Color,
    on_press: Option<M>,
) -> Element<'a, M> {
    let glyph = icon(t, kind, t.sizes.icon_row, tint);
    let (content, horizontal_padding): (Element<'a, M>, f32) = match label {
        Some(label) => (
            Row::new()
                .push(glyph)
                .push(
                    text_widget(label)
                        .font(ui_font(t))
                        .size(t.typography.role(TypeRole::Body).size),
                )
                .spacing(t.sizes.pill_gap)
                .align_y(Center)
                .into(),
            PADDINGS.pill_button[1],
        ),
        None => (glyph.into(), PADDINGS.icon_button[1]),
    };
    button(centered(content))
        .height(t.sizes.hit_target_bar)
        .padding([0.0, horizontal_padding])
        .style(style::button::bare(t, cx))
        .on_press_maybe(on_press)
        .into()
}

/// The panel's islands-shape trigger: an outer container drawing the solid
/// bar shape ([`style::container::bar_pill`]) with **no padding**, and an
/// inner [`style::button::bare`] button filling it, carrying both the hover
/// fill and the pill's content padding.
///
/// The layering is iced 0.14 workaround #2 (module docs) and the order is
/// load-bearing: iced paints a container's background first and its content
/// on top, so the button's hover fill (`fill.subtle` at `radius.control`,
/// the exact same rounded rect) lands *above* the fill and tints the whole
/// shape. Wrapping the shape in the button instead would paint the hover
/// fill underneath it, where it could never be seen (saola-panel `main.rs`'s
/// island pill, copied verbatim by its `claude_island_pill`).
///
/// The `[0, height / 2]` padding is the pill-padding law: iced clamps a
/// radius-999 pill's corner radius to `height / 2`, so `height / 2` is the
/// closest content can sit to the pill's end without leaving the rounded
/// fill (kept for every theme, so layout does not move between themes).
/// `cx` is the bar's chrome, normally [`Chrome::Shell`]. Nesting the content's own buttons inside this one is safe —
/// children update first, and a captured event stops there.
pub fn hover_pill<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    height: f32,
    content: impl Into<Element<'a, M>>,
    on_press: M,
) -> Element<'a, M> {
    container(
        button(centered(content))
            .height(Fill)
            .padding([0.0, height / 2.0])
            .style(style::button::bare(t, cx))
            .on_press(on_press),
    )
    .height(height)
    .style(style::container::bar_pill(t, cx))
    .into()
}

/// One row in a menu (tray menu, context menu): an optional leading glyph
/// at `sizes.icon_menu`, a body-sized label, `PADDINGS.strip` padding, full
/// width, styled [`style::button::menu_row`] (quiet at rest, the selection
/// colors on hover — hover is the selection preview).
///
/// `enabled` is derived from `on_press.is_some()` — exactly the distinction
/// `style::button::menu_row` documents: a button without `.on_press` reports
/// `Status::Disabled`, so the style's `enabled` flag (not the status) picks
/// the resting label color. The **label** rides the button style's per-status
/// text color (rest → hover swap included); the **glyph** cannot
/// (workaround #3), so the caller picks `tint` — [`role`]`(t, s,
/// Emphasis::Rest)` for an ordinary item, `Emphasis::Disabled` for a dead
/// one, matching what the label will do at rest. (Promoted from saola-files
/// `menus.rs`, two near-identical clones; saola-panel's tray rows.)
///
/// `label` is a `&str`, a `String` or a `Cow<str>`, so an app can build it
/// when it draws.
pub fn menu_row<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    kind: Option<Icon>,
    label: impl IntoFragment<'a>,
    tint: iced::Color,
    on_press: Option<M>,
) -> Element<'a, M> {
    let mut content = Row::new().spacing(t.sizes.pill_gap).align_y(Center);
    if let Some(kind) = kind {
        content = content.push(icon(t, kind, t.sizes.icon_menu, tint));
    }
    content = content.push(
        text_widget(label)
            .font(ui_font(t))
            .size(t.typography.role(TypeRole::Body).size),
    );

    let enabled = on_press.is_some();
    button(content)
        .style(style::button::menu_row(t, cx, enabled))
        .width(Fill)
        .padding(PADDINGS.strip)
        .on_press_maybe(on_press)
        .into()
}

// ---------------------------------------------------------------------------
// Breadcrumb trail
// ---------------------------------------------------------------------------

/// A file-picker breadcrumb trail (style guide §8): one
/// [`style::button::breadcrumb`] pill per crumb with `PADDINGS.breadcrumb`
/// applied — the padding a button *style* closure can't set, same gap this
/// crate's other token-plus-style pairings close (`life_rule`/`icon_tile`'s
/// split in Stage 13, `hairline`'s thickness above) — separated by a
/// `sizes.icon_bar`-sized [`Icon::ChevronRight`] glyph in the ground's
/// `text.placeholder` role (v1's `quaternary`).
///
/// The separator follows the concept mockup's file-picker row: a chevron,
/// unrotated, at the faintest text step that still reads.
///
/// A crumb's `on_press` doubles as "is this the current folder?" — `None`
/// marks the current crumb, mirroring [`menu_row`]'s "enabled derived from
/// `on_press.is_some()`" convention: it renders emphasized via
/// [`style::button::breadcrumb`]'s `is_current` branch and captures no
/// clicks, matching the reality that navigating to the folder you're
/// already standing in should do nothing. Every other crumb is clickable
/// and quiet until hovered.
///
/// Labels are `impl IntoFragment<'a>` — `&str`, `String`, or `Cow<'a, str>`
/// — so per-frame owned path segments work (the trail a file manager builds
/// from a `PathBuf` each `view` call). `IntoFragment` consumes its value,
/// which is why crumbs come in by value (`impl IntoIterator`, typically an
/// array literal) rather than the slice the rest of this module favors. One
/// label type per call: `L` is monomorphic, so a trail mixing `&str` and
/// `String` converts everything to one of them first.
///
/// Labels are drawn as they are. For the names of a path, which can hold
/// characters that turn their letters round, use [`path_bar`].
///
/// ## The width budget
///
/// A path is unbounded but the toolbar it sits in is not, so the trail is a
/// horizontal [`iced::widget::scrollable()`] anchored to its **end**
/// ([`Anchor::End`], set via `anchor_x`): the viewport sticks to the trailing
/// crumb — the folder you are actually in — and it is the *front* of the path
/// that slides out of view as the trail deepens. That is the right end to
/// lose: "…/src/style" answers where you are; "Home / Projects / …" does not.
///
/// `width` is the budget, and it is the caller's because only the caller
/// knows what the trail shares its row with:
///
/// - `Length::Shrink` — the trail is laid out at its natural width, exactly as
///   it was before this parameter existed. Nothing scrolls, nothing clips.
/// - `Length::Fill` / `Length::Fixed` — the trail caps at the budget and
///   scrolls inside it. **Pass `Fill` in a constrained toolbar**: with
///   `Shrink` a deep path grows until it paints over the controls beside it.
///
/// The scrollbar is a `Scrollbar` slimmed to `sizes.progress_girth` (the
/// crate's thin-rail thickness, shared with [`style::progress`]). It is under
/// the crumbs, never over them: while the trail overflows, it is
/// `sizes.gap_tight` and the rail taller, so do not give it a fixed height of
/// one line. A trail that fits is as high as its crumbs, with no rail.
///
/// ```no_run
/// use midgard::{widget, Chrome, Theme};
///
/// let t = Theme::default();
/// let _trail: iced::Element<'_, ()> = widget::breadcrumb(
///     &t,
///     Chrome::Window,
///     [("Home", Some(())), ("Projects", Some(())), ("libmidgard", None)],
///     iced::Length::Shrink,
/// );
/// let name = String::from("libmidgard");
/// let _owned: iced::Element<'_, ()> = widget::breadcrumb(
///     &t,
///     Chrome::Window,
///     [(String::from("Home"), Some(())), (name, None)],
///     iced::Fill,
/// );
/// ```
pub fn breadcrumb<'a, L, M>(
    t: &Theme,
    cx: Chrome,
    crumbs: impl IntoIterator<Item = (L, Option<M>)>,
    width: impl Into<iced::Length>,
) -> Element<'a, M>
where
    L: IntoFragment<'a>,
    M: Clone + 'a,
{
    let separator_tint = t.ground(cx).text.placeholder.into_iced();
    let mut crumbs = crumbs.into_iter().peekable();
    let mut trail = Row::new().spacing(t.sizes.pill_gap).align_y(Center);
    while let Some((label, on_press)) = crumbs.next() {
        let is_current = on_press.is_none();
        trail = trail.push(
            button(
                text_widget(label)
                    .font(ui_font(t))
                    .size(t.typography.role(TypeRole::Secondary).size),
            )
            .padding(PADDINGS.breadcrumb)
            .style(style::button::breadcrumb(t, cx, is_current))
            .on_press_maybe(on_press),
        );
        if crumbs.peek().is_some() {
            trail = trail.push(icon(
                t,
                Icon::ChevronRight,
                t.sizes.icon_bar,
                separator_tint,
            ));
        }
    }
    let rail = Scrollbar::new()
        .width(t.sizes.progress_girth)
        .scroller_width(t.sizes.progress_girth)
        // Embeds the rail: iced then keeps room for it under the trail.
        .spacing(t.sizes.gap_tight);
    scrollable(trail)
        .direction(Direction::Horizontal(rail))
        .anchor_x(Anchor::End)
        .width(width)
        .style(style::scrollable::rest(t, cx))
        .into()
}

// ---------------------------------------------------------------------------
// Bare-icon menu (power / boot menu)
// ---------------------------------------------------------------------------

/// The bare-icon label as it is drawn: at most two lines, each within the
/// unit budget of the width inside the target, joined by a newline. The first
/// line ends at the last space that fits, or inside a word too long for it.
/// The second ends in `…` when the rest does not fit. The label's words are
/// first joined with single spaces, so its own line breaks add no line.
///
/// The break is made here rather than left to the renderer's wrapping, which
/// could push the `…` onto a third line that the label block clips.
fn bare_icon_caption(t: &Theme, label: &str) -> String {
    let inner = t.sizes.bare_icon_target - 2.0 * t.geometry.stroke.ring;
    let budget = unit_budget(inner, t.typography.role(TypeRole::Secondary).size);
    let fits = |s: &str| truncate(s, budget) == s;
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    let label = label.as_str();
    if fits(label) {
        return label.to_owned();
    }
    let space = label
        .char_indices()
        .filter(|(_, c)| c.is_whitespace())
        .map(|(i, _)| i)
        .take_while(|&i| fits(label[..i].trim_end()))
        .last();
    let end = space.unwrap_or_else(|| {
        label
            .char_indices()
            .map(|(i, c)| i + c.len_utf8())
            .take_while(|&end| fits(&label[..end]))
            .last()
            .unwrap_or(0)
    });
    let (first, rest) = label.split_at(end);
    format!(
        "{}\n{}",
        first.trim_end(),
        truncate(rest.trim_start(), budget)
    )
}

/// One item in a bare-icon menu — the power/boot menu's shape (style guide
/// §8): the glyph at `sizes.icon_bare`,
/// tinted `text.tertiary` at rest and [`Emphasis::Live`]'s
/// `interaction.accent_text` (the same tint every other "on/selected"
/// status glyph in this crate uses) when `hovered`. Reusing
/// [`role`]/[`Emphasis`] here — rather than a new tint enum — is deliberate:
/// it is the same iced 0.14 workaround #3 every icon-bearing constructor in
/// this module already documents (an `Svg`'s color is fixed at build time, so
/// a button's live `Status` can't drive it — the caller has to pick the tint
/// up front, which is exactly what `hovered` does here).
///
/// Below the glyph sits a `sizes.grid_tile_label`-tall reserved block —
/// borrowing the "label band under a square item" token
/// [`crate::style::button::selection_tile`]'s grid-tile geometry already
/// uses — holding the label only when `hovered`, empty otherwise.
///
/// The label takes at most two lines of about 11 narrow characters each
/// ([`unit_budget`]), and what does not fit ends in `…`. The budget counts
/// characters, not their drawn width, so a very wide label, such as one in all
/// capitals, can clip at the side instead of ending in `…`. A menu whose names
/// differ only at the end must show the full name elsewhere. Focus alone
/// shows no label, so a keyboard-driven menu also passes `hovered` for its
/// chosen entry.
///
/// The pressable target is a `sizes.bare_icon_target` square, with the glyph
/// and the label block centred in it. Its size is fixed, so neither hover
/// nor a long label moves anything.
///
/// iced buttons have no focus status, so pass `focused` from your own focus
/// tracking. The item draws the focus ring itself at `radius.tile`, so do
/// not wrap it in [`focus_frame`]. Where `stroke.ring_offset` is not above
/// zero the ring sits inside the target ([`style::button::bare_icon`]).
/// Above zero it sits outside, and the item reserves
/// [`style::container::focus_frame_padding`] on every side whether or not it
/// has focus, so it is that much larger than the target. Focus does not
/// change the tint or show the label.
///
/// The outer button has no fill in any state — "icons directly on the
/// surface" means no pill, no fill, ever; the glyph and its label carry the
/// whole hover signal. These menus live on the shell (style guide §7), so
/// callers pass [`Chrome::Shell`].
///
/// Items at the top edge of a wallpaper need [`top_scrim`] behind them.
pub fn bare_icon_item<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    kind: Icon,
    label: &'a str,
    hovered: bool,
    focused: bool,
    on_press: Option<M>,
) -> Element<'a, M> {
    let tint = if hovered {
        role(t, cx, Emphasis::Live)
    } else {
        t.ground(cx).text.tertiary.into_iced()
    };
    let caption: Element<'a, M> = if hovered {
        text_widget(bare_icon_caption(t, label))
            .font(ui_font_regular(t))
            .size(t.typography.role(TypeRole::Secondary).size)
            .color(tint)
            .width(Fill)
            .align_x(Center)
            .wrapping(Wrapping::None)
            .into()
    } else {
        Space::new().into()
    };
    let content = Column::new()
        .align_x(Center)
        .spacing(t.sizes.gap_tight)
        .push(icon(t, kind, t.sizes.icon_bare, tint))
        .push(
            container(caption)
                .width(Fill)
                .height(t.sizes.grid_tile_label)
                .align_y(Center)
                .clip(true),
        );
    // A button does not center its content, so a container does. The
    // horizontal padding is the ring's width, so the label clears an inside
    // ring and still has room for a full line.
    let target = button(container(content).height(Fill).align_y(Center))
        .width(t.sizes.bare_icon_target)
        .height(t.sizes.bare_icon_target)
        .padding([0.0, t.geometry.stroke.ring])
        .style(style::button::bare_icon(t, cx, focused))
        .on_press_maybe(on_press);
    if t.geometry.stroke.ring_offset > 0.0 {
        container(target)
            .padding(style::container::focus_frame_padding(t))
            .style(style::container::focus_frame_round(
                t,
                cx,
                focused,
                t.geometry.radius.tile,
            ))
            .into()
    } else {
        target.into()
    }
}

/// The band that keeps [`bare_icon_item`]s readable at the top edge of a
/// wallpaper: the greeter's power cluster. The lock scrims are set for the
/// clock, which is large and in `text.primary`; an icon in `text.tertiary`
/// needs more behind it.
///
/// Lay it over the [`style::container::scrim`] and under the content, at the
/// top of the stack, in every state. It fills the width. Its upper half is
/// solid and holds one row of items, `sizes.popover_padding` from the screen
/// edge. The lower half fades out, so the band has no hard edge. The style
/// is [`style::container::top_scrim`].
pub fn top_scrim<'a, M: 'a>(t: &Theme, cx: Chrome) -> Element<'a, M> {
    let item = t.sizes.bare_icon_target + 2.0 * style::container::focus_frame_padding(t);
    container(Space::new())
        .width(Fill)
        .height(2.0 * (t.sizes.popover_padding + item))
        .style(style::container::top_scrim(t, cx))
        .into()
}

// ---------------------------------------------------------------------------
// Segmented control
// ---------------------------------------------------------------------------

/// Height of one segment in [`segmented_row`]: the track is padded
/// `sizes.track_inset` on every side, so this is what makes the assembled
/// control land at exactly `sizes.hit_target_bar` tall (asserted in the
/// tests below).
fn segment_height(t: &Theme) -> f32 {
    t.sizes.hit_target_bar - 2.0 * t.sizes.track_inset
}

/// A closed-set selector: a row of pill segments over a
/// [`style::segmented::track`], one [`style::segmented::segment`] per
/// option, the selected one in `interaction.selection`. `secondary`-sized labels,
/// centered per segment (the [`centered`]-style sandwich inlined, because
/// each segment also centers horizontally); `sizes.island_gap` horizontal
/// padding per segment; `sizes.track_inset` as the track's own padding
/// (the "inset of a handle's travel inside its track" token, applied here
/// to the segment row's travel inside the track container) and
/// `sizes.segment_inset` as the gap between segments — two different roles
/// that happen to share a value (4.0) today.
///
/// Ported from saola-capture, where `app::segmented_row` and
/// `editor::segmented_row` were near-identical twins (the second existing
/// only because the first hardcoded its module's `Message` — the generic
/// `on_select: Fn(T) -> M` here is the refactor its doc comment priced out).
/// One deliberate change from those twins: they gave each *segment*
/// `hit_target_bar` height, making the padded track 48 px tall; here the
/// track totals `hit_target_bar` exactly (`segment_height`), so the
/// control sits at standard control height next to a [`pill_button`].
///
/// `on_select` is a plain `Fn` called once per option to build that
/// option's press message — a tuple-variant constructor
/// (`Message::TargetSelected`) is itself a `Fn(T) -> M`, so call sites
/// usually pass the constructor bare.
pub fn segmented_row<'a, T, M>(
    t: &Theme,
    cx: Chrome,
    options: &[(T, &'a str)],
    selected: &T,
    on_select: impl Fn(T) -> M,
) -> Element<'a, M>
where
    T: Clone + PartialEq,
    M: Clone + 'a,
{
    let track_inset = t.sizes.track_inset;
    let segment_gap = t.sizes.segment_inset;
    let height = segment_height(t);
    let font = ui_font(t);
    let size = t.typography.role(TypeRole::Secondary).size;

    let mut segments = Row::new().spacing(segment_gap);
    for (value, label) in options {
        let is_selected = value == selected;
        // The centering sandwich, per segment: vertically load-bearing
        // (fixed-height button, zero vertical padding), horizontally the
        // segment hugs its label — `align_x` is set anyway so the intent
        // survives if a segment ever gets a fixed width (saola-capture's
        // note, kept).
        let content = container(text_widget(*label).font(font).size(size))
            .align_x(Center)
            .align_y(Center)
            .height(Fill);
        segments = segments.push(
            button(content)
                .height(height)
                .padding([0.0, t.sizes.island_gap])
                .style(style::segmented::segment(t, cx, is_selected))
                .on_press(on_select(value.clone())),
        );
    }

    container(segments)
        .padding(track_inset)
        .style(style::segmented::track(t, cx))
        .into()
}

/// The content color [`style::segmented::segment`] gives a segment's label
/// at rest/hover/press — computed up front because an `Svg`'s tint is baked
/// at build time (workaround #3 in the module docs): `on_selection` for the
/// lit segment, `control.rest_text` otherwise. Parity is asserted in
/// [`tests::segment_tint_matches_the_segment_styles_label_color`].
fn segment_tint(t: &Theme, cx: Chrome, is_selected: bool) -> iced::Color {
    let g = t.ground(cx);
    if is_selected {
        g.interaction.on_selection.into_iced()
    } else {
        g.control.rest_text.into_iced()
    }
}

/// [`segmented_row`]'s icon-only sibling: the same track-and-segments
/// assembly (same `segment_height`, `sizes.track_inset` padding,
/// `sizes.island_gap` per-segment padding, [`style::segmented`] styles)
/// with a `sizes.icon_row` glyph per segment instead of a label — the
/// list/grid view-switcher shape ([`Icon::List`] | [`Icon::LayoutGrid`]).
///
/// Unlike [`icon_button`], the tint is *not* the caller's job: a segment's
/// content color is fully determined by `is_selected`, the surface, and the
/// chrome, all of which this constructor already knows, so `segment_tint`
/// computes it internally. Baking the tint is safe here — workaround #3
/// (an `Svg` can't follow the button's live `Status`) costs nothing,
/// because [`style::segmented::segment`] keeps its label color constant
/// across `Active`/`Hovered`/`Pressed` (only `Disabled` differs, and no
/// segment is ever disabled: every one gets an `on_press`). A hover that
/// *did* recolor the label would drift from the glyph; the parity test
/// pins the recipe so that can't happen silently.
pub fn segmented_row_icons<'a, T, M>(
    t: &Theme,
    cx: Chrome,
    options: &[(T, Icon)],
    selected: &T,
    on_select: impl Fn(T) -> M,
) -> Element<'a, M>
where
    T: Clone + PartialEq,
    M: Clone + 'a,
{
    let track_inset = t.sizes.track_inset;
    let segment_gap = t.sizes.segment_inset;
    let height = segment_height(t);

    let mut segments = Row::new().spacing(segment_gap);
    for (value, kind) in options {
        let is_selected = value == selected;
        // The same centering sandwich as `segmented_row`, glyph for label.
        let content = container(icon(
            t,
            *kind,
            t.sizes.icon_row,
            segment_tint(t, cx, is_selected),
        ))
        .align_x(Center)
        .align_y(Center)
        .height(Fill);
        segments = segments.push(
            button(content)
                .height(height)
                .padding([0.0, t.sizes.island_gap])
                .style(style::segmented::segment(t, cx, is_selected))
                .on_press(on_select(value.clone())),
        );
    }

    container(segments)
        .padding(track_inset)
        .style(style::segmented::track(t, cx))
        .into()
}

// ---------------------------------------------------------------------------
// Search field
// ---------------------------------------------------------------------------

/// A search field: a 38 px text field at `radius.control` (`sizes.list_row`,
/// style guide §8 "Text fields") with a leading glyph at `sizes.icon_row` and
/// a clear button (`Icon::X`) that exists only while `value` is non-empty
/// (look from [`style::text_input::search`]: subtle fill, fill step on
/// hover, the `interaction.focus` ring on focus).
///
/// **How the ring surrounds the whole shape.** iced's `text_input` paints its
/// own background and border over its full bounds but has no slot for a
/// button, and its `icon` option is a single font glyph, not a widget. So
/// the `text_input` itself spans the entire shape — its left/right padding
/// reserves room for the glyph and clear button — and the glyph and clear
/// button are *layered over that padding* with `stack!`. The fill, hover
/// step and focus ring are therefore the input's own style, and they
/// surround glyph, input and clear button alike. (The alternative — an
/// outer container drawing the shape around a borderless input — cannot see
/// the input's focus state, so the ring could not be drawn.)
///
/// **The clear button captures its own press.** It sits above the input in
/// the stack, and `stack` offers events top-down and stops at the first
/// widget that captures one, so the click never reaches the input underneath.
/// The button sends `on_clear`, and **the focus goes to the field**, with the
/// pointer, a finger and the keyboard. The app only empties `value`.
///
/// **Keyboard.** While the clear button shows, it is a stop for the Tab key
/// after the field, and Enter or Space presses it. It shows the ring of
/// `interaction.focus` inside the field. A key held down clears once, and
/// types nothing into the field. iced leaves the Tab key to the app: answer
/// it with `iced::widget::operation::focus_next()`, and Shift+Tab with
/// `focus_previous()`.
///
/// `id` is `iced::widget::Id` — iced 0.14 has no `text_input::Id`. `on_input`
/// carries a `'a` bound because the widget stores it.
///
/// The glyph and clear-button tints are baked at build time (workaround #3
/// in the module docs); a focused field keeps the same glyph tint.
///
/// See [`search_field_disabled`] for the disabled state.
///
/// ```no_run
/// use midgard::{icon::Icon, widget, Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Msg {
///     Query(String),
///     ClearQuery,
/// }
///
/// let t = Theme::default();
/// let _field: iced::Element<'_, Msg> = widget::search_field(
///     &t,
///     Chrome::Window,
///     Icon::Search,
///     "Filter files",
///     "report",
///     Msg::Query,
///     Msg::ClearQuery,
///     iced::widget::Id::new("filter"),
/// );
/// ```
#[allow(clippy::too_many_arguments)]
pub fn search_field<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    glyph: Icon,
    placeholder: &str,
    value: &str,
    on_input: impl Fn(String) -> M + 'a,
    on_clear: M,
    id: iced::widget::Id,
) -> Element<'a, M> {
    search_field_inner(
        t,
        cx,
        glyph,
        placeholder,
        value,
        Some(on_input),
        Some(on_clear),
        Some(id),
    )
}

/// The disabled [`search_field`]: the same field with no `on_input` (iced
/// draws it as `Status::Disabled`), dimmed glyph and text, the resting fill
/// kept ([`style::text_input::search`]'s no-jump rule), and **no clear
/// button** — a field you cannot edit has nothing to clear.
///
/// It takes no key or focus, so the Tab key passes it, and its text cannot be
/// selected or copied. A value that does not fit shows its start.
///
/// The pointer keeps its arrow over it. A click or a tap on it stops there, so
/// in a `stack!` it does not reach the layer under it, and a finger drag that
/// starts on it does not scroll, as with an enabled field. The wheel and the
/// pointer's moves go on: in a `stack!` the layer under it gets them.
pub fn search_field_disabled<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    glyph: Icon,
    placeholder: &str,
    value: &str,
) -> Element<'a, M> {
    search_field_inner(
        t,
        cx,
        glyph,
        placeholder,
        value,
        None::<fn(String) -> M>,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn search_field_inner<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    glyph: Icon,
    placeholder: &str,
    value: &str,
    on_input: Option<impl Fn(String) -> M + 'a>,
    on_clear: Option<M>,
    id: Option<iced::widget::Id>,
) -> Element<'a, M> {
    let g = t.ground(cx);
    let enabled = on_input.is_some();
    let height = t.sizes.list_row;
    let ring = t.geometry.stroke.ring;
    let icon_size = t.sizes.icon_row;
    let size = t.typography.role(TypeRole::Body).size;
    let line_height = iced::widget::text::LineHeight::default();
    let vertical = (height - line_height.to_absolute(size.into()).0) / 2.0;

    // Left: where the glyph ends plus the glyph/label gap. Right: the
    // pill's end padding, or — with a clear button — that button's width.
    let left = PADDINGS.pill_button[1] + icon_size + t.sizes.pill_gap;
    // The clear button is a circle inset by the ring so its hover fill
    // never paints over the focus ring.
    let clear_size = height - 2.0 * ring;
    // Its own focus ring needs space round it where the theme draws rings
    // outside, and that space must be in the field. It must also leave the
    // button as large as its glyph, however far out the theme wants the ring.
    let spare = ((height - icon_size) / 2.0).max(0.0);
    let reserved = style::container::focus_frame_padding(t).min(spare);
    let inset = (ring - reserved).max(0.0).min(spare - reserved);
    let button_size = height - 2.0 * (inset + reserved);
    let clear = on_clear.filter(|_| enabled && !value.is_empty());
    let right = if clear.is_some() {
        ring + clear_size + t.sizes.pill_gap
    } else {
        PADDINGS.pill_button[1]
    };

    let mut input = text_input(placeholder, value)
        .font(ui_font(t))
        .size(size)
        .line_height(line_height)
        .padding(iced::Padding {
            top: vertical,
            right,
            bottom: vertical,
            left,
        })
        .width(Fill)
        .style(style::text_input::search(t, cx));
    if let Some(on_input) = on_input {
        input = input.on_input(move |value| Some(on_input(value)));
    }
    if let Some(id) = id {
        input = input.id(id);
    }
    let input: Element<'a, Option<M>> = if enabled {
        input.into()
    } else {
        Element::new(still::Still(input.into()))
    };

    let tint = if enabled {
        g.text.secondary
    } else {
        g.text.disabled
    }
    .into_iced();
    let glyph_layer = container(icon(t, glyph, icon_size, tint))
        .padding(iced::Padding::ZERO.left(PADDINGS.pill_button[1]))
        .width(Fill)
        .height(Fill)
        .align_y(Center);

    let mut layers = stack![input, glyph_layer].height(height);
    if clear.is_some() {
        // In the layers, `None` is the press of the clear button.
        let glyph = centered(icon(t, Icon::X, icon_size, tint)).width(Fill);
        let clear_button = button(glyph.align_x(Center))
            .width(button_size)
            .height(button_size)
            .padding(0)
            .style(style::button::bare(t, cx))
            .on_press(None);
        layers = layers.push(
            container(button_stop(t, cx, clear_button, None, reserved, 0.0))
                .padding(inset)
                .width(Fill)
                .height(Fill)
                .align_x(iced::alignment::Horizontal::Right),
        );
    }
    clearable::clearable(layers, clear)
}

// ---------------------------------------------------------------------------
// Notification centre
// ---------------------------------------------------------------------------

/// The notification-centre group-header row (style guide §8: the centre is
/// `sizes.notification_centre_width` wide, grouped by app, collapsible
/// groups): the app name in the [`text::label`] role, an unread-count
/// [`style::container::chip`] (omitted when `count` is zero — a header with
/// nothing unread doesn't need an empty pill), and a disclosure glyph that
/// flips with `collapsed`.
///
/// Built over the same row mechanics [`quiet_row`]/[`list_row_container`]
/// use ([`centered`]'s vertical-centering sandwich, `sizes.list_row` height,
/// `PADDINGS.strip` horizontal padding — [`menu_row`]'s exact geometry, since
/// a group header is a menu-row twin that happens to carry a chip and a
/// glyph instead of a leading icon) and [`style::button::list_row`] for its
/// rest/hover states — a header is a row you click to toggle, not a control
/// with a selected/focused identity, so `selected`/`focused` are both
/// `false`.
///
/// The flip is a `Svg::rotation` (`iced_widget::svg::Svg::rotation`,
/// `Rotation::Floating` via its `From<f32>` impl) of [`Icon::ChevronRight`]
/// rather than a swap to [`Icon::ChevronDown`]: `0.0` collapsed (pointing at
/// the group, closed), a quarter turn clockwise when expanded (pointing down
/// at the revealed rows). Floating rotation keeps the glyph's own layout box unrotated, so it doesn't
/// nudge the row's height or the chip's position as it turns.
///
/// The notification centre lives on the shell (style guide §7), so
/// callers pass [`Chrome::Shell`].
///
/// `on_toggle: None` renders the disabled look and captures nothing — the
/// same `button` convention every other constructor in this module uses.
///
/// ```no_run
/// use midgard::{widget, Chrome, Theme};
///
/// let t = Theme::default();
/// let _closed: iced::Element<'_, ()> =
///     widget::group_header(&t, Chrome::Shell, "Files", 3, true, Some(()));
/// let _open: iced::Element<'_, ()> =
///     widget::group_header(&t, Chrome::Shell, "Files", 3, false, Some(()));
/// ```
pub fn group_header<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    app_name: &'a str,
    count: usize,
    collapsed: bool,
    on_toggle: Option<M>,
) -> Element<'a, M> {
    let mut row = Row::new()
        .spacing(t.sizes.pill_gap)
        .align_y(Center)
        .width(Fill)
        .push(text::label(t, cx, app_name));

    if count > 0 {
        row = row.push(
            container(text_widget(count.to_string()).size(t.typography.role(TypeRole::Meta).size))
                .style(style::container::chip(t, cx))
                .padding([2.0, 8.0]),
        );
    }

    let chevron_tint = t.ground(cx).text.secondary.into_iced();
    let rotation: f32 = if collapsed {
        0.0
    } else {
        90.0_f32.to_radians()
    };
    row = row
        .push(Space::new().width(Fill))
        .push(icon(t, Icon::ChevronRight, t.sizes.icon_bar, chevron_tint).rotation(rotation));

    button(centered(row))
        .width(Fill)
        .height(t.sizes.list_row)
        .padding(PADDINGS.strip)
        .style(style::button::list_row(t, cx, false, false))
        .on_press_maybe(on_toggle)
        .into()
}

// ---------------------------------------------------------------------------
// Status-mark roles
// ---------------------------------------------------------------------------

/// How strongly a status mark (a bare bar glyph, a readout icon) should
/// read — the four-way ternary saola-panel's status modules each wrote by
/// hand (`battery`, `network`, `bluetooth`, `volume`, `media`: five copies
/// of "accent when live, `primary` at rest, `secondary` when quiet,
/// `disabled` when dead"). Feed it to [`role`] for the color.
///
/// This lives in `widget` rather than `style` because it exists to pick the
/// **tint argument** the icon constructors take (workaround #3: an `Svg`'s
/// tint is the caller's job) — it is an input to widget assembly, not an
/// `.style(...)` closure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Emphasis {
    /// On / charging / playing — `interaction.accent_text`, because a status
    /// glyph is stroke-drawn like text. A *filled* shape (saola-panel's
    /// play glyph) takes `interaction.active` directly instead — see
    /// `modules::media::glyph_color`'s note.
    Live,
    /// Present and fine — full-emphasis `text.primary`. "Connected" is a resting
    /// state, never a live one (saola-panel `bluetooth`/`network`
    /// module docs).
    Rest,
    /// Present but muted / off / idle — `text.secondary`.
    Quiet,
    /// Interactive but currently unavailable — `text.disabled`.
    Disabled,
}

/// The color for a status mark at the given [`Emphasis`] on the ground of
/// `cx`. Returns an `iced::Color`, ready to hand to [`crate::icon::icon`]
/// or a text `.color(...)`.
pub fn role(t: &Theme, cx: Chrome, emphasis: Emphasis) -> iced::Color {
    let g = t.ground(cx);
    match emphasis {
        Emphasis::Live => g.interaction.accent_text,
        Emphasis::Rest => g.text.primary,
        Emphasis::Quiet => g.text.secondary,
        Emphasis::Disabled => g.text.disabled,
    }
    .into_iced()
}

#[cfg(test)]
mod tests {
    use super::*;

    use midgard_theme::Mode;

    fn themes() -> [Theme; 4] {
        [
            Theme::classic(Mode::Light),
            Theme::classic(Mode::Dark),
            Theme::index(Mode::Light),
            Theme::index(Mode::Dark),
        ]
    }

    #[test]
    fn role_maps_the_emphasis_ladder_to_ground_roles() {
        for t in themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                assert_eq!(
                    role(&t, cx, Emphasis::Live),
                    g.interaction.accent_text.into_iced()
                );
                assert_eq!(role(&t, cx, Emphasis::Rest), g.text.primary.into_iced());
                assert_eq!(role(&t, cx, Emphasis::Quiet), g.text.secondary.into_iced());
                assert_eq!(
                    role(&t, cx, Emphasis::Disabled),
                    g.text.disabled.into_iced()
                );
            }
        }
    }

    /// The four emphases must be four *distinct* colors in Classic, or the
    /// ladder stops carrying information. (Index's `accent_text` is its
    /// `text.primary`: links there are told apart by underline, not hue, so
    /// Live and Rest share a color by design.)
    #[test]
    fn role_ladder_is_distinct_in_classic() {
        for t in [Theme::classic(Mode::Light), Theme::classic(Mode::Dark)] {
            for cx in [Chrome::Shell, Chrome::Window] {
                let ladder = [
                    role(&t, cx, Emphasis::Live),
                    role(&t, cx, Emphasis::Rest),
                    role(&t, cx, Emphasis::Quiet),
                    role(&t, cx, Emphasis::Disabled),
                ];
                for (i, a) in ladder.iter().enumerate() {
                    for b in ladder.iter().skip(i + 1) {
                        assert_ne!(a, b, "emphasis ladder collapsed on {cx:?}");
                    }
                }
            }
        }
    }

    /// The design call [`segment_height`] encodes: track padding
    /// (`track_inset`) + segment height must total exactly `hit_target_bar`,
    /// and the segment must keep a real height.
    #[test]
    fn segmented_track_totals_hit_target_bar() {
        let t = Theme::default();
        let total = segment_height(&t) + 2.0 * t.sizes.track_inset;
        assert_eq!(total, t.sizes.hit_target_bar);
        assert!(segment_height(&t) > 0.0);
    }

    /// [`bar_row_container`] is [`list_row_container`]'s `hit_target_bar`-tall
    /// twin — two pixels taller than `list_row`, on purpose (style guide §5).
    #[test]
    fn bar_row_container_is_two_px_taller_than_list_row() {
        let t = Theme::default();
        assert_eq!(t.sizes.hit_target_bar, t.sizes.list_row + 2.0);
    }

    /// Every constructor builds without a renderer — a pure smoke test that
    /// the generics, lifetimes, and style plumbing line up.
    #[test]
    fn constructors_build() {
        let t = Theme::default();
        let s = Chrome::Shell;
        let cx = s;

        let _: Element<'_, ()> = separator(&t, s);
        let _: iced::widget::ProgressBar<'_> = progress_rule(&t, s, 0.4);
        let _: Element<'_, ()> = quiet_row(&t, s, "no backend");
        let _: Element<'_, ()> = bar_row_container(&t, text_widget("Title")).into();
        let _: Element<'_, ()> = empty_state(&t, s, "This folder is empty");
        let _: Element<'_, ()> = empty_state_row(&t, s, "No notifications");
        let _: Element<'_, ()> = section_label(&t, s, "PLACES");
        let _: Element<'_, ()> = footer_strip(&t, s, hairline(&t, s));
        let meter = Element::from(capacity_meter(&t, s, 0.5));
        let _: Element<'_, ()> = status_bar(&t, s, "12 items", meter);
        let _: Element<'_, ()> = swatch(24.0, 8.0, style::container::badge(&t, cx));
        let _: Element<'_, ()> = dot(6.0, style::container::badge(&t, cx));
        let _: Element<'_, ()> = pill_button(&t, Chrome::Shell, "Save", Some(()), true);
        let _: Element<'_, ()> = pill_button(&t, Chrome::Window, "Save", None, false);
        let _: Element<'_, ()> = pill_button_faded(&t, Chrome::Shell, "Save", Some(()), true, 0.5);
        let _: Element<'_, ()> = pill_button_faded(&t, Chrome::Window, "Save", None, false, 0.0);
        let _: Element<'_, ()> = icon_button(
            &t,
            s,
            Icon::Check,
            Some("Apply"),
            role(&t, s, Emphasis::Rest),
            Some(()),
        );
        let _: Element<'_, ()> = icon_button(
            &t,
            s,
            Icon::Check,
            None,
            role(&t, s, Emphasis::Disabled),
            None,
        );
        let _: Element<'_, ()> = hover_pill(&t, cx, 28.0, quiet_row(&t, s, "cluster"), ());
        let _: Element<'_, ()> = menu_row(
            &t,
            s,
            Some(Icon::Check),
            "Open",
            role(&t, s, Emphasis::Rest),
            Some(()),
        );
        let _: Element<'_, ()> = menu_row(
            &t,
            s,
            None,
            "Unavailable",
            role(&t, s, Emphasis::Disabled),
            None,
        );
        let _: Element<'_, ()> =
            segmented_row(&t, cx, &[(0u8, "Files"), (1, "Folders")], &0u8, |_| ());
        let _: Element<'_, ()> = segmented_row_icons(
            &t,
            cx,
            &[(0u8, Icon::List), (1, Icon::LayoutGrid)],
            &0u8,
            |_| (),
        );
        let _: Element<'_, ()> = breadcrumb(
            &t,
            s,
            [
                ("Home", Some(())),
                ("Projects", Some(())),
                ("libmidgard", None),
            ],
            iced::Length::Shrink,
        );
        let _: Element<'_, ()> = breadcrumb(
            &t,
            s,
            [
                (String::from("Home"), Some(())),
                (String::from("src"), None),
            ],
            iced::Length::Fixed(240.0),
        );
        let _: Element<'_, ()> = breadcrumb(&t, s, [("Home", Some(())), ("src", None)], Fill);
        let _: Element<'_, ()> = bare_icon_item(&t, cx, Icon::Lock, "Lock", false, false, Some(()));
        let _: Element<'_, ()> = bare_icon_item(&t, cx, Icon::Lock, "Lock", true, true, Some(()));
        let _: Element<'_, ()> = group_header(&t, cx, "Files", 3, true, Some(()));
        let _: Element<'_, ()> = group_header(&t, cx, "Files", 3, false, Some(()));
        let _: Element<'_, ()> = group_header(&t, cx, "Settings", 0, true, None);
        let _: iced::widget::Text<'_> = text::body(&t, s, "body");
        let _: iced::widget::Text<'_> = text::error(&t, s, "wrong password");
    }

    /// The forms of label that a caller may pass.
    #[test]
    fn menu_row_and_empty_state_take_borrowed_and_owned_labels() {
        let t = Theme::default();
        let cx = Chrome::Window;
        let tint = role(&t, cx, Emphasis::Rest);
        let string = String::from("Open");
        let cow: Cow<'_, str> = Cow::Borrowed("Open");

        let _: Element<'_, ()> = menu_row(&t, cx, None, "Open", tint, None);
        let _: Element<'_, ()> = menu_row(&t, cx, None, &string, tint, None);
        let _: Element<'_, ()> = menu_row(&t, cx, None, &cow, tint, None);
        let _: Element<'static, ()> = menu_row(&t, cx, None, string.clone(), tint, None);
        let _: Element<'_, ()> = menu_row(&t, cx, None, cow.clone(), tint, None);
        let _: Element<'_, ()> = empty_state(&t, cx, "Empty");
        let _: Element<'_, ()> = empty_state(&t, cx, &string);
        let _: Element<'_, ()> = empty_state(&t, cx, &cow);
        let _: Element<'static, ()> = empty_state(&t, cx, string.clone());
        let _: Element<'_, ()> = empty_state::<()>(&t, cx, cow);
        let _: fn(&Theme, Chrome, &'static str) -> Element<'static, ()> = empty_state;
    }

    /// A breadcrumb crumb with `on_press: None` is the current-folder crumb
    /// — [`breadcrumb`]'s documented convention, mirroring [`menu_row`]'s
    /// "enabled derived from `on_press.is_some()`". This only asserts the
    /// convention compiles and holds for a plain `Option`; the emphasized
    /// *rendering* itself is exercised by [`style::button::breadcrumb`]'s
    /// `is_current` branch, which has no `Style` output to assert against
    /// without a renderer.
    #[test]
    fn breadcrumb_current_crumb_has_no_on_press() {
        let crumbs: &[(&str, Option<()>)] = &[("Home", Some(())), ("libmidgard", None)];
        let is_current: Vec<bool> = crumbs.iter().map(|(_, m)| m.is_none()).collect();
        assert_eq!(is_current, vec![false, true]);
        // The same crumbs through the constructor, under both ends of the
        // width budget: the convention has to survive the `scrollable`
        // wrapper the trail now lives inside.
        let t = Theme::default();
        for width in [iced::Length::Shrink, Fill] {
            let _: Element<'_, ()> = breadcrumb(&t, Chrome::Window, crumbs.iter().cloned(), width);
        }
    }

    /// [`segment_tint`] is a copy of the label colors inside
    /// [`style::segmented::segment`] (a baked `Svg` tint can't read them
    /// through the style closure) — this pins the copy to the original so
    /// the two can't drift apart silently.
    #[test]
    fn segment_tint_matches_the_segment_styles_label_color() {
        for t in themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                for is_selected in [false, true] {
                    // The closure ignores its `&iced::Theme` argument (every
                    // color was captured from the Midgard theme), so any variant
                    // works here.
                    let style = style::segmented::segment(&t, cx, is_selected)(
                        &iced::Theme::Light,
                        iced::widget::button::Status::Active,
                    );
                    assert_eq!(segment_tint(&t, cx, is_selected), style.text_color);
                }
            }
        }
    }

    /// [`style::container::notification_card_urgent`]'s `alpha` clamp and
    /// fade: `1.0` matches [`style::container::notification_card`]'s own
    /// background/text/shadow (plus a full-opacity ring), `0.0` makes every
    /// painted color fully transparent, and a non-finite `alpha` clamps to
    /// `1.0` rather than propagating `NaN`.
    #[test]
    fn notification_card_urgent_alpha_clamps_and_fades_every_color() {
        let t = Theme::default();
        let iced_theme = iced::Theme::Light;

        let full = style::container::notification_card_urgent(&t, Chrome::Shell, 1.0)(&iced_theme);
        let plain_card = style::container::notification_card(&t, Chrome::Shell, 1.0)(&iced_theme);
        assert_eq!(full.background, plain_card.background);
        assert_eq!(full.text_color, plain_card.text_color);
        assert_eq!(full.shadow, plain_card.shadow);
        assert_eq!(
            full.border.color,
            t.shell.interaction.active.into_iced(),
            "alpha 1.0 keeps the ring at full opacity"
        );

        let faded = style::container::notification_card_urgent(&t, Chrome::Shell, 0.0)(&iced_theme);
        assert_eq!(faded.border.color.a, 0.0);
        assert_eq!(faded.shadow.color.a, 0.0);
        match faded.background {
            Some(iced::Background::Color(c)) => assert_eq!(c.a, 0.0),
            other => panic!("expected a solid background, got {other:?}"),
        }

        let nan =
            style::container::notification_card_urgent(&t, Chrome::Shell, f32::NAN)(&iced_theme);
        assert_eq!(nan, full, "NaN alpha clamps to 1.0, same as unfaded");
    }

    /// [`style::notification::life_rule`] and
    /// [`style::notification::icon_tile`]'s `alpha` clamp and fade: `0.0`
    /// makes every painted color fully transparent, and a non-finite `alpha`
    /// clamps to `1.0`.
    #[test]
    fn notification_life_rule_and_icon_tile_alpha_clamp_and_fade() {
        let t = Theme::default();
        let iced_theme = iced::Theme::Light;

        let rule_full = style::notification::life_rule(&t, Chrome::Shell, 1.0)(&iced_theme);
        let rule_nan = style::notification::life_rule(&t, Chrome::Shell, f32::NAN)(&iced_theme);
        assert_eq!(rule_full, rule_nan, "NaN clamps to 1.0");
        let rule_zero = style::notification::life_rule(&t, Chrome::Shell, 0.0)(&iced_theme);
        let iced::Background::Color(track) = rule_zero.background else {
            panic!("expected a solid track");
        };
        assert_eq!(track.a, 0.0);
        let iced::Background::Color(bar) = rule_zero.bar else {
            panic!("expected a solid bar");
        };
        assert_eq!(bar.a, 0.0);

        let tile_full = style::notification::icon_tile(&t, Chrome::Shell, 1.0)(&iced_theme);
        let tile_nan = style::notification::icon_tile(&t, Chrome::Shell, f32::NAN)(&iced_theme);
        assert_eq!(tile_full, tile_nan, "NaN clamps to 1.0");
        let tile_zero = style::notification::icon_tile(&t, Chrome::Shell, 0.0)(&iced_theme);
        assert_eq!(tile_zero.text_color.map(|c| c.a), Some(0.0));
        match tile_zero.background {
            Some(iced::Background::Color(bg)) => assert_eq!(bg.a, 0.0),
            other => panic!("expected a solid tile background, got {other:?}"),
        }
    }

    /// [`style::button::rest_faded`] and [`style::button::emphasis_faded`]'s
    /// `alpha` clamp and fade, across every surface/chrome combination and
    /// every [`button::Status`](iced::widget::button::Status): `1.0`
    /// reproduces [`style::button::rest`]/[`style::button::emphasis`]
    /// exactly (they are thin wrappers, not parallel recipes), `0.0` fades
    /// both the background and the label to fully transparent — including
    /// `Status::Disabled` — and a non-finite `alpha` clamps to `1.0`.
    #[test]
    fn button_rest_faded_and_emphasis_faded_alpha_clamp_and_fade() {
        let iced_theme = iced::Theme::Light;
        let statuses = [
            iced::widget::button::Status::Active,
            iced::widget::button::Status::Hovered,
            iced::widget::button::Status::Pressed,
            iced::widget::button::Status::Disabled,
        ];

        for t in themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let rest = style::button::rest(&t, cx);
                let rest_faded_full = style::button::rest_faded(&t, cx, 1.0);
                let rest_faded_nan = style::button::rest_faded(&t, cx, f32::NAN);
                let rest_faded_zero = style::button::rest_faded(&t, cx, 0.0);
                for status in statuses {
                    let plain = rest(&iced_theme, status);
                    assert_eq!(rest_faded_full(&iced_theme, status), plain);
                    assert_eq!(rest_faded_nan(&iced_theme, status), plain);
                    let zero = rest_faded_zero(&iced_theme, status);
                    assert_eq!(zero.text_color.a, 0.0);
                    if let Some(iced::Background::Color(bg)) = zero.background {
                        assert_eq!(bg.a, 0.0);
                    }
                }

                for emphasized in [false, true] {
                    let emphasis = style::button::emphasis(&t, cx, emphasized);
                    let faded_full = style::button::emphasis_faded(&t, cx, emphasized, 1.0);
                    let faded_nan = style::button::emphasis_faded(&t, cx, emphasized, f32::NAN);
                    let faded_zero = style::button::emphasis_faded(&t, cx, emphasized, 0.0);
                    for status in statuses {
                        let plain = emphasis(&iced_theme, status);
                        assert_eq!(faded_full(&iced_theme, status), plain);
                        assert_eq!(faded_nan(&iced_theme, status), plain);
                        let zero = faded_zero(&iced_theme, status);
                        assert_eq!(zero.text_color.a, 0.0);
                        if let Some(iced::Background::Color(bg)) = zero.background {
                            assert_eq!(bg.a, 0.0);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn section_label_follows_the_themes_label_case() {
        use midgard_theme::Mode;
        let classic = Theme::classic(Mode::Light);
        let index = Theme::index(Mode::Light);
        assert_eq!(section_label_text(&classic, "Places"), "PLACES");
        assert_eq!(section_label_text(&index, "Places"), "Places");
    }

    #[test]
    fn clamp_fraction_is_total() {
        assert_eq!(clamp_fraction(-0.5), 0.0);
        assert_eq!(clamp_fraction(0.25), 0.25);
        assert_eq!(clamp_fraction(7.0), 1.0);
        assert_eq!(clamp_fraction(f32::NAN), 0.0);
        assert_eq!(clamp_fraction(f32::INFINITY), 1.0);
        assert_eq!(clamp_fraction(f32::NEG_INFINITY), 0.0);
    }

    #[test]
    fn section_mark_follows_the_themes_motif() {
        use midgard_theme::Mode;
        let classic = Theme::classic(Mode::Light);
        let index = Theme::index(Mode::Light);
        assert_eq!(section_mark_text(&index, Some(2)).as_deref(), Some("§2"));
        assert_eq!(section_mark_text(&index, None).as_deref(), Some("§"));
        assert_eq!(section_mark_text(&classic, Some(2)), None);
        assert_eq!(section_mark_text(&classic, None), None);
    }

    #[test]
    fn section_heading_and_focus_frame_build_in_every_context() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let _: Element<'_, ()> = section_heading(&t, cx, Some(1), "Display");
            let _: Element<'_, ()> = focus_frame(&t, cx, true, text_widget("x"));
        }
    }

    // -- bare-icon item: target and focus ring ------------------------------

    use iced::advanced::renderer::{self, Headless};
    use iced::advanced::widget::Tree;
    use iced::advanced::{layout, mouse, Layout};

    const LONG_LABEL: &str = "Reboot into the firmware setup utility of this computer";

    /// Names the shapes of boot entries: short, long with spaces, and one
    /// word too long for a line.
    const BOOT_LABELS: [&str; 4] = [
        "Restart",
        "Windows Boot Manager",
        "Arch Linux (fallback initramfs)",
        "Supercalifragilisticexpialidocious",
    ];

    /// The width of `line` set on one line, in the label's font and size.
    fn line_width(t: &Theme, renderer: &iced::Renderer, line: &str) -> f32 {
        let mut element: Element<'_, ()> = text_widget(line)
            .font(ui_font_regular(t))
            .size(t.typography.role(TypeRole::Secondary).size)
            .wrapping(Wrapping::None)
            .into();
        lay_out(&mut element, renderer).1.size().width
    }

    #[test]
    fn bare_icon_label_is_cut_with_a_visible_ellipsis() {
        let renderer = headless();
        for mut t in themes() {
            // iced's embedded face (the `fira-sans` dev feature), so the
            // widths do not depend on the fonts of the machine.
            t.typography.families.ui = "Fira Sans".to_owned();
            let inner = t.sizes.bare_icon_target - 2.0 * t.geometry.stroke.ring;
            for label in BOOT_LABELS {
                let caption = bare_icon_caption(&t, label);
                let lines: Vec<&str> = caption.split('\n').collect();
                assert!(lines.len() <= 2, "{caption:?}");
                for line in &lines {
                    let width = line_width(&t, &renderer, line);
                    assert!(width > 0.0 && width <= inner, "{line:?} is {width}");
                }
                let shown: String = caption.chars().filter(|c| !c.is_whitespace()).collect();
                let whole: String = label.chars().filter(|c| !c.is_whitespace()).collect();
                if shown != whole {
                    assert!(caption.ends_with('…'), "{label:?} became {caption:?}");
                }

                let mut item =
                    bare_icon_item(&t, Chrome::Shell, Icon::Lock, label, true, false, Some(()));
                let (_, node) = lay_out(&mut item, &renderer);
                let frame = style::container::focus_frame_padding(&t);
                let button = if frame > 0.0 {
                    &node.children()[0]
                } else {
                    &node
                };
                let block = &button.children()[0].children()[0].children()[1];
                let text = block.children()[0].size();
                let size = t.typography.role(TypeRole::Secondary).size;
                let line = iced::widget::text::LineHeight::default()
                    .to_absolute(iced::Pixels(size))
                    .0;
                assert_eq!(text.height, line * lines.len() as f32, "{caption:?}");
                assert!(text.height <= block.size().height);
                assert!(text.width <= inner);
            }
        }
    }

    #[test]
    fn bare_icon_label_keeps_as_much_as_two_lines_hold() {
        let t = Theme::default();
        for (label, want) in [
            ("Restart", "Restart"),
            ("Shut down", "Shut down"),
            ("Windows Boot Manager", "Windows\nBoot Manag…"),
            ("Arch Linux (fallback initramfs)", "Arch Linux\n(fallback …"),
            (
                "Supercalifragilisticexpialidocious",
                "Supercalifr\nagilistice…",
            ),
            ("", ""),
        ] {
            assert_eq!(bare_icon_caption(&t, label), want);
        }
    }

    #[test]
    fn bare_icon_label_with_its_own_line_breaks_takes_two_lines_at_most() {
        let t = Theme::default();
        for (label, want) in [
            ("Shut\ndown", "Shut down"),
            ("Arch\nLinux\nLTS", "Arch Linux\nLTS"),
            ("Windows\r\n\r\nBoot \t Manager", "Windows\nBoot Manag…"),
        ] {
            assert_eq!(bare_icon_caption(&t, label), want, "{label:?}");
        }
    }

    fn headless() -> iced::Renderer {
        iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            iced::Font::DEFAULT,
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("the software renderer needs no display")
    }

    fn lay_out(element: &mut Element<'_, ()>, renderer: &iced::Renderer) -> (Tree, layout::Node) {
        let mut tree = Tree::new(element.as_widget());
        let limits = layout::Limits::new(iced::Size::ZERO, iced::Size::new(800.0, 600.0));
        let node = element.as_widget_mut().layout(&mut tree, renderer, &limits);
        (tree, node)
    }

    /// Every node's bounds except the label's own text, whose size follows
    /// the label.
    fn bounds(node: &layout::Node, depth: usize, out: &mut Vec<iced::Rectangle>) {
        out.push(node.bounds());
        if depth > 0 {
            for child in node.children() {
                bounds(child, depth - 1, out);
            }
        }
    }

    const LONG_STATUS: &str = "3 items selected in /home/someone/Pictures/Holidays/\
        2026/the-long-weekend-by-the-sea/originals, 4.2 GB in total";

    /// A status bar laid out over the software renderer.
    struct Status {
        element: Element<'static, ()>,
        tree: Tree,
        renderer: iced::Renderer,
        theme: Theme,
        cx: Chrome,
    }

    /// Where the two slots of a status bar ended up.
    struct Slots {
        start: iced::Rectangle,
        end: iced::Rectangle,
        /// The band's width between its two paddings.
        room: f32,
    }

    impl Status {
        fn new(
            mut t: Theme,
            cx: Chrome,
            start: impl Into<StatusSlot<'static, ()>>,
            end: impl Into<StatusSlot<'static, ()>>,
        ) -> Self {
            // iced's embedded face (the `fira-sans` dev feature), so the
            // widths do not depend on the fonts of the machine.
            t.typography.families.ui = "Fira Sans".to_owned();
            t.typography.families.mono = "Fira Sans".to_owned();
            let element = status_bar(&t, cx, start, end);
            Self {
                tree: Tree::new(element.as_widget()),
                element,
                renderer: headless(),
                theme: t,
                cx,
            }
        }

        fn lay_out(&mut self, width: f32) -> Slots {
            let limits = layout::Limits::new(iced::Size::ZERO, iced::Size::new(width, 600.0));
            let node = self
                .element
                .as_widget_mut()
                .layout(&mut self.tree, &self.renderer, &limits);
            // Column, band, row, then the two slots.
            let band = &node.children()[1];
            let row = &band.children()[0];
            let offset = |node: &layout::Node| node.bounds().position() - iced::Point::ORIGIN;
            let origin = offset(band) + offset(row);
            Slots {
                start: row.children()[0].bounds() + origin,
                end: row.children()[1].bounds() + origin,
                room: width - self.theme.sizes.popover_padding,
            }
        }

        /// The shortened text of the start (0) or end (1) slot, and its width.
        fn shown(&self, slot: usize) -> (String, f32) {
            // The containers round a slot share their content's tree.
            tab_bar::shown_title(&self.tree.children[1].children[slot])
        }

        /// The width of `text` set on one line as status bar text.
        fn line_width(&self, text: &str) -> f32 {
            let mut element: Element<'_, ()> = text::meta(&self.theme, self.cx, text)
                .wrapping(Wrapping::None)
                .shaping(iced::widget::text::Shaping::Advanced)
                .into();
            lay_out(&mut element, &self.renderer).1.size().width
        }
    }

    /// `shown` is a head of `whole` with one `…` after it.
    fn assert_cut(shown: &str, whole: &str) {
        assert_eq!(shown.matches('…').count(), 1, "{shown:?}");
        let head = shown.strip_suffix('…').expect("ends in an ellipsis");
        assert!(whole.starts_with(head) && head.len() > 5, "{shown:?}");
    }

    #[test]
    fn status_text_that_fits_is_unchanged() {
        for t in themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let mut bar = Status::new(t.clone(), cx, "12 items", "48 GB free");
                let slots = bar.lay_out(800.0);
                for (i, text) in ["12 items", "48 GB free"].into_iter().enumerate() {
                    let (shown, width) = bar.shown(i);
                    assert_eq!(shown, text);
                    assert!((width - bar.line_width(text)).abs() < 0.01);
                }
                let padding = bar.theme.sizes.popover_padding / 2.0;
                assert_eq!(slots.start.x, padding);
                assert!((slots.end.x + slots.end.width - (800.0 - padding)).abs() < 0.01);
            }
        }
    }

    #[test]
    fn status_text_that_does_not_fit_ends_in_one_ellipsis_inside_its_slot() {
        for t in themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let mut bar = Status::new(t.clone(), cx, LONG_STATUS, "48 GB free");
                let slots = bar.lay_out(400.0);
                let (shown, width) = bar.shown(0);
                assert_cut(&shown, LONG_STATUS);
                assert!(width <= slots.start.width, "{width} in {:?}", slots.start);
                let gap = bar.theme.sizes.pill_gap;
                assert!(slots.start.x + slots.start.width + gap <= slots.end.x + 0.01);
                // One line, so the band does not crop a second one.
                let size = bar.theme.typography.role(TypeRole::Meta).size;
                assert!(slots.start.height < 2.0 * size);
            }
        }
    }

    #[test]
    fn status_bar_end_slot_keeps_its_width() {
        let t = Theme::default();
        let cx = Chrome::Window;
        let meter = || {
            Element::from(
                row![
                    container(capacity_meter(&t, cx, 0.62)).width(t.sizes.meter_width),
                    text::meta(&t, cx, "48 GB free"),
                ]
                .spacing(t.sizes.pill_gap),
            )
        };
        let natural = Status::new(t.clone(), cx, "12 items", meter())
            .lay_out(400.0)
            .end;
        let kept = Status::new(t.clone(), cx, LONG_STATUS, meter())
            .lay_out(400.0)
            .end;
        assert!(natural.width > t.sizes.meter_width);
        assert_eq!(kept, natural);

        let mut bar = Status::new(t.clone(), cx, LONG_STATUS, "48 GB free");
        let slots = bar.lay_out(400.0);
        assert!((slots.end.width - bar.line_width("48 GB free")).abs() < 0.01);
    }

    #[test]
    fn status_text_follows_a_width_change() {
        let mut bar = Status::new(Theme::default(), Chrome::Window, LONG_STATUS, "48 GB free");
        bar.lay_out(400.0);
        let narrow = bar.shown(0).0;
        bar.lay_out(600.0);
        let wide = bar.shown(0).0;
        assert_cut(&wide, LONG_STATUS);
        assert!(wide.len() > narrow.len(), "{narrow:?} then {wide:?}");
        bar.lay_out(400.0);
        assert_eq!(bar.shown(0).0, narrow);
        bar.lay_out(2000.0);
        assert_eq!(bar.shown(0).0, LONG_STATUS);
    }

    #[test]
    fn status_bar_end_text_wider_than_the_bar_is_cut_and_the_start_gets_nothing() {
        let mut bar = Status::new(Theme::default(), Chrome::Window, "12 items", LONG_STATUS);
        let slots = bar.lay_out(400.0);
        let (shown, width) = bar.shown(1);
        assert_cut(&shown, LONG_STATUS);
        assert!(width <= slots.end.width);
        assert_eq!(slots.end.width, slots.room - bar.theme.sizes.pill_gap);
        assert_eq!(slots.start.width, 0.0);
    }

    /// Draws a status bar that has been laid out `width` wide, as pixels. A
    /// text that sets no color of its own is drawn in magenta.
    fn draw_status(bar: &mut Status, width: u32, ground: iced::Color) -> Vec<[u8; 4]> {
        let limits = layout::Limits::new(iced::Size::ZERO, iced::Size::new(width as f32, 600.0));
        let node = bar
            .element
            .as_widget_mut()
            .layout(&mut bar.tree, &bar.renderer, &limits);
        let size = iced::Size::new(width, node.size().height.ceil() as u32);
        let bounds = iced::Rectangle::with_size(node.size());
        iced::advanced::Renderer::reset(&mut bar.renderer, bounds);
        bar.element.as_widget().draw(
            &bar.tree,
            &mut bar.renderer,
            &iced::Theme::Dark,
            &renderer::Style {
                text_color: iced::Color::from_rgb8(255, 0, 255),
            },
            layout::Layout::new(&node),
            mouse::Cursor::Unavailable,
            &bounds,
        );
        let pixels = bar.renderer.screenshot(size, 1.0, ground);
        pixels.as_chunks::<4>().0.to_vec()
    }

    /// The pixels of the columns from `from` to `to`, under the top hairline.
    fn columns(pixels: &[[u8; 4]], width: usize, from: f32, to: f32) -> Vec<[u8; 4]> {
        pixels
            .chunks(width)
            .skip(2)
            .flat_map(|row| &row[from.ceil() as usize..to as usize])
            .copied()
            .collect()
    }

    fn distance(pixel: [u8; 4], color: midgard_theme::Color) -> u32 {
        [color.r, color.g, color.b]
            .iter()
            .zip(pixel)
            .map(|(want, got)| u32::from(want.abs_diff(got)))
            .sum()
    }

    #[test]
    fn status_text_is_drawn_in_the_tertiary_text_color() {
        for t in themes() {
            for cx in [Chrome::Shell, Chrome::Window] {
                let base = t.ground(cx).surface.base;
                let want = t.ground(cx).text.tertiary.over(base);
                let mut bar = Status::new(t.clone(), cx, "MMMMMMMM", "MMMMMMMM");
                let slots = bar.lay_out(400.0);
                let pixels = draw_status(&mut bar, 400, base.into_iced());
                let text_width = bar.line_width("MMMMMMMM");
                for x in [slots.start.x, slots.end.x] {
                    // The pixel furthest from the ground is inside a stroke.
                    let ink = columns(&pixels, 400, x, x + text_width)
                        .into_iter()
                        .max_by_key(|p| distance(*p, base))
                        .expect("pixels");
                    assert!(distance(ink, want) <= 6, "{} {cx:?}: {ink:?}", t.name);
                }
            }
        }
    }

    #[test]
    fn status_bar_clips_a_start_element_to_its_slot() {
        let t = Theme::default();
        let cx = Chrome::Window;
        let base = t.ground(cx).surface.base;
        // One line that runs far past its slot, and an empty end element that
        // nothing else draws over.
        let start = Element::from(text::meta(&t, cx, LONG_STATUS).wrapping(Wrapping::None));
        let end = Element::from(Space::new().width(150.0));
        let mut bar = Status::new(t, cx, start, end);
        let slots = bar.lay_out(400.0);
        let pixels = draw_status(&mut bar, 400, base.into_iced());
        let bare = |p: &[u8; 4]| distance(*p, base) <= 6;
        let inside = columns(
            &pixels,
            400,
            slots.start.x,
            slots.start.x + slots.start.width,
        );
        assert!(!inside.iter().all(bare));
        let past = columns(&pixels, 400, slots.end.x, slots.end.x + slots.end.width);
        assert!(past.iter().all(bare));
    }

    #[test]
    fn status_text_stays_on_one_line() {
        let mut bar = Status::new(Theme::default(), Chrome::Window, "two\nlines", "");
        bar.lay_out(400.0);
        assert_eq!(bar.shown(0).0, "two lines");
    }

    #[test]
    fn bare_icon_item_is_an_84px_target_that_nothing_moves() {
        let renderer = headless();
        for t in themes() {
            let frame = style::container::focus_frame_padding(&t);
            // Frame (outset themes only), button, centring box, column,
            // then the icon and the label block.
            let depth = if frame > 0.0 { 4 } else { 3 };
            let mut first = None;
            for (label, hovered, focused) in [
                ("Lock", false, false),
                ("Lock", true, false),
                ("Lock", false, true),
                ("Lock", true, true),
                (LONG_LABEL, true, false),
            ] {
                let mut item = bare_icon_item(
                    &t,
                    Chrome::Shell,
                    Icon::Lock,
                    label,
                    hovered,
                    focused,
                    Some(()),
                );
                let (_, node) = lay_out(&mut item, &renderer);
                let target = t.sizes.bare_icon_target;
                assert_eq!(
                    node.size(),
                    iced::Size::new(target + 2.0 * frame, target + 2.0 * frame)
                );
                let button = if frame > 0.0 {
                    &node.children()[0]
                } else {
                    &node
                };
                assert_eq!(button.size(), iced::Size::new(target, target));

                // Icon over label block, centred in the target.
                let centring = &button.children()[0];
                let column = &centring.children()[0];
                let offset = centring.bounds().position() - iced::Point::ORIGIN;
                let column_box = column.bounds() + offset;
                assert_eq!(column_box.center(), iced::Point::new(42.0, 42.0));
                let icon = column.children()[0].bounds();
                assert_eq!(icon.width, t.sizes.icon_bare);
                assert_eq!(icon.center_x(), column.size().width / 2.0);

                let mut all = Vec::new();
                bounds(&node, depth, &mut all);
                assert_eq!(
                    first.get_or_insert_with(|| all.clone()),
                    &all,
                    "layout moved for {label:?} {hovered} {focused}"
                );
            }
        }
    }

    /// Draws the item on a black ground and returns the pixel at `(x, y)`.
    fn pixel(t: &Theme, focused: bool, x: u32, y: u32) -> [u8; 4] {
        let mut renderer = headless();
        let mut item = bare_icon_item(
            t,
            Chrome::Shell,
            Icon::Lock,
            "Lock",
            false,
            focused,
            Some(()),
        );
        let (tree, node) = lay_out(&mut item, &renderer);
        let size = node.size();
        item.as_widget().draw(
            &tree,
            &mut renderer,
            &iced::Theme::Dark,
            &renderer::Style {
                text_color: iced::Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &iced::Rectangle::with_size(size),
        );
        let size = iced::Size::new(size.width as u32, size.height as u32);
        let rgba = renderer.screenshot(size, 1.0, iced::Color::BLACK);
        let at = ((y * size.width + x) * 4) as usize;
        rgba[at..at + 4].try_into().expect("four channels")
    }

    #[test]
    fn bare_icon_item_shows_exactly_one_ring_when_focused() {
        const GROUND: [u8; 4] = [0, 0, 0, 255];
        for t in themes() {
            let ring = t.ground(Chrome::Shell).interaction.focus.into_iced();
            let ring = ring.into_rgba8();
            let frame = style::container::focus_frame_padding(&t) as u32;
            let middle = t.sizes.bare_icon_target as u32 / 2 + frame;
            // The top edge of the item, and the top edge of the target.
            let outer = pixel(&t, true, middle, 0);
            let inner = pixel(&t, true, middle, frame);
            assert_eq!(outer, ring, "{t:?}");
            if frame > 0 {
                assert_eq!(inner, GROUND, "a second ring inside the target");
            }
            assert_eq!(pixel(&t, false, middle, 0), GROUND);
            assert_eq!(pixel(&t, false, middle, frame), GROUND);
        }
    }

    // -- icons over a wallpaper ---------------------------------------------

    const WALLPAPER: iced::Size = iced::Size::new(800.0, 600.0);

    /// Draws a wallpaper that is `left` on one half and `right` on the
    /// other, under a lock scrim and, with `band`, under [`top_scrim`].
    fn draw_wallpaper(
        t: &Theme,
        kind: style::container::ScrimKind,
        (left, right): (iced::Color, iced::Color),
        band: bool,
    ) -> Vec<u8> {
        let half = |color: iced::Color| {
            container(Space::new())
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style::from(color))
        };
        let mut layers = iced::widget::stack![
            iced::widget::row![half(left), half(right)],
            container(Space::new())
                .width(Fill)
                .height(Fill)
                .style(style::container::scrim(t, Chrome::Shell, kind)),
        ];
        if band {
            layers = layers.push(top_scrim(t, Chrome::Shell));
        }
        let mut screen: Element<'_, ()> = layers.into();
        let mut renderer = headless();
        let (tree, node) = lay_out(&mut screen, &renderer);
        assert_eq!(node.size(), WALLPAPER);
        screen.as_widget().draw(
            &tree,
            &mut renderer,
            &iced::Theme::Dark,
            &renderer::Style {
                text_color: iced::Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &iced::Rectangle::with_size(WALLPAPER),
        );
        renderer.screenshot(iced::Size::new(800, 600), 1.0, iced::Color::BLACK)
    }

    fn at(rgba: &[u8], x: usize, y: usize) -> midgard_theme::Color {
        let i = (y * WALLPAPER.width as usize + x) * 4;
        midgard_theme::Color::rgb(rgba[i], rgba[i + 1], rgba[i + 2])
    }

    fn contrast(fg: midgard_theme::Color, bg: midgard_theme::Color) -> f64 {
        let (a, b) = (fg.over(bg).relative_luminance(), bg.relative_luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn bare_icons_on_the_top_scrim_clear_three_to_one_on_any_wallpaper() {
        use iced::Color;
        use style::container::ScrimKind::{LockAwake, LockRest};
        for t in themes() {
            let g = t.ground(Chrome::Shell);
            let first = t.sizes.popover_padding as usize;
            let item = t.sizes.bare_icon_target + 2.0 * style::container::focus_frame_padding(&t);
            let last = first + item as usize - 1;
            for kind in [LockRest, LockAwake] {
                for wallpaper in [
                    (Color::WHITE, Color::WHITE),
                    (Color::BLACK, Color::BLACK),
                    (Color::WHITE, Color::BLACK),
                ] {
                    let drawn = draw_wallpaper(&t, kind, wallpaper, true);
                    for (x, y) in [(200, first), (200, last), (600, first), (600, last)] {
                        let under = at(&drawn, x, y);
                        for (role, tint) in [
                            ("text.tertiary", g.text.tertiary),
                            ("interaction.accent_text", g.interaction.accent_text),
                        ] {
                            let ratio = contrast(tint, under);
                            assert!(
                                ratio >= 3.0,
                                "{role} is {ratio:.2}:1 on {under:?}, {kind:?}, {wallpaper:?}, \
                                 at {x},{y}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_top_scrim_changes_nothing_below_its_band() {
        use style::container::ScrimKind::{LockAwake, LockRest};
        let wallpaper = (iced::Color::WHITE, iced::Color::BLACK);
        for t in themes() {
            let item = t.sizes.bare_icon_target + 2.0 * style::container::focus_frame_padding(&t);
            let end = 2 * (t.sizes.popover_padding + item) as usize;
            for kind in [LockRest, LockAwake] {
                let with = draw_wallpaper(&t, kind, wallpaper, true);
                let without = draw_wallpaper(&t, kind, wallpaper, false);
                let below = end * WALLPAPER.width as usize * 4;
                assert!(with[below..] == without[below..], "{kind:?}");
            }
        }
    }

    /// The pixels of a notification card with `last` as its bottom child.
    fn card_pixels(t: &Theme, cx: Chrome, last: Element<'static, ()>) -> Vec<u8> {
        use iced::advanced::{renderer, Layout, Renderer as _};
        use iced::{mouse, Rectangle, Size};

        let body = iced::widget::Space::new().width(Fill).height(80);
        let card = container(iced::widget::column![body, last])
            .style(style::container::notification_card(t, cx, 1.0))
            .width(CARD.0);
        let room = Size::new(CARD.0 as f32, CARD.1 as f32);
        let mut app = testing::App::new(room, card);
        app.renderer.reset(Rectangle::with_size(room));
        app.element.as_widget().draw(
            &app.tree,
            &mut app.renderer,
            &iced::Theme::Dark,
            &renderer::Style {
                text_color: iced::Color::WHITE,
            },
            Layout::new(&app.node),
            mouse::Cursor::Unavailable,
            &Rectangle::with_size(room),
        );
        iced::advanced::renderer::Headless::screenshot(
            &mut app.renderer,
            Size::new(CARD.0, CARD.1),
            1.0,
            iced::Color::BLACK,
        )
    }

    /// Width and height of the card in [`card_pixels`]: an 80 px body over
    /// the 3 px rule.
    const CARD: (u32, u32) = (300, 83);

    /// The pixels the life rule changes on the card, as `(x, y)`.
    fn rule_pixels(t: &Theme, cx: Chrome, value: f32) -> Vec<(u32, u32)> {
        let space = iced::widget::Space::new()
            .width(Fill)
            .height(t.sizes.life_rule);
        let bare = card_pixels(t, cx, space.into());
        let ruled = card_pixels(t, cx, life_rule(t, cx, value, 1.0));
        bare.chunks(4)
            .zip(ruled.chunks(4))
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| (i as u32 % CARD.0, i as u32 / CARD.0))
            .collect()
    }

    #[test]
    fn life_rule_stays_inside_a_rounded_cards_corners() {
        for mode in [Mode::Light, Mode::Dark] {
            let t = Theme::classic(mode);
            let r = t.geometry.radius.card;
            assert!(r > 0.0);
            for value in [1.0, 0.98, 0.5, 0.02, 0.0] {
                let drawn = rule_pixels(&t, Chrome::Shell, value);
                assert!(!drawn.is_empty(), "{value}: no rule drawn");
                for (x, y) in drawn {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    // Distance past the corner circle's centre, towards the corner.
                    let dx = (r - px).max(px - (CARD.0 as f32 - r)).max(0.0);
                    let dy = (py - (CARD.1 as f32 - r)).max(0.0);
                    assert!(
                        dx.hypot(dy) <= r,
                        "{mode:?} at {value}: ({x}, {y}) is outside the card"
                    );
                }
            }
        }
    }

    #[test]
    fn life_rule_spans_a_square_card_edge_to_edge() {
        let t = Theme::index(Mode::Light);
        assert_eq!(t.geometry.radius.card, 0.0);
        let drawn = rule_pixels(&t, Chrome::Shell, 0.5);
        for y in CARD.1 - 3..CARD.1 {
            assert!(drawn.contains(&(0, y)), "no rule at the left edge, row {y}");
            assert!(
                drawn.contains(&(CARD.0 - 1, y)),
                "no track at the right edge, row {y}"
            );
        }
    }
}
