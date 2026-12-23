//! The indeterminate progress rule — style guide §7's boot-menu countdown
//! ("a progress rule as the countdown") and the splash's "one
//! indeterminate rule". iced's `progress_bar` widget can only paint a
//! *determinate* fill anchored to the start edge
//! (`iced_widget::progress_bar::Style` is a background/bar color pair with
//! no way to detach the bar from `x = 0`), so a segment that sweeps along a
//! track, connected to neither edge, has to be hand-drawn.
//!
//! # `canvas::Program`, not a custom `Widget`
//!
//! [`crate::marquee::Marquee`] is this crate's other custom-drawn widget,
//! and it earns a full `Widget` impl because its content (shaped text) can
//! only be measured through a renderer's own paragraph cache. This rule has
//! no such need — it is two rounded rectangles, exactly the geometry
//! [`crate::canvas`] (the selection-chrome token bridge) already draws with
//! a `Path::rounded_rectangle` + `Frame::fill` pair on every frame — so
//! [`IndeterminateRule`] is a `canvas::Program`, not a `Widget`: less code,
//! and the crate already carries the `"canvas"` iced feature for
//! `crate::canvas` and the gallery's own selection-chrome demo
//! (`SelectionDemo`, in `examples/gallery/main.rs`) to depend on.
//!
//! # The sweep: ping-pong, no dwell
//!
//! The segment crosses the track to the far edge, then comes back the same
//! way, like the ping-pong of [`crate::marquee`], the other sweeping motion
//! in Midgard.
//!
//! Unlike the marquee, there is **no dwell** at either end: the marquee's
//! dwell exists to give a reader time to *start* a line of text before it
//! moves; a content-free loading rule has no line to start, and reads as
//! "still working" most convincingly in continuous motion.
//!
//! One pass, edge to edge, takes the theme's duration, and the way back
//! takes as long again: with the built-in 1800 ms (style guide §6) a full
//! cycle is 3600 ms. Each pass is eased on its own by the theme's easing
//! ([`crate::motion::ease`]), so ease-in-out starts and stops at both edges.
//! The position is a share of the travel, so a wide track and a narrow one
//! are at the same point at the same time. See `ping_pong`, the whole
//! animation in one pure function.
//!
//! # Tokens
//!
//! - `sizes.progress_girth` — thickness. [`crate::widget::progress_rule`] is
//!   the determinate sibling wired to the same token, so a consumer can
//!   swap between the two rules without either one picking a different
//!   height.
//! - `radius.control` — both the track's and the segment's corner radius, the
//!   same pairing [`crate::style::progress::bar`] uses for the determinate
//!   bar.
//! - `motion.indeterminate` — `Sweep` carries the duration and easing of one
//!   pass (`BEHAVIOUR.boot_rule`, 1800 ms ease-in-out, in the built-in
//!   themes). `Static`, the reduced-motion answer, holds the segment still
//!   in the centre.
//! - the segment's own length, `SEGMENT_FRACTION` (30% of the track), is
//!   a plain constant, not a token — nothing sources a ratio for it either;
//!   picked to read clearly as "a moving piece" rather than a near-full or
//!   near-empty bar.
//!
//! # Driving `elapsed`
//!
//! Same contract as [`crate::marquee`]: [`indeterminate_rule`] is a pure
//! function of "how long has this run been going," and the caller owns the
//! timer — a gated `iced::time::every` subscription while the rule is
//! actually on screen, an epoch established on the run's first tick, and
//! `now.saturating_duration_since(epoch)` recomputed every tick (never
//! accumulated, so one late tick costs one frame instead of banking drift
//! forever). There is no "gate" analogous to the marquee's overflow check —
//! an indeterminate rule is either shown or it isn't; whatever decides that
//! is the caller's concern, not this module's.

use std::time::Duration;

use iced::widget::canvas;
use iced::widget::Canvas;
use iced::{mouse, Fill, Point, Rectangle, Size};
use midgard_theme::Chrome;
use midgard_theme::{Indeterminate, Theme, Timing};

use crate::convert::ColorExt;
use crate::motion;

/// The moving segment's length as a fraction of the track's own length. Not
/// a token — see the module docs.
const SEGMENT_FRACTION: f32 = 0.3;

/// Builds the indeterminate rule: a `sizes.progress_girth`-thick canvas
/// that fills the available width, sweeping a segment
/// (`SEGMENT_FRACTION` of the track, `interaction.active`) back and forth
/// along a `fill.track` background on the timing of
/// `motion.indeterminate`. Under reduced motion the resolver makes
/// the rule static, and the segment sits still in the centre (spec section
/// 3.5). See the module docs for the sweep and token
/// choices, and for the `elapsed` contract.
///
/// ```no_run
/// use midgard::{indeterminate::indeterminate_rule, Chrome, Theme};
/// use std::time::Duration;
///
/// let t = Theme::default();
/// let _rule: iced::Element<'_, ()> =
///     indeterminate_rule(&t, Chrome::Window, Duration::from_millis(400)).into();
/// ```
pub fn indeterminate_rule<Message>(
    t: &Theme,
    cx: Chrome,
    elapsed: Duration,
) -> Canvas<IndeterminateRule, Message> {
    canvas(program(t, cx, elapsed))
        .width(Fill)
        .height(t.sizes.progress_girth)
}

