//! The colors of the braid: the panel's view of the niri column strip (style
//! guide §9, "The braid").
//!
//! The panel draws the braid itself. This module gives it the color of a
//! strand, and `theme.sizes.braid_*` gives it the sizes.

use midgard_theme::{Chrome, Theme};

use super::container::DashState;
use crate::convert::ColorExt;

/// The color of the braid's strands in a column that is in `state`: solid
/// `text.primary` for the focused column, `text.placeholder` for the others and
/// `text.disabled` for the columns past the limit ([`DashState::Stub`]). The
/// filled loop of the focused column takes the same color. The roles are those
/// of [`crate::style::container::dash`].
///
/// The color is opaque: the role is laid over `surface.base`, which is the
/// ground the braid is drawn on. Some themes have see-through text tiers, and
/// with those the strands would show brighter where they overlap each other or
/// the filled loop. On any other ground the color is not right.
pub fn strand(t: &Theme, cx: Chrome, state: DashState) -> iced::Color {
    let g = t.ground(cx);
    state.role(g).over(g.surface.base).into_iced()
}

#[cfg(test)]
mod tests {
    use midgard_theme::Mode;

    use super::*;

    #[test]
    fn strands_take_the_three_text_tiers_laid_over_the_base_surface() {
        for t in [
            Theme::classic(Mode::Light),
            Theme::classic(Mode::Dark),
            Theme::index(Mode::Light),
            Theme::index(Mode::Dark),
        ] {
            for cx in [Chrome::Shell, Chrome::Window] {
                let g = t.ground(cx);
                for (state, role) in [
                    (DashState::Focused, g.text.primary),
                    (DashState::Rest, g.text.placeholder),
                    (DashState::Stub, g.text.disabled),
                ] {
                    let color = strand(&t, cx, state);
                    assert_eq!(color.a, 1.0, "{} {state:?}", t.name);
                    assert_eq!(
                        color,
                        role.over(g.surface.base).into_iced(),
                        "{} {cx:?} {state:?}",
                        t.name
                    );
                }
                // The levels stay apart from one another and from the ground.
                let colors = [DashState::Focused, DashState::Rest, DashState::Stub]
                    .map(|state| strand(&t, cx, state));
                assert!(colors[0] != colors[1] && colors[1] != colors[2]);
                assert!(!colors.contains(&g.surface.base.into_iced()));
            }
        }
    }
}
