//! Container styles: the surfaces everything else sits on.
//!
//! `container::Style` in iced 0.14 has no `Status` — a container is never
//! hovered or pressed — so these closures take only `&iced::Theme`.
//! Every helper sets `text_color`, which iced propagates as the default
//! text color for the container's descendants: put content on a surface
//! and it comes out in that ground's `text.primary` without further
//! ceremony.
//!
//! Every helper takes the [`Chrome`] it sits in. Shell chrome (the panel,
//! popovers, toasts, scrims) passes [`Chrome::Shell`]; an app window passes
//! [`Chrome::Window`]. The shell is no longer always dark: Index's shell is
//! light in light mode.

use iced::widget::container::Style;
use iced::{Background, Border};
use midgard_theme::{Chrome, Color, Ground, Theme};

use crate::convert::{ColorExt, GradientExt};

/// A borderless rounded rectangle with a background and inherited text color.
fn filled(background: iced::Color, text: iced::Color, radius: f32) -> Style {
    Style {
        text_color: Some(text),
        background: Some(Background::Color(background)),
        border: super::border_none(radius),
        ..Style::default()
    }
}

/// The ground itself, edge to edge (no rounding): `surface.base` with
/// `text.primary`. A shell surface in [`Chrome::Shell`], a window's
/// background in [`Chrome::Window`]. (v1 called the shell case
/// `ink_surface`.)
pub fn surface(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.surface.base.into_iced();
    let text = g.text.primary.into_iced();
    move |_| filled(background, text, 0.0)
}

/// An application window: `surface.base` at `radius.window` with
/// `text.primary`, outlined and shadowed by the ground's `window`
/// elevation level (spec section 3.4; usually none, because niri draws the
/// window border).
pub fn window(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    // Every value is resolved here, once, and the closure below captures
    // plain locals. Reading `t.*` inside a `move` closure instead would be
    // an E0700 lifetime capture error.
    let g = t.ground(cx);
    let background = g.surface.base.into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.window;
    let border = super::elevation_outline(t, g.elevation.window, radius);
    let border = super::border_over(border, background);
    let shadow = super::elevation_shadow(g.elevation.window);
    move |_| Style {
        border,
        shadow,
        ..filled(background, text, radius)
    }
}

/// The window status bar's band: no fill, no shadow (it is ambient chrome
/// on the window's own surface, not a raised [`card`]). It paints nothing
/// itself; the style carries the window's *inner* bottom radius
/// (`radius.window`, less the [`window`] elevation outline's
/// `stroke.hairline` when that outline is visible, floored at 0) so a
/// consumer
/// that gives the band a fill gets corners matching the window. Top
/// corners stay square because the band's top edge is a hairline. Text is
/// `text.tertiary`.
pub fn status_bar(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let text = t.ground(cx).text.tertiary.into_iced();
    let radius = status_bar_corner_radius(t, cx);
    move |_| Style {
        text_color: Some(text),
        border: Border {
            radius: iced::border::bottom(radius),
            ..Border::default()
        },
        ..Style::default()
    }
}

/// The bottom-corner radius [`status_bar`] uses; split out so it is testable.
///
/// [`window`] draws only the elevation outline (niri draws the real window
/// border), so the inner radius is the window radius less that outline,
/// and the full window radius when the theme has no outline.
pub(crate) fn status_bar_corner_radius(t: &Theme, cx: Chrome) -> f32 {
    let outline = if t.ground(cx).elevation.window.outline.a > 0 {
        t.geometry.stroke.hairline
    } else {
        0.0
    };
    (t.geometry.radius.window - outline).max(0.0)
}

/// A card at `radius.card`: `surface.raised` (spec section 3.1 lists cards
/// there) with `text.primary`, outlined in `rule.hairline` at
/// `stroke.hairline` ("card outlines", spec 3.1) and no shadow. The
/// outline is what separates a flat card from its ground, since `raised`
/// can equal `base` (Classic). Shadows belong to true overlays; a floating
/// notification card is [`notification_card`], a dialog
/// [`crate::style::dialog::surface`].
pub fn card(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.surface.raised.into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.card;
    let outline = super::border_over(
        Border {
            color: g.rule.hairline.into_iced(),
            width: t.geometry.stroke.hairline,
            radius: radius.into(),
        },
        background,
    );
    move |_| Style {
        border: outline,
        ..filled(background, text, radius)
    }
}

/// The translucent panel scrim at `radius.control` — the bar's islands.
/// The wallpaper shows through; text is the ground's `text.primary`, which
/// reads on a scrim made of that ground's `scrim.tint`.
pub fn translucent_panel(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let scrim = g.scrim.translucent_panel.into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.control;
    move |_| filled(scrim, text, radius)
}

/// The floating ledger bar: one solid `surface.base` shape at
/// `radius.control`, inset from the screen edge
/// (`sizes.panel_margin_ledger` / `panel_margin_ledger_top`), with
/// `text.primary`, no border or shadow. [`translucent_panel`] is its
/// translucent islands counterpart.
pub fn bar_pill(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.surface.base.into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.control;
    move |_| filled(background, text, radius)
}

