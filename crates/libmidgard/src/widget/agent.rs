//! The panel's agent icon looks that are more than a style: the `badge`
//! dot's placement and the `tile`'s size. The colors are in
//! [`crate::style::agent`].

use iced::widget::{container, stack, Space};
use iced::{Bottom, Center, Element, Fill, Right};
use midgard_theme::{Chrome, Theme};

use crate::style;
use crate::style::container::SessionStatus;

/// An agent icon with its status dot on the bottom-right corner, the
/// `badge` look. For the panel's AI island only (see
/// [`crate::style::agent`]).
///
/// `icon` is the panel's brand icon, built `sizes.icon_bar` square in the
/// color [`style::agent::badge_icon`] gives. The dot is centered on the
/// corner of that box, with a ground-colored gap `stroke.ring` wide cut
/// around it.
///
/// The element is square and larger than the icon: it takes in the dot's
/// overhang (half the dot and the gap) on the right and bottom, so nothing
/// is clipped.
///
/// ```no_run
/// use midgard::style::{agent, container::SessionStatus};
/// use midgard::{icon, widget, Chrome, Icon, Theme};
///
/// let t = Theme::default();
/// let cx = Chrome::Shell;
/// // `Icon::Play` stands in for the panel's brand icon.
/// let mark = icon::icon(&t, Icon::Play, t.sizes.icon_bar, agent::badge_icon(&t, cx));
/// let _session: iced::Element<'_, ()> =
///     widget::agent_badge(&t, cx, SessionStatus::Attention, 1.0, mark);
/// ```
pub fn agent_badge<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    status: SessionStatus,
    breath: f32,
    icon: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let dot = t.sizes.agent_badge_dot;
    let gap = t.geometry.stroke.ring;
    let side = t.sizes.icon_bar + dot / 2.0 + gap;

    let mark = container(Space::new())
        .width(dot)
        .height(dot)
        .style(style::agent::badge_dot(t, cx, status, breath));
    let cut = container(mark)
        .padding(gap)
        .style(style::agent::badge_gap(t, cx));

    // The first layer sizes the stack, so it holds the whole badge and the
    // icon sits at its top-left. iced draws each later layer above the one
    // before, SVG icons included.
    stack![
        container(icon).width(side).height(side),
        container(cut)
            .width(Fill)
            .height(Fill)
            .align_x(Right)
            .align_y(Bottom),
    ]
    .into()
}

/// An agent icon on its session tile, the `tile` look: a `sizes.agent_tile`
/// square in [`style::agent::tile`] with the icon centered. For the panel's
/// AI island only (see [`crate::style::agent`]).
///
/// `icon` is the panel's brand icon, built `sizes.icon_bar` square in the
/// color [`style::agent::tile_icon`] gives.
///
/// ```no_run
/// use midgard::style::{agent, container::SessionStatus};
/// use midgard::{icon, widget, Chrome, Icon, Theme};
///
/// let t = Theme::default();
/// let cx = Chrome::Shell;
/// let status = SessionStatus::Working;
/// // `Icon::Play` stands in for the panel's brand icon.
/// let color = agent::tile_icon(&t, cx, status);
/// let mark = icon::icon(&t, Icon::Play, t.sizes.icon_bar, color);
/// let _session: iced::Element<'_, ()> = widget::agent_tile(&t, cx, status, 1.0, mark);
/// ```
pub fn agent_tile<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    status: SessionStatus,
    breath: f32,
    icon: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    container(icon)
        .width(t.sizes.agent_tile)
        .height(t.sizes.agent_tile)
        .align_x(Center)
        .align_y(Center)
        .style(style::agent::tile(t, cx, status, breath))
        .into()
}

#[cfg(test)]
mod tests {
    use iced::advanced::renderer::{self, Headless};
    use iced::advanced::widget::Tree;
    use iced::advanced::{layout, Layout};
    use iced::widget::{container, Space};
    use iced::{mouse, Background, Color, Font, Pixels, Rectangle, Size};
    use midgard_theme::Mode;

    use super::*;
    use crate::convert::ColorExt;
    use crate::icon::{icon, Icon};
    use crate::style::agent;

