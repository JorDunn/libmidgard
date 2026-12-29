//! Scrollable style: [`rest`].
//!
//! `scrollable::Status` carries per-axis hover/drag flags rather than a
//! single state, but both axes always render identically here, so the
//! closure only branches on whether *either* axis is being interacted with.
//! The scrollbar rail reads `fill.track` (matching
//! [`crate::style::slider`] and [`crate::style::progress`]); the scroller
//! (the draggable thumb) is `text.tertiary` at rest, `text.secondary` on
//! hover and `interaction.active` while dragged — the familiar off/on
//! split, expressed as hover/drag since a scrollbar has no "on" state of
//! its own. (Text tiers, not the control fill: Index's control fill is
//! `none`, which would make the thumb invisible.)
//!
//! `sizes.track_inset` (the gap between a scrollbar's rail and the content
//! it scrolls) is not read here: `scrollable::Style` has no margin field for
//! it — the gap is set on the widget itself, via
//! `scrollable::Scrollbar::margin(...)` when the consumer builds the
//! `Direction`. This is a documentary pointer to that token, not wired code.

use iced::widget::container;
use iced::widget::scrollable::{AutoScroll, Rail, Scroller, Status, Style};
use iced::{Background, Border, Color, Shadow, Vector};
use midgard_theme::Chrome;
use midgard_theme::Theme;

use crate::convert::ColorExt;

pub fn rest(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme, Status) -> Style + Clone {
    let g = t.ground(cx);
    let track = g.fill.track;
    let scroller_rest = g.text.tertiary;
    let scroller_hover = g.text.secondary;
    let scroller_drag = g.interaction.active;

    // Copied out up front (not read from `t` inside the closure) so the
    // returned closure stays `'static`, same discipline as every other
    // style helper in this crate.
    let auto_scroll_bg = g.surface.raised.into_iced();
    let auto_scroll_border = g.rule.hairline.into_iced();
    let auto_scroll_border = super::line_over(auto_scroll_border, auto_scroll_bg);
    let auto_scroll_border_width = t.geometry.stroke.hairline;
    let auto_scroll_radius = t.geometry.radius.control;
    let (auto_scroll_shadow_color, auto_scroll_shadow_blur) = match g.elevation.popover.shadow {
        Some(shadow) => (shadow.color.into_iced(), shadow.blur),
        None => (Color::TRANSPARENT, 0.0),
    };
    let auto_scroll_icon = g.text.primary.into_iced();

    move |_, status| {
        let is_dragged = matches!(
            status,
            Status::Dragged {
                is_horizontal_scrollbar_dragged: true,
                ..
            } | Status::Dragged {
                is_vertical_scrollbar_dragged: true,
                ..
            }
        );
        let is_hovered = matches!(
            status,
            Status::Hovered {
                is_horizontal_scrollbar_hovered: true,
                ..
            } | Status::Hovered {
                is_vertical_scrollbar_hovered: true,
                ..
            }
        );
        let scroller_color = if is_dragged {
            scroller_drag
        } else if is_hovered {
            scroller_hover
        } else {
            scroller_rest
        }
        .into_iced();

        let rail = Rail {
            background: Some(Background::Color(track.into_iced())),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 2.0.into(),
            },
            scroller: Scroller {
                background: Background::Color(scroller_color),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 2.0.into(),
                },
            },
        };

        Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
            auto_scroll: AutoScroll {
                background: Background::Color(auto_scroll_bg),
                border: Border {
                    color: auto_scroll_border,
                    width: auto_scroll_border_width,
                    radius: auto_scroll_radius.into(),
                },
                shadow: Shadow {
                    color: auto_scroll_shadow_color,
                    offset: Vector::ZERO,
                    blur_radius: auto_scroll_shadow_blur,
                },
                icon: auto_scroll_icon,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scroller(style: &Style) -> Background {
        style.vertical_rail.scroller.background
    }

    #[test]
    fn rail_is_the_track_and_the_scroller_climbs_the_text_tiers() {
        for (t, cx) in crate::style::every_theme_and_chrome() {
            let g = t.ground(cx);
            let style = rest(&t, cx);
            let th = iced::Theme::Dark;
            let idle = style(
                &th,
                Status::Active {
                    is_horizontal_scrollbar_disabled: false,
                    is_vertical_scrollbar_disabled: false,
                },
            );
            assert_eq!(
                idle.vertical_rail.background,
                Some(Background::Color(g.fill.track.into_iced()))
            );
            assert_eq!(
                scroller(&idle),
                Background::Color(g.text.tertiary.into_iced())
            );
            let hovered = style(
                &th,
                Status::Hovered {
                    is_horizontal_scrollbar_hovered: false,
                    is_vertical_scrollbar_hovered: true,
                    is_horizontal_scrollbar_disabled: false,
                    is_vertical_scrollbar_disabled: false,
                },
            );
            assert_eq!(
                scroller(&hovered),
                Background::Color(g.text.secondary.into_iced())
            );
            let dragged = style(
                &th,
                Status::Dragged {
                    is_horizontal_scrollbar_dragged: false,
                    is_vertical_scrollbar_dragged: true,
                    is_horizontal_scrollbar_disabled: false,
                    is_vertical_scrollbar_disabled: false,
                },
            );
            assert_eq!(
                scroller(&dragged),
                Background::Color(g.interaction.active.into_iced())
            );
            assert_eq!(
                idle.auto_scroll.background,
                Background::Color(g.surface.raised.into_iced())
            );
        }
    }
}