/// A popover or a menu: `surface.raised` at `radius.popover` with
/// `text.primary`, outlined and shadowed by the ground's `popover` elevation
/// level. On a dark ground, a level with no outline gets an edge in
/// `rule.hairline` at `stroke.hairline`, laid over the surface.
pub fn popover(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.surface.raised.into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.popover;
    let border = super::overlay_edge(t, g, g.elevation.popover, radius);
    let border = super::border_over(border, background);
    let shadow = super::elevation_shadow(g.elevation.popover);
    move |_| Style {
        border,
        shadow,
        ..filled(background, text, radius)
    }
}

/// An inset tile at `radius.tile`: a `surface.sunken` recess inside a
/// surface (the quick-settings popover's media row, a settings group). It
/// never casts a shadow and never goes solid, so it reads as a recess, not
/// a floating layer.
pub fn tile(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.surface.sunken.into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.tile;
    move |_| filled(background, text, radius)
}

/// The missing-app-icon tile in the launcher's grid layout (style guide §7,
/// "Launcher (grid)"): a `fill.default` square at `radius.tile`, with
/// `text.primary` as the inherited text color. It stands in for an app
/// whose desktop entry names no icon, or names one that does not resolve.
///
/// The glyph inside is [`crate::icon::Icon::LayoutGrid`]; draw it with
/// [`crate::icon::icon`] tinted `text.primary`, or
/// `interaction.on_selection` on a selected tile (an `Svg`'s tint can't ride
/// a container style). Size the container square at
/// `sizes.launcher_tile_icon`, so a placeholder takes exactly the space a
/// real icon would. It uses `fill.default` rather than [`tile`]'s recess so
/// the placeholder still reads as a solid shape next to real app icons.
pub fn icon_placeholder(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.fill.default.into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.tile;
    move |_| filled(background, text, radius)
}

/// How things are, for a [`banner`] and [`crate::widget::banner()`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BannerStatus {
    /// Something to know.
    Info,
    /// Something worked.
    Success,
    /// Something needs attention.
    Warning,
    /// Something failed.
    Danger,
}

impl BannerStatus {
    /// The status role of the ground.
    pub(crate) fn color(self, t: &Theme, cx: Chrome) -> midgard_theme::Color {
        let status = &t.ground(cx).status;
        match self {
            BannerStatus::Info => status.info,
            BannerStatus::Success => status.success,
            BannerStatus::Warning => status.warning,
            BannerStatus::Danger => status.danger,
        }
    }
}

/// The ground of a message inside a page: `surface.raised` with
/// `text.primary`, at `radius.inset`, outlined in the status color at
/// `stroke.hairline`. No shadow: a banner is not an overlay. Use
/// [`crate::widget::banner()`], which adds the status icon, so that the
/// status does not show by color alone.
pub fn banner(
    t: &Theme,
    cx: Chrome,
    status: BannerStatus,
) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.surface.raised.into_iced();
    let text = g.text.primary.into_iced();
    let border = super::border_over(
        Border {
            color: status.color(t, cx).into_iced(),
            width: t.geometry.stroke.hairline,
            radius: t.geometry.radius.inset.into(),
        },
        background,
    );
    move |_| Style {
        text_color: Some(text),
        background: Some(Background::Color(background)),
        border,
        ..Style::default()
    }
}

/// An inset panel: [`tile`]'s exact recipe at `radius.inset` — the
/// window-scale recessed panel (a sidebar's places column, a header or
/// trash toolbar, a confirm strip).
pub fn inset(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.surface.sunken.into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.inset;
    move |_| filled(background, text, radius)
}

/// The urgent card (concept 10b): [`card`] plus the accent ring
/// ([`crate::style::accent_ring`]) — "a ring and no life rule" (no
/// vibrating or pulsing animation; the ring alone signals urgency).
pub fn card_urgent(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.surface.raised.into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.card;
    let ring = super::border_over(super::accent_ring(t, cx, radius), background);
    move |_| Style {
        border: ring,
        ..filled(background, text, radius)
    }
}

/// A keycap chip — the `↵`/`⇥` hints shown on nearly every concept screen:
/// `fill.subtle` background with a `fill.default` outline at
/// `stroke.hairline`, `text.secondary`, at `radius.tile` (spec section 3.3
/// lists keycaps under `radius.tile`). The mono font at the `keycap` type
/// role is the consumer's job.
pub fn keycap(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let radius = t.geometry.radius.tile;
    let border_width = t.geometry.stroke.hairline;
    let (background, outline, text) = (g.fill.subtle, g.fill.default, g.text.secondary);
    let background = background.into_iced();
    let border = super::border_over(
        Border {
            color: outline.into_iced(),
            width: border_width,
            radius: radius.into(),
        },
        background,
    );
    move |_| Style {
        text_color: Some(text.into_iced()),
        background: Some(Background::Color(background)),
        border,
        ..Style::default()
    }
}

/// A badge — unread counts and similar tiny indicators:
/// `interaction.active` with `interaction.on_active` at `radius.control`
/// (the same "live" recipe as [`crate::style::button::active`]).
pub fn badge(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.interaction.active.into_iced();
    let text = g.interaction.on_active.into_iced();
    let radius = t.geometry.radius.control;
    move |_| filled(background, text, radius)
}