    /// Lays `element` out with room to spare, draws it over black and
    /// returns its size and a pixel reader.
    fn draw(mut element: Element<'_, ()>) -> (Size, impl Fn(u32, u32) -> [u8; 3]) {
        const SIDE: u32 = 64;
        let mut renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            Font::DEFAULT,
            Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("the software renderer needs no display");
        let room = Size::new(SIDE as f32, SIDE as f32);
        let mut tree = Tree::new(&element);
        let node = element.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, room),
        );
        iced::advanced::Renderer::reset(&mut renderer, Rectangle::with_size(room));
        element.as_widget().draw(
            &tree,
            &mut renderer,
            &iced::Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &Rectangle::with_size(room),
        );
        let rgba = renderer.screenshot(Size::new(SIDE, SIDE), 1.0, Color::BLACK);
        let size = node.size();
        (size, move |x, y| {
            let at = ((y * SIDE + x) * 4) as usize;
            [rgba[at], rgba[at + 1], rgba[at + 2]]
        })
    }

    fn rgb(color: Color) -> [u8; 3] {
        let [r, g, b, _] = color.into_rgba8();
        [r, g, b]
    }

    /// A stand-in icon that paints its whole box, so a pixel shows whether
    /// the dot and its gap are drawn over it.
    fn block<'a>(side: f32, color: Color) -> Element<'a, ()> {
        container(Space::new())
            .width(side)
            .height(side)
            .style(move |_| container::Style {
                background: Some(Background::Color(color)),
                ..container::Style::default()
            })
            .into()
    }

    #[test]
    fn badge_puts_the_dot_on_the_icon_corner_and_reports_the_overhang() {
        let t = Theme::index(Mode::Dark);
        let cx = Chrome::Shell;
        let red = Color::from_rgb8(0xFF, 0x00, 0x00);
        let (size, pixel) = draw(agent_badge(
            &t,
            cx,
            SessionStatus::Attention,
            1.0,
            block(t.sizes.icon_bar, red),
        ));
        // 16 px icon, 4 px of dot past its corner, 2 px of gap past that.
        assert_eq!(size, Size::new(22.0, 22.0));
        let g = t.ground(cx);
        let ground = rgb(g.surface.base.into_iced());
        let dot = rgb(g.status.danger.into_iced());
        // The icon, well away from the dot.
        assert_eq!(pixel(2, 2), rgb(red));
        // The dot's center is the icon's bottom-right corner, over the icon.
        assert_eq!(pixel(16, 16), dot);
        assert_eq!(pixel(14, 16), dot);
        // The dot's overhang is not clipped.
        assert_eq!(pixel(18, 16), dot);
        // The gap cuts the icon and reaches past the dot.
        assert_eq!(pixel(11, 15), ground);
        assert_eq!(pixel(20, 16), ground);
    }

    #[test]
    fn idle_badge_hides_the_icon_inside_the_ring() {
        let t = Theme::index(Mode::Dark);
        let cx = Chrome::Shell;
        let red = Color::from_rgb8(0xFF, 0x00, 0x00);
        let (_, pixel) = draw(agent_badge(
            &t,
            cx,
            SessionStatus::Idle,
            1.0,
            block(t.sizes.icon_bar, red),
        ));
        assert_eq!(pixel(15, 15), rgb(t.ground(cx).surface.base.into_iced()));
    }

    #[test]
    fn badge_draws_the_dot_over_an_svg_icon() {
        let t = Theme::index(Mode::Dark);
        let cx = Chrome::Shell;
        let solid = icon(&t, Icon::Play, t.sizes.icon_bar, agent::badge_icon(&t, cx));
        let (size, pixel) = draw(agent_badge(&t, cx, SessionStatus::Done, 1.0, solid));
        assert_eq!(size, Size::new(22.0, 22.0));
        assert_eq!(pixel(16, 16), rgb(t.ground(cx).status.success.into_iced()));
    }

    #[test]
    fn tile_is_a_square_with_the_icon_centered() {
        let t = Theme::index(Mode::Dark);
        let cx = Chrome::Shell;
        let red = Color::from_rgb8(0xFF, 0x00, 0x00);
        let (size, pixel) = draw(agent_tile(
            &t,
            cx,
            SessionStatus::Working,
            1.0,
            block(t.sizes.icon_bar, red),
        ));
        assert_eq!(size, Size::new(24.0, 24.0));
        let fill = rgb(t.ground(cx).status.warning.into_iced());
        assert_eq!(pixel(2, 12), fill);
        assert_eq!(pixel(21, 12), fill);
        assert_eq!(pixel(4, 4), rgb(red));
        assert_eq!(pixel(19, 19), rgb(red));
    }
}