/// Pre-extracts the token values [`IndeterminateRule::draw`] paints with —
/// split out from [`indeterminate_rule`] so the tests below can inspect the
/// struct directly without reaching into a `Canvas`, which keeps its
/// `program` field private.
fn program(t: &Theme, cx: Chrome, elapsed: Duration) -> IndeterminateRule {
    let g = t.ground(cx);
    IndeterminateRule {
        track: g.fill.track.into_iced(),
        accent: g.interaction.active.into_iced(),
        radius: t.geometry.radius.control,
        sweep: match t.motion.indeterminate {
            Indeterminate::Sweep(timing) => Some(timing),
            Indeterminate::Static => None,
        },
        elapsed,
    }
}

/// The indeterminate rule's `canvas::Program`. Holds only pre-extracted,
/// `Copy` token values — same "extract once, stay `'static`" shape as
/// [`crate::canvas::SelectionChrome`] — plus `elapsed`, the one value that
/// changes frame to frame. Construct it through [`indeterminate_rule`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IndeterminateRule {
    /// The track's fill (`fill.track`).
    track: iced::Color,
    /// The moving segment's fill (`interaction.active`).
    accent: iced::Color,
    /// Corner radius of both the track and the segment (`radius.control`,
    /// auto-clamped by `Path::rounded_rectangle` to half the girth).
    radius: f32,
    /// The timing of one pass (`motion.indeterminate`), or `None` under
    /// reduced motion: the segment sits still in the centre.
    sweep: Option<Timing>,
    /// How long the current run has been going.
    elapsed: Duration,
}

impl IndeterminateRule {
    /// The moving segment's rectangle on a track of `size`, in the frame's
    /// own coordinates.
    fn segment(&self, size: Size) -> Rectangle {
        let width = (size.width * SEGMENT_FRACTION).min(size.width);
        let travel = (size.width - width).max(0.0);
        let position = self
            .sweep
            .map_or(0.5, |timing| ping_pong(self.elapsed, timing));
        Rectangle::new(
            Point::new(position * travel, 0.0),
            Size::new(width, size.height),
        )
    }
}

impl<Message> canvas::Program<Message> for IndeterminateRule {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        // Frame coordinates are local to the frame's own origin, not
        // window space — same note `SelectionDemo` in the gallery makes.
        let size = frame.size();

        let track = canvas::Path::rounded_rectangle(Point::ORIGIN, size, self.radius.into());
        frame.fill(&track, self.track);

        let drawn = self.segment(size);

        let segment =
            canvas::Path::rounded_rectangle(drawn.position(), drawn.size(), self.radius.into());
        frame.fill(&segment, self.accent);

        vec![frame.into_geometry()]
    }
}