/// The state of one column in a strip of niri columns, drawn as a [`dash`]
/// or as a part of the panel's braid ([`crate::style::braid`]). Exactly one
/// column is [`DashState::Focused`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashState {
    /// An on-screen, unfocused column.
    Rest,
    /// The focused column — solid `text.primary` (the strip's documented
    /// exception to "active = live", see [`dash`]), and widened by the
    /// consumer (`sizes.dash_width_focused`).
    Focused,
    /// An off-screen column, shown as a stub at either end of the strip.
    Stub,
}

impl DashState {
    /// The text role that draws this state. The one mapping behind [`dash`]
    /// and [`crate::style::braid`], so they cannot drift apart.
    pub(crate) fn role(self, g: &Ground) -> Color {
        match self {
            DashState::Rest => g.text.placeholder,
            DashState::Focused => g.text.primary,
            DashState::Stub => g.text.disabled,
        }
    }
}

/// One minimap dash: a tiny mark sitting directly on the bar, at
/// `radius.indicator`.
///
/// **Documented exception to the one rule.** On the column strip the
/// focused dash is a solid `text.primary` mark, not `interaction.active`
/// (concept listing 2a, Jordan's decision 2026-07-31). Rest dashes are
/// `text.placeholder` and stubs `text.disabled`.
///
/// Geometry — height, per-state widths, and the gap between dashes — comes
/// from the `sizes.dash_*` sizes; the consumer sets them on the container.
/// A dash carries no text, so no `text_color` is set.
pub fn dash(t: &Theme, cx: Chrome, state: DashState) -> impl Fn(&iced::Theme) -> Style + Clone {
    let fill = state.role(t.ground(cx)).into_iced();
    let radius = t.geometry.radius.indicator;
    move |_| Style {
        background: Some(Background::Color(fill)),
        border: super::border_none(radius),
        ..Style::default()
    }
}

/// Which state one Claude Code session is in, as shown by its semaphore
/// dot on the panel. Exactly five, mutually exclusive.
///
/// The two "still running" states ([`SessionStatus::Working`] and
/// [`SessionStatus::Subagents`]) are the ones the consumer breathes
/// ([`crate::motion::breath`]); the other three are steady (pass
/// `breath = 1.0`). **Movement on the bar always means work in progress.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionStatus {
    /// Claude is generating. `status.warning`, breathing.
    Working,
    /// Subagents are running under this session. `status.info`, breathing.
    Subagents,
    /// Blocked on you — a prompt, a permission, a question.
    /// `status.danger`, steady.
    Attention,
    /// Finished; the output is awaiting review. `status.success`, steady.
    Done,
    /// The session is open and nothing is happening. A hollow
    /// `text.tertiary` ring, steady.
    Idle,
}

impl SessionStatus {
    /// The status role that draws this state, or `None` for idle, which has
    /// no hue and takes a neutral, hollow form. The one mapping behind
    /// [`status_dot`] and [`crate::style::agent`], so they cannot drift
    /// apart.
    pub(crate) fn role(self, g: &Ground) -> Option<Color> {
        match self {
            SessionStatus::Working => Some(g.status.warning),
            SessionStatus::Subagents => Some(g.status.info),
            SessionStatus::Attention => Some(g.status.danger),
            SessionStatus::Done => Some(g.status.success),
            SessionStatus::Idle => None,
        }
    }
}

/// One session-status semaphore dot at `radius.indicator`, in the
/// [`SessionStatus`]'s role at `breath` opacity, with the spec section 3.1
/// mapping: working → `status.warning`, subagents → `status.info`,
/// attention → `status.danger`, done → `status.success`, idle → a hollow
/// ring in `text.tertiary`, `stroke.ring` wide. The ring keeps idle apart
/// from done even where the two hues are close. Status roles are marks
/// only: they never fill a control.
///
/// `breath` is the dot's opacity multiplier in `0.0..=1.0` — the consumer
/// feeds it from [`crate::motion::breath`] for the two running states and
/// passes `1.0` for the three steady ones. It's clamped here (a non-finite
/// value reads as `1.0`): one overshooting animation frame should be a dot
/// that looks right, not a rendering artifact.
///
/// The dot's diameter is the consumer's job: `sizes.dash_height` square.
///
/// ```no_run
/// use midgard::style::container::{status_dot, SessionStatus};
/// use midgard::{Chrome, Theme};
/// use iced::widget::{container, Space};
///
/// let t = Theme::default();
/// let dot: iced::widget::Container<'_, ()> = container(Space::new())
///     .style(status_dot(&t, Chrome::Shell, SessionStatus::Attention, 1.0))
///     .width(t.sizes.dash_height)
///     .height(t.sizes.dash_height);
/// ```
pub fn status_dot(
    t: &Theme,
    cx: Chrome,
    status: SessionStatus,
    breath: f32,
) -> impl Fn(&iced::Theme) -> Style + Clone {
    // Every value is copied into a local *before* the `move` closure: reading
    // `t.*` inside the closure body would be the E0700 lifetime-capture error.
    let g = t.ground(cx);
    let breath = super::clamp_alpha(breath);
    let radius = t.geometry.radius.indicator;
    let (background, border) = match status.role(g) {
        None => (
            None,
            Border {
                color: g.text.tertiary.with_opacity(breath),
                width: t.geometry.stroke.ring,
                radius: radius.into(),
            },
        ),
        Some(fill) => (
            Some(Background::Color(fill.with_opacity(breath))),
            super::border_none(radius),
        ),
    };
    move |_| Style {
        background,
        border,
        ..Style::default()
    }
}

/// What an [`indicator`] dot says (spec section 6.2): one of the four status
/// roles, or one of the three free category slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Indicator {
    Info,
    Success,
    Warning,
    Danger,
    /// `category.c1`..`c3`. A number outside `1..=3` clamps to the nearest
    /// slot, so a stray index shows a dot rather than panicking.
    Category(u8),
}

/// A solid indicator dot: the role's color at `radius.indicator`. Status
/// roles for [`Indicator::Info`] to [`Indicator::Danger`], `category.c*` for
/// [`Indicator::Category`]. A dot only marks: put the meaning in nearby
/// text as well, never in the color alone. The diameter is the caller's
/// job (`sizes.dash_height` square, as for [`status_dot`]).
pub fn indicator(t: &Theme, cx: Chrome, kind: Indicator) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let fill = match kind {
        Indicator::Info => g.status.info,
        Indicator::Success => g.status.success,
        Indicator::Warning => g.status.warning,
        Indicator::Danger => g.status.danger,
        Indicator::Category(n) => match n {
            0 | 1 => g.category.c1,
            2 => g.category.c2,
            _ => g.category.c3,
        },
    }
    .into_iced();
    let radius = t.geometry.radius.indicator;
    move |_| Style {
        background: Some(Background::Color(fill)),
        border: super::border_none(radius),
        ..Style::default()
    }
}

/// The space [`focus_frame`] reserves round its content: `ring_offset +
/// ring` when the ring is outset (`ring_offset > 0`), else nothing. The
/// reserve is the same focused or not, so focus never shifts the layout.
pub fn focus_frame_padding(t: &Theme) -> f32 {
    let stroke = t.geometry.stroke;
    if stroke.ring_offset > 0.0 {
        stroke.ring_offset + stroke.ring
    } else {
        0.0
    }
}

/// The outset focus ring: when `focused` and `stroke.ring_offset > 0`, an
/// `interaction.focus` border at `stroke.ring` round the container, with
/// `ring_offset` of clear space between it and the content. Otherwise it
/// draws nothing (a non-positive offset means the ring sits inside the
/// widget, drawn by its own style through [`super::focus_border`]).
/// Pair with [`focus_frame_padding`]; [`crate::widget::focus_frame`] does.
pub fn focus_frame(t: &Theme, cx: Chrome, focused: bool) -> impl Fn(&iced::Theme) -> Style + Clone {
    focus_frame_round(t, cx, focused, t.geometry.radius.control)
}

/// [`focus_frame`] for content whose own corner radius is not
/// `radius.control`.
pub(crate) fn focus_frame_round(
    t: &Theme,
    cx: Chrome,
    focused: bool,
    content_radius: f32,
) -> impl Fn(&iced::Theme) -> Style + Clone {
    let stroke = t.geometry.stroke;
    let color = t.ground(cx).interaction.focus.into_iced();
    // Round the ring outward from the content radius by the space it adds.
    let radius = content_radius + focus_frame_padding(t);
    let border = if focused && stroke.ring_offset > 0.0 {
        Border {
            color,
            width: stroke.ring,
            radius: radius.into(),
        }
    } else {
        super::border_none(radius)
    };
    move |_| Style {
        border,
        ..Style::default()
    }
}

/// One pane of a split view. It draws nothing, so the ground shows through and
/// a rounded window keeps its corners. It sets the text color that its content
/// inherits: `text.primary` in the pane with the keyboard focus, and
/// `text.secondary` in any other. There is no ring around a pane.
///
/// This reaches only text without a color of its own. A list row sets its own,
/// so build the content of the pane with
/// [`crate::style::pane_grid::PaneTheme`] too.
/// [`crate::widget::split_view`] does both. In a `pane_grid` of your own, put
/// a `container` with this style inside the `pane_grid::Content`: iced ignores
/// the text color of `Content::style`.
pub fn pane(t: &Theme, cx: Chrome, focused: bool) -> impl Fn(&iced::Theme) -> Style + Clone {
    let tiers = &t.ground(cx).text;
    let text = if focused {
        tiers.primary
    } else {
        tiers.secondary
    }
    .into_iced();
    move |_| Style {
        text_color: Some(text),
        ..Style::default()
    }
}

/// A tooltip: `surface.raised` at `radius.tile` with `text.primary`,
/// outlined and shadowed by the ground's `popover` elevation level.
pub fn tooltip(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.surface.raised.into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.tile;
    let border = super::elevation_outline(t, g.elevation.popover, radius);
    let border = super::border_over(border, background);
    let shadow = super::elevation_shadow(g.elevation.popover);
    move |_| Style {
        border,
        shadow,
        ..filled(background, text, radius)
    }
}