/// The ping-pong position of the sweep at `elapsed`: `0.0` at the near end
/// of the travel, `1.0` at the far end. A pass takes `timing.duration` and
/// is eased by `timing.easing`; the pass back is the same curve run from the
/// far end.
///
/// A zero duration returns `0.0` — parked at the near end — rather than
/// dividing by zero.
fn ping_pong(elapsed: Duration, timing: Timing) -> f32 {
    if timing.duration == 0 {
        return 0.0;
    }
    let pass_ms = u128::from(timing.duration);

    // Whole milliseconds in `u128` before any float, so a long run is as
    // precise as a new one and the longest `Duration` is not truncated.
    let cycle_ms = elapsed.as_millis() % (pass_ms * 2);
    let back = cycle_ms >= pass_ms;
    let pass_elapsed = Duration::from_millis((cycle_ms % pass_ms) as u64);

    let eased = motion::ease(
        timing.easing,
        motion::fraction(pass_elapsed, timing.duration),
    );
    if back {
        1.0 - eased
    } else {
        eased
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use midgard_theme::schema::Easing;
    use midgard_theme::BEHAVIOUR;

    /// One pass of the built-in sweep, edge to edge, in milliseconds.
    const PASS: u64 = 1800;

    /// Two track widths: the timing must not tell them apart.
    const WIDTHS: [f32; 2] = [160.0, 1000.0];

    fn theme() -> Theme {
        Theme::classic(midgard_theme::Mode::Light)
    }

    /// How far along its travel the drawn segment is, `ms` into a run on a
    /// track `width` px wide: 0 at the near edge, 1 at the far edge.
    fn drawn_at(t: &Theme, width: f32, ms: u64) -> f32 {
        let segment =
            program(t, Chrome::Shell, Duration::from_millis(ms)).segment(Size::new(width, 4.0));
        segment.x / (width - segment.width)
    }

    #[track_caller]
    fn assert_drawn(t: &Theme, ms: u64, expected: f32) {
        for width in WIDTHS {
            let at = drawn_at(t, width, ms);
            assert!(
                (at - expected).abs() < 1e-5,
                "{ms} ms on {width} px: {at}, not {expected}"
            );
        }
    }

    #[test]
    fn the_segment_is_three_tenths_of_the_track_and_fills_its_girth() {
        for width in WIDTHS {
            let segment =
                program(&theme(), Chrome::Shell, Duration::ZERO).segment(Size::new(width, 4.0));
            assert_eq!(segment.width, width * SEGMENT_FRACTION);
            assert_eq!((segment.y, segment.height), (0.0, 4.0));
        }
    }

    #[test]
    fn a_track_with_no_usable_width_keeps_the_segment_at_the_origin() {
        let rule = program(&theme(), Chrome::Shell, Duration::from_millis(PASS / 2));
        let zero = rule.segment(Size::new(0.0, 4.0));
        assert_eq!((zero.x, zero.width), (0.0, 0.0));
        for width in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let segment = rule.segment(Size::new(width, 4.0));
            assert_eq!(segment.x, 0.0, "track {width}");
        }
    }

    #[test]
    fn one_pass_takes_1800_ms_whatever_the_width() {
        let t = theme();
        assert_drawn(&t, 0, 0.0);
        assert_drawn(&t, PASS / 2, 0.5);
        assert_drawn(&t, PASS, 1.0);
        assert_drawn(&t, PASS * 3 / 2, 0.5);
        assert_drawn(&t, PASS * 2, 0.0);
    }

    #[test]
    fn each_leg_eases_in_and_out() {
        let t = theme();
        // Ease-in-out has covered 1/16 of the way at a quarter of the time.
        // The way back is the same curve, starting from the far edge.
        assert_drawn(&t, PASS / 4, 0.0625);
        assert_drawn(&t, PASS * 3 / 4, 0.9375);
        assert_drawn(&t, PASS * 5 / 4, 0.9375);
        assert_drawn(&t, PASS * 7 / 4, 0.0625);
    }

    #[test]
    fn the_duration_and_easing_are_those_of_the_theme() {
        let mut t = theme();
        t.motion.indeterminate = Indeterminate::Sweep(Timing {
            duration: 400,
            easing: Easing::EaseIn,
        });
        // An eighth of the way at half the time, on both legs.
        assert_drawn(&t, 200, 0.125);
        assert_drawn(&t, 400, 1.0);
        assert_drawn(&t, 600, 0.875);
        assert_drawn(&t, 800, 0.0);
    }

    #[test]
    fn the_reversal_at_the_far_edge_does_not_jump() {
        let t = theme();
        let before = drawn_at(&t, 1000.0, PASS - 5);
        let after = drawn_at(&t, 1000.0, PASS + 5);
        assert!((before - after).abs() < 1e-5, "{before} vs {after}");
        assert!(before > 0.999, "{before}");
    }

    #[test]
    fn the_loop_stays_exact_over_very_long_runs() {
        let t = theme();
        let timing = BEHAVIOUR.boot_rule;
        // A million cycles later, to the millisecond.
        assert_eq!(
            drawn_at(&t, 1000.0, 450),
            drawn_at(&t, 1000.0, 450 + PASS * 2 * 1_000_000)
        );
        // No narrowing before the modulo: the longest `Duration` lands where
        // its remainder says.
        let remainder = (Duration::MAX.as_millis() % u128::from(PASS * 2)) as u64;
        assert_eq!(
            ping_pong(Duration::MAX, timing),
            ping_pong(Duration::from_millis(remainder), timing)
        );
    }

    #[test]
    fn a_zero_duration_parks_at_the_near_edge() {
        let mut t = theme();
        t.motion.indeterminate = Indeterminate::Sweep(Timing {
            duration: 0,
            easing: Easing::EaseInOut,
        });
        assert_drawn(&t, 3000, 0.0);
    }

    #[test]
    fn the_program_reads_roles_from_the_theme() {
        let t = Theme::classic(midgard_theme::Mode::Light);
        for cx in [Chrome::Shell, Chrome::Window] {
            let g = t.ground(cx);
            let rule = program(&t, cx, Duration::from_millis(500));
            assert_eq!(rule.track, g.fill.track.into_iced());
            assert_eq!(rule.accent, g.interaction.active.into_iced());
            assert_eq!(rule.radius, t.geometry.radius.control);
            assert_eq!(rule.sweep, Some(BEHAVIOUR.boot_rule));
            assert_eq!(rule.elapsed, Duration::from_millis(500));
        }
    }

    #[test]
    fn reduced_motion_holds_the_segment_still() {
        let file = midgard_theme::ThemeFile::from_toml_str(midgard_theme::INDEX_TOML)
            .expect("Index loads");
        let t = Theme::resolve(
            &file,
            midgard_theme::ResolveOptions {
                mode: midgard_theme::Mode::Light,
                reduce_motion: true,
            },
        )
        .expect("Index resolves");
        for ms in [0, 500, PASS, 5000] {
            assert_drawn(&t, ms, 0.5);
        }
    }

    /// A smoke test that the generics line up: [`indeterminate_rule`]
    /// builds a real `Element` without a renderer.
    #[test]
    fn constructor_builds() {
        let t = Theme::default();
        let _: iced::Element<'_, ()> =
            indeterminate_rule(&t, Chrome::Shell, Duration::from_millis(0)).into();
    }
}