/// Which wallpaper scrim [`scrim`] paints — one variant per scrim role.
/// The image behind never changes between shell states; only this overlay
/// does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrimKind {
    /// Boot splash (`scrim.boot`, the heaviest flat scrim).
    Boot,
    /// Shutdown/reboot confirmation (`scrim.shutdown`).
    Shutdown,
    /// The lock/greeter after waking (`scrim.lock_awake`, flat).
    LockAwake,
    /// The lock/greeter at rest (`scrim.lock_rest`) — the one *gradient*
    /// among these kinds, three stops at 0, 0.34 and 1.
    LockRest,
    /// Behind the launcher (`scrim.launcher`).
    Launcher,
    /// Behind the workspace overview (`scrim.overview`).
    Overview,
    /// Behind the capture selection UI (`scrim.capture`).
    Capture,
    /// Behind a modal dialog (`scrim.modal`).
    Modal,
    /// The bar's translucent island fill (`scrim.translucent_panel`) — as a
    /// full-bleed layer; the shaped version is [`translucent_panel`].
    TranslucentPanel,
    /// Content-region dimming inside an editor (`scrim.canvas`).
    Canvas,
}

/// A wallpaper scrim as a full-bleed container: the [`ScrimKind`]'s fill
/// (the ground's `scrim.tint` at that scrim's alpha) edge to edge, with
/// the ground's `text.primary` for anything sitting on it. Shell scrims
/// pass [`Chrome::Shell`].
///
/// [`ScrimKind::LockRest`] is the one gradient [`ScrimKind`]: its
/// CSS-convention angle maps straight onto iced's radians (see
/// [`crate::convert::GradientExt`]).
pub fn scrim(t: &Theme, cx: Chrome, kind: ScrimKind) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let s = g.scrim;
    let text = g.text.primary.into_iced();
    let background = match kind {
        ScrimKind::Boot => Background::Color(s.boot.into_iced()),
        ScrimKind::Shutdown => Background::Color(s.shutdown.into_iced()),
        ScrimKind::LockAwake => Background::Color(s.lock_awake.into_iced()),
        ScrimKind::LockRest => Background::Gradient(s.lock_rest.into_iced()),
        ScrimKind::Launcher => Background::Color(s.launcher.into_iced()),
        ScrimKind::Overview => Background::Color(s.overview.into_iced()),
        ScrimKind::Capture => Background::Color(s.capture.into_iced()),
        ScrimKind::Modal => Background::Color(s.modal.into_iced()),
        ScrimKind::TranslucentPanel => Background::Color(s.translucent_panel.into_iced()),
        ScrimKind::Canvas => Background::Color(s.canvas.into_iced()),
    };
    move |_| Style {
        text_color: Some(text),
        background: Some(background),
        border: super::border_none(0.0),
        ..Style::default()
    }
}

/// The band behind bare icons at the top edge of a wallpaper, laid over
/// [`ScrimKind::LockRest`] or [`ScrimKind::LockAwake`]: `scrim.boot` from the
/// top to the middle, then a fade to nothing at the bottom.
///
/// `scrim.boot` is the lightest scrim role that gives `text.tertiary` 3:1
/// over both, on any wallpaper, in the built-in themes.
/// [`crate::widget::top_scrim`] gives the band its height.
pub fn top_scrim(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let text = g.text.primary.into_iced();
    let solid = g.scrim.boot;
    let fade = iced::gradient::Linear::new(iced::Degrees(180.0))
        .add_stop(0.0, solid.into_iced())
        .add_stop(0.5, solid.into_iced())
        .add_stop(1.0, solid.with_alpha(0).into_iced());
    move |_| Style {
        text_color: Some(text),
        background: Some(Background::Gradient(iced::Gradient::Linear(fade))),
        border: super::border_none(0.0),
        ..Style::default()
    }
}

/// A disc: [`tile`]'s recess at `radius.avatar` — the avatar-initials disc
/// on the lock screen and greeter. Size it square with `sizes.avatar_lock`.
pub fn disc(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.surface.sunken.into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.avatar;
    move |_| filled(background, text, radius)
}

/// A static chip at `radius.control` for non-interactive readouts — the
/// ledger bar's clock, a static tag: `fill.default` (spec section 3.1:
/// "chips") pre-composited over `surface.base` with `Color::over`, so the
/// chip is opaque, with `text.primary`. No hover or press states.
pub fn chip(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let g = t.ground(cx);
    let background = g.fill.default.over(g.surface.base).into_iced();
    let text = g.text.primary.into_iced();
    let radius = t.geometry.radius.control;
    move |_| filled(background, text, radius)
}

/// The notification card (style guide §8) at `alpha` opacity:
/// `surface.raised` at `radius.card` with `text.primary`, outlined and
/// shadowed by the ground's `overlay` elevation level, with every color —
/// the shadow's included — alpha-scaled by `alpha`.
///
/// The scaling exists because iced 0.14 has no subtree opacity: a toast
/// fading in or out must scale the alpha of every color it paints. Content
/// *inside* the card fades the same way — scale its colors with
/// [`crate::convert::ColorExt::with_opacity`] using the same `alpha`,
/// typically [`crate::motion::toast_alpha`]'s output.
///
/// `alpha` is clamped to `0.0..=1.0` (a non-finite value reads as `1.0`).
pub fn notification_card(
    t: &Theme,
    cx: Chrome,
    alpha: f32,
) -> impl Fn(&iced::Theme) -> Style + Clone {
    let alpha = super::clamp_alpha(alpha);
    let g = t.ground(cx);
    let background = g.surface.raised.with_opacity(alpha);
    let text = g.text.primary.with_opacity(alpha);
    let radius = t.geometry.radius.card;
    // The tint is made from the colors before the fade, then faded as one.
    let border = super::elevation_outline(t, g.elevation.overlay, radius);
    let mut border = super::border_over(border, g.surface.raised.into_iced());
    border.color.a *= alpha;
    let mut shadow = super::elevation_shadow(g.elevation.overlay);
    shadow.color.a *= alpha;
    move |_| Style {
        border,
        shadow,
        ..filled(background, text, radius)
    }
}

/// The **urgent** notification card (style guide §8) at `alpha` opacity:
/// [`notification_card`]'s exact recipe plus the accent ring
/// ([`super::accent_ring`]), ring color scaled by `alpha` too.
///
/// An urgent card carries no life rule and never auto-dismisses — `alpha`
/// exists only for the slide-in *entrance*. This is the shell twin of
/// [`card_urgent`].
pub fn notification_card_urgent(
    t: &Theme,
    cx: Chrome,
    alpha: f32,
) -> impl Fn(&iced::Theme) -> Style + Clone {
    let alpha = super::clamp_alpha(alpha);
    let g = t.ground(cx);
    let background = g.surface.raised.with_opacity(alpha);
    let text = g.text.primary.with_opacity(alpha);
    let radius = t.geometry.radius.card;
    let mut shadow = super::elevation_shadow(g.elevation.overlay);
    shadow.color.a *= alpha;
    let mut ring = super::border_over(
        super::accent_ring(t, cx, radius),
        g.surface.raised.into_iced(),
    );
    ring.color.a *= alpha;
    move |_| Style {
        border: ring,
        shadow,
        ..filled(background, text, radius)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use midgard_theme::Mode;

    use midgard_theme::{ElevationLevel, Ground};

    /// Runs `check` for every built-in theme and mode, on both chromes.
    fn each(check: impl Fn(&Theme, Chrome, &Ground)) {
        for t in [
            Theme::classic(Mode::Light),
            Theme::classic(Mode::Dark),
            Theme::index(Mode::Light),
            Theme::index(Mode::Dark),
        ] {
            for cx in [Chrome::Shell, Chrome::Window] {
                check(&t, cx, t.ground(cx));
            }
        }
    }

    fn flat(c: midgard_theme::Color) -> Option<Background> {
        Some(Background::Color(c.into_iced()))
    }

    /// The border and shadow an elevation level draws at `radius`.
    fn elevation(t: &Theme, level: ElevationLevel, radius: f32) -> (Border, iced::Shadow) {
        (
            Border {
                color: level.outline.into_iced(),
                width: if level.outline.a > 0 {
                    t.geometry.stroke.hairline
                } else {
                    0.0
                },
                radius: radius.into(),
            },
            level
                .shadow
                .map(crate::convert::ShadowExt::into_iced)
                .unwrap_or_default(),
        )
    }

    const TH: iced::Theme = iced::Theme::Dark;

    #[test]
    fn window_is_the_base_surface_with_the_window_elevation() {
        each(|t, cx, g| {
            let s = window(t, cx)(&TH);
            let radius = t.geometry.radius.window;
            assert_eq!(s.background, flat(g.surface.base));
            assert_eq!(s.text_color, Some(g.text.primary.into_iced()));
            assert_eq!(
                (s.border, s.shadow),
                elevation(t, g.elevation.window, radius)
            );
        });
    }

    /// Classic draws no window outline (niri draws the border), so the v1
    /// 2 px Saola border is gone.
    #[test]
    fn classic_windows_draw_no_saola_border() {
        let t = Theme::classic(Mode::Light);
        let s = window(&t, Chrome::Window)(&TH);
        assert_eq!(s.border.color.a, 0.0);
    }

    #[test]
    fn card_is_raised_with_a_hairline_outline_and_no_shadow() {
        each(|t, cx, g| {
            let s = card(t, cx)(&TH);
            assert_eq!(s.background, flat(g.surface.raised));
            assert_eq!(s.text_color, Some(g.text.primary.into_iced()));
            assert_eq!(
                s.border.color,
                crate::style::line_over(g.rule.hairline.into_iced(), g.surface.raised.into_iced())
            );
            assert_eq!(s.border.width, t.geometry.stroke.hairline);
            assert_eq!(s.border.radius, t.geometry.radius.card.into());
            assert_eq!(s.shadow, iced::Shadow::default());

            let urgent = card_urgent(t, cx)(&TH);
            assert_eq!(urgent.background, flat(g.surface.raised));
            assert_eq!(urgent.border.color, g.interaction.active.into_iced());
            assert_eq!(urgent.border.width, t.geometry.stroke.ring);
        });
    }

    #[test]
    fn tile_inset_and_disc_are_sunken_recesses() {
        each(|t, cx, g| {
            let r = &t.geometry.radius;
            for (s, radius) in [
                (tile(t, cx)(&TH), r.tile),
                (inset(t, cx)(&TH), r.inset),
                (disc(t, cx)(&TH), r.avatar),
            ] {
                assert_eq!(s.background, flat(g.surface.sunken));
                assert_eq!(s.text_color, Some(g.text.primary.into_iced()));
                assert_eq!(s.border.radius, radius.into());
                assert_eq!(s.shadow, iced::Shadow::default());
            }
        });
    }

    #[test]
    fn popover_and_tooltip_are_raised_with_the_popover_elevation() {
        each(|t, cx, g| {
            let r = &t.geometry.radius;
            let level = g.elevation.popover;
            let (outline, shadow) = elevation(t, level, r.popover);
            // A popover on a dark ground has an edge where the theme has no
            // outline; a tooltip has none.
            let dark = g.surface.base.relative_luminance() < 0.5;
            let edge = if dark && level.outline.a == 0 {
                Border {
                    color: g.rule.hairline.over(g.surface.raised).into_iced(),
                    width: t.geometry.stroke.hairline,
                    ..outline
                }
            } else {
                outline
            };
            for (s, border) in [
                (popover(t, cx)(&TH), edge),
                (tooltip(t, cx)(&TH), elevation(t, level, r.tile).0),
            ] {
                assert_eq!(s.background, flat(g.surface.raised));
                assert_eq!(s.text_color, Some(g.text.primary.into_iced()));
                assert_eq!((s.border, s.shadow), (border, shadow));
            }
        });
    }

    #[test]
    fn notification_cards_are_raised_with_the_overlay_elevation() {
        each(|t, cx, g| {
            let radius = t.geometry.radius.card;
            let (outline, shadow) = elevation(t, g.elevation.overlay, radius);

            let s = notification_card(t, cx, 1.0)(&TH);
            assert_eq!(s.background, flat(g.surface.raised));
            assert_eq!(s.text_color, Some(g.text.primary.into_iced()));
            assert_eq!((s.border, s.shadow), (outline, shadow));

            let u = notification_card_urgent(t, cx, 1.0)(&TH);
            assert_eq!(u.background, flat(g.surface.raised));
            assert_eq!(u.shadow, shadow);
            assert_eq!(u.border.color, g.interaction.active.into_iced());
            assert_eq!(u.border.width, t.geometry.stroke.ring);
            assert_eq!(u.border.radius, radius.into());
        });
    }

    #[test]
    fn chip_is_the_default_fill_over_the_base_surface() {
        each(|t, cx, g| {
            let s = chip(t, cx)(&TH);
            assert_eq!(s.background, flat(g.fill.default.over(g.surface.base)));
            assert_eq!(s.text_color, Some(g.text.primary.into_iced()));
            assert_eq!(s.border.radius, t.geometry.radius.control.into());
        });
    }

    #[test]
    fn keycap_reads_the_fill_ladder_at_the_tile_radius() {
        each(|t, cx, g| {
            let s = keycap(t, cx)(&TH);
            assert_eq!(s.background, flat(g.fill.subtle));
            assert_eq!(s.text_color, Some(g.text.secondary.into_iced()));
            assert_eq!(
                s.border.color,
                crate::style::line_over(g.fill.default.into_iced(), g.fill.subtle.into_iced())
            );
            assert_eq!(s.border.width, t.geometry.stroke.hairline);
            assert_eq!(s.border.radius, t.geometry.radius.tile.into());
        });
    }

    #[test]
    fn dash_states_read_the_text_tiers_at_the_indicator_radius() {
        each(|t, cx, g| {
            for (state, color) in [
                (DashState::Rest, g.text.placeholder),
                (DashState::Focused, g.text.primary),
                (DashState::Stub, g.text.disabled),
            ] {
                let s = dash(t, cx, state)(&TH);
                assert_eq!(s.background, flat(color));
                assert_eq!(s.border.radius, t.geometry.radius.indicator.into());
            }
        });
    }

    #[test]
    fn badge_is_the_active_recipe_at_the_control_radius() {
        each(|t, cx, g| {
            let s = badge(t, cx)(&TH);
            assert_eq!(s.background, flat(g.interaction.active));
            assert_eq!(s.text_color, Some(g.interaction.on_active.into_iced()));
            assert_eq!(s.border.radius, t.geometry.radius.control.into());
        });
    }

    #[test]
    fn status_bar_corner_follows_the_window_outline() {
        each(|t, cx, g| {
            let outline = if g.elevation.window.outline.a > 0 {
                t.geometry.stroke.hairline
            } else {
                0.0
            };
            assert_eq!(
                status_bar_corner_radius(t, cx),
                t.geometry.radius.window - outline
            );
        });
    }

    #[test]
    fn status_bar_rounds_only_the_bottom_corners_to_the_inner_window_radius() {
        let t = Theme::classic(Mode::Light);
        let style = status_bar(&t, Chrome::Window)(&iced::Theme::Dark);
        // Classic draws no window outline, so the inner radius is the full
        // window radius, 24.
        let r = 24.0;
        assert_eq!(style.border.radius.top_left, 0.0);
        assert_eq!(style.border.radius.top_right, 0.0);
        assert_eq!(style.border.radius.bottom_left, r);
        assert_eq!(style.border.radius.bottom_right, r);
        assert!(style.background.is_none());
        assert_eq!(style.shadow, iced::Shadow::default());
    }

    #[test]
    fn status_dot_maps_sessions_to_status_roles_and_idle_to_a_ring() {
        let t = Theme::classic(Mode::Light);
        let g = t.ground(Chrome::Shell);
        let bg = |s| status_dot(&t, Chrome::Shell, s, 1.0)(&iced::Theme::Dark).background;
        let solid = |c: midgard_theme::Color| Some(Background::Color(c.into_iced()));
        assert_eq!(bg(SessionStatus::Working), solid(g.status.warning));
        assert_eq!(bg(SessionStatus::Subagents), solid(g.status.info));
        assert_eq!(bg(SessionStatus::Attention), solid(g.status.danger));
        assert_eq!(bg(SessionStatus::Done), solid(g.status.success));

        let idle = status_dot(&t, Chrome::Shell, SessionStatus::Idle, 1.0)(&iced::Theme::Dark);
        assert_eq!(idle.background, None);
        assert_eq!(idle.border.color, g.text.tertiary.into_iced());
        assert_eq!(idle.border.width, t.geometry.stroke.ring);
    }

    #[test]
    fn status_dot_breath_is_clamped() {
        let t = Theme::index(Mode::Light);
        let alpha =
            |b| match status_dot(&t, Chrome::Shell, SessionStatus::Working, b)(&iced::Theme::Dark)
                .background
            {
                Some(Background::Color(c)) => c.a,
                other => panic!("expected a flat dot, got {other:?}"),
            };
        assert_eq!(alpha(f32::NAN), 1.0);
        assert_eq!(alpha(7.0), 1.0);
        assert_eq!(alpha(-1.0), 0.0);
        assert!((alpha(0.5) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn scrims_read_the_chosen_grounds_scrim_roles() {
        let t = Theme::index(Mode::Dark);
        let g = t.ground(Chrome::Shell);
        let style = scrim(&t, Chrome::Shell, ScrimKind::Modal)(&iced::Theme::Dark);
        assert_eq!(
            style.background,
            Some(Background::Color(g.scrim.modal.into_iced()))
        );
        assert_eq!(style.text_color, Some(g.text.primary.into_iced()));
    }

    #[test]
    fn indicator_reads_status_and_category_roles_at_the_indicator_radius() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let g = t.ground(cx);
            let fill = |k| match indicator(&t, cx, k)(&iced::Theme::Dark) {
                Style {
                    background: Some(Background::Color(c)),
                    border,
                    ..
                } => {
                    assert_eq!(border.radius, t.geometry.radius.indicator.into());
                    c
                }
                other => panic!("not a solid dot: {other:?}"),
            };
            assert_eq!(fill(Indicator::Info), g.status.info.into_iced());
            assert_eq!(fill(Indicator::Success), g.status.success.into_iced());
            assert_eq!(fill(Indicator::Warning), g.status.warning.into_iced());
            assert_eq!(fill(Indicator::Danger), g.status.danger.into_iced());
            assert_eq!(fill(Indicator::Category(1)), g.category.c1.into_iced());
            assert_eq!(fill(Indicator::Category(2)), g.category.c2.into_iced());
            assert_eq!(fill(Indicator::Category(3)), g.category.c3.into_iced());
            // Out-of-range indexes clamp rather than panic.
            assert_eq!(fill(Indicator::Category(0)), g.category.c1.into_iced());
            assert_eq!(fill(Indicator::Category(9)), g.category.c3.into_iced());
        }
    }

    #[test]
    fn focus_frame_rings_only_when_focused_and_outset() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let focus = t.ground(cx).interaction.focus.into_iced();
            let on = focus_frame(&t, cx, true)(&iced::Theme::Dark).border;
            let off = focus_frame(&t, cx, false)(&iced::Theme::Dark).border;
            assert_eq!(off.width, 0.0);
            if t.geometry.stroke.ring_offset > 0.0 {
                assert_eq!(on.color, focus);
                assert_eq!(on.width, t.geometry.stroke.ring);
                assert_eq!(
                    focus_frame_padding(&t),
                    t.geometry.stroke.ring_offset + t.geometry.stroke.ring
                );
            } else {
                // An inset ring is the widget's own business: no frame, no
                // reserved space.
                assert_eq!(on.width, 0.0);
                assert_eq!(focus_frame_padding(&t), 0.0);
            }
        }
    }

    #[test]
    fn focus_frame_outset_ring_is_drawn_for_a_positive_offset() {
        let mut t = Theme::index(midgard_theme::Mode::Light);
        t.geometry.stroke.ring_offset = 3.0;
        let on = focus_frame(&t, Chrome::Window, true)(&iced::Theme::Dark).border;
        assert_eq!(on.width, t.geometry.stroke.ring);
        assert_eq!(focus_frame_padding(&t), 3.0 + t.geometry.stroke.ring);
    }
}
