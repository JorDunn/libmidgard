//! Motion math over the theme's motion and Midgard's fixed behaviour timings
//! — pure `std` arithmetic, no iced.
//!
//! The token crate stores durations as plain milliseconds
//! ([`midgard_theme::Motion`], [`midgard_theme::BEHAVIOUR`])
//! and deliberately carries no math; iced carries no subtree opacity or
//! animation curves. That left every consumer re-deriving the same three
//! pieces of arithmetic from the tokens — a clamped progress fraction
//! (saola-capture's toast, saola-files' undo toast *and* its `core::fs::ops`,
//! three independent derivations), the three-phase toast envelope (same
//! three), and the breathing curve (saola-panel's Claude semaphore). This
//! module is those derivations, promoted, so surfaces can't drift apart.
//!
//! Everything here is a pure function of `(tokens, elapsed)` — feed it a
//! `Duration` measured from the animation's start (e.g.
//! `Instant::now() - shown_at`) on every tick and paint the result;
//! there is no state to keep.

use std::time::Duration;

use midgard_theme::schema::Easing;
use midgard_theme::{Theme, BEHAVIOUR};

/// `elapsed / duration_ms`, clamped to `0.0..=1.0` — the progress fraction
/// every animation here is built from. A zero `duration_ms` (a pathological
/// theme override, not reachable from the built-in theme) returns `1.0` —
/// "already fully elapsed" — rather than dividing by zero.
pub fn fraction(elapsed: Duration, duration_ms: u32) -> f32 {
    if duration_ms == 0 {
        return 1.0;
    }
    (elapsed.as_secs_f32() / Duration::from_millis(u64::from(duration_ms)).as_secs_f32())
        .clamp(0.0, 1.0)
}

/// Cubic ease-out: `1 - (1 - f)^3`. Input is clamped to `0.0..=1.0` first, so
/// a caller can feed it a raw [`fraction`] result without a separate clamp.
///
/// Both built-in themes ask for `ease-out` on the toast entrance
/// (`motion.toast_in`, style guide "Type, geometry and motion of both
/// themes"); this is that curve. It starts fast and settles into place,
/// the opposite feel of `ease-in` — appropriate for something arriving on
/// screen rather than leaving it.
pub fn ease_out(f: f32) -> f32 {
    let f = f.clamp(0.0, 1.0);
    1.0 - (1.0 - f).powi(3)
}

/// The eased progress of `easing` at the time fraction `f`: 0 at 0, 1 at 1,
/// and never falling in between. Input is clamped to `0.0..=1.0` first, like
/// [`ease_out`].
///
/// A theme names its curve ([`Easing`]) and this is the math behind each
/// name, so every animation reads a theme's easing the same way. All the
/// curves but `linear` are cubic:
///
/// - `linear`: `f`
/// - `ease`: `f^2 (3 - 2f)`, a gentle start and a gentle stop
/// - `ease-in`: `f^3`, the mirror of `ease-out`
/// - `ease-out`: [`ease_out`]
/// - `ease-in-out`: `ease-in` over the first half and `ease-out` over the
///   second, a slower start and stop than `ease`
///
/// The names are those of the CSS keywords, but `ease`, `ease-in`, `ease-out`
/// and `ease-in-out` are not the CSS curves (CSS `ease`, for one, is
/// asymmetric and moves much faster early on).
pub fn ease(easing: Easing, f: f32) -> f32 {
    let f = f.clamp(0.0, 1.0);
    match easing {
        Easing::Linear => f,
        // In `f64`: rounding in `f32` makes the smoothstep fall here and there.
        Easing::Ease => {
            let f = f64::from(f);
            (f * f * (3.0 - 2.0 * f)) as f32
        }
        Easing::EaseIn => f.powi(3),
        Easing::EaseOut => ease_out(f),
        Easing::EaseInOut => {
            if f < 0.5 {
                4.0 * f.powi(3)
            } else {
                1.0 - 4.0 * (1.0 - f).powi(3)
            }
        }
    }
}

/// A toast's opacity at `elapsed`: the style guide §6 three-phase envelope —
/// fade in over `motion.toast_in`, hold at `1.0` for `BEHAVIOUR.toast_idle`,
/// fade out over `motion.toast_out`, then stay at `0.0` (the consumer
/// removes the toast at [`toast_total`]; a straggling frame after that
/// renders as fully transparent, not a flash).
///
/// Pair the result with [`crate::style::container::notification_card`] for
/// the card chrome and [`crate::convert::ColorExt::with_opacity`] for the
/// content painted inside it.
pub fn toast_alpha(t: &Theme, elapsed: Duration) -> f32 {
    toast_alpha_over(t, BEHAVIOUR.toast_idle, elapsed)
}

/// [`toast_alpha`] generalized over the rest span: `rest_ms` replaces
/// `BEHAVIOUR.toast_idle` as the hold phase's length, while the fade-in
/// (`motion.toast_in`) and fade-out (`motion.toast_out`) stay theme-fixed.
///
/// `BEHAVIOUR.toast_idle` is the *default* toast's rest span, not the only
/// one — a `Notify` call carries its own `expire_timeout`, and that value,
/// not the theme's default, is the rest span this function should be fed.
///
/// The entrance follows the easing of `motion.toast_in` and the exit that of
/// `motion.toast_out`, both through [`ease`] (style guide §6). Alpha rises as
/// `ease(f)` and falls as `1 - ease(f)`.
pub fn toast_alpha_over(t: &Theme, rest_ms: u32, elapsed: Duration) -> f32 {
    let in_dur = Duration::from_millis(t.motion.toast_in.duration.into());
    let idle_dur = Duration::from_millis(rest_ms.into());

    if elapsed < in_dur {
        ease(
            t.motion.toast_in.easing,
            fraction(elapsed, t.motion.toast_in.duration),
        )
    } else if elapsed < in_dur + idle_dur {
        1.0
    } else {
        let fade_elapsed = elapsed.saturating_sub(in_dur + idle_dur);
        1.0 - ease(
            t.motion.toast_out.easing,
            fraction(fade_elapsed, t.motion.toast_out.duration),
        )
    }
}

/// A toast's life-rule fraction at `elapsed`: the lifetime
/// countdown, shaped from the same phase boundaries as [`toast_alpha`] but
/// inverted for "remaining life" instead of "opacity" — `1.0` (full) while
/// the toast is still arriving (`motion.toast_in`; nothing to count down
/// yet), draining linearly to `0.0` across `BEHAVIOUR.toast_idle` (the
/// countdown proper — the fraction of visible time left), then staying at
/// `0.0` through `motion.toast_out` (the toast is already expired and
/// fading away, so the rule has nothing left to show). An urgent card
/// (style guide §8) has a ring and no life rule, so it never needs this
/// function.
///
/// Pair the result with [`crate::style::notification::life_rule`] as an
/// iced `progress_bar`'s `value` (range `0.0..=1.0`): the bar drains from
/// full to empty as the toast ages, the same clamped-progress idiom
/// [`toast_alpha`] uses for opacity.
pub fn life_fraction(t: &Theme, elapsed: Duration) -> f32 {
    life_fraction_over(t, BEHAVIOUR.toast_idle, elapsed)
}

/// [`life_fraction`] generalized over the rest span: `rest_ms` replaces
/// `BEHAVIOUR.toast_idle` as the countdown's length, matching
/// [`toast_alpha_over`]'s `rest_ms`. Feed both the same `rest_ms` (a
/// `Notify` call's own `expire_timeout`) so the card's fade and its life
/// rule stay in step.
pub fn life_fraction_over(t: &Theme, rest_ms: u32, elapsed: Duration) -> f32 {
    let in_dur = Duration::from_millis(t.motion.toast_in.duration.into());
    let idle_dur = Duration::from_millis(rest_ms.into());

    if elapsed < in_dur {
        1.0
    } else if elapsed < in_dur + idle_dur {
        let idle_elapsed = elapsed.saturating_sub(in_dur);
        1.0 - fraction(idle_elapsed, rest_ms)
    } else {
        0.0
    }
}

/// A breathing dot's opacity at `elapsed`: a cosine sweep between
/// `motion.breathe.floor` and `1.0`, one full breath (dim → bright → dim)
/// per `motion.breathe.period` ms, looping. The resolver already picked
/// the curve: `BEHAVIOUR.breathe` normally, the gentler
/// `BEHAVIOUR.breathe_reduced` under reduced motion. Feed the result to
/// [`crate::style::container::status_dot`] as its `breath` argument for the
/// two running session states (the other three pass `1.0`).
///
/// The exact math is ported from saola-panel's semaphore (`phase_of` +
/// `breath_at`), so any second surface that breathes can never desync from
/// the panel:
///
/// - The phase is computed by an **integer-millisecond modulo** before any
///   float division — a dot that has been breathing for an hour stays as
///   precise as one that started a second ago, instead of losing bits to an
///   ever-growing `f32`.
/// - The curve is a cosine, not a triangle: `(1 - cos(2πp)) / 2` has zero
///   slope at both turning points, so the fade slows to a stop and reverses
///   smoothly — a constant-rate ramp reverses direction instantly at each
///   end, which the eye reads as a twitch, not a breath.
/// - Phase `0` is the **dim** end (`breathe_min_opacity`), never zero — a
///   breathing dot must never vanish — and a zero `breathe.period` degrades
///   to a steady dim dot rather than a `NaN`.
pub fn breath(t: &Theme, elapsed: Duration) -> f32 {
    let min = t.motion.breathe.floor;
    let phase = phase_of(elapsed, t.motion.breathe.period);
    let eased = (1.0 - (phase * std::f32::consts::TAU).cos()) / 2.0;
    min + (1.0 - min) * eased
}

/// How long a default toast lives, in ms: `toast_in + toast_idle +
/// toast_out` for this theme (spec section 3.5; 6350 ms in Classic). Remove
/// the toast once this has elapsed.
pub fn toast_total(t: &Theme) -> u32 {
    t.motion.toast_total()
}

/// Where in the breath cycle `elapsed` lands, as a fraction in `0.0..1.0`.
/// See [`breath`] for why the modulo happens in integer milliseconds.
fn phase_of(elapsed: Duration, cycle_ms: u32) -> f32 {
    if cycle_ms == 0 {
        return 0.0;
    }
    let cycle_ms = u128::from(cycle_ms);
    (elapsed.as_millis() % cycle_ms) as f32 / cycle_ms as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> Theme {
        Theme::classic(midgard_theme::Mode::Light)
    }

    #[test]
    fn fraction_is_clamped_progress() {
        assert_eq!(fraction(Duration::ZERO, 1000), 0.0);
        assert_eq!(fraction(Duration::from_millis(500), 1000), 0.5);
        assert_eq!(fraction(Duration::from_millis(1000), 1000), 1.0);
        // Past the end clamps rather than overshooting.
        assert_eq!(fraction(Duration::from_millis(2500), 1000), 1.0);
        // Zero duration reads as "already fully elapsed", not NaN.
        assert_eq!(fraction(Duration::ZERO, 0), 1.0);
        assert_eq!(fraction(Duration::from_millis(5), 0), 1.0);
    }

    #[test]
    fn toast_alpha_three_phases() {
        let t = theme();
        let in_dur = Duration::from_millis(t.motion.toast_in.duration.into());
        let idle_dur = Duration::from_millis(BEHAVIOUR.toast_idle.into());
        let out_dur = Duration::from_millis(t.motion.toast_out.duration.into());

        // Fade-in: 0 at the start, 1 at its end, rising in between.
        assert_eq!(toast_alpha(&t, Duration::ZERO), 0.0);
        assert_eq!(toast_alpha(&t, in_dur), 1.0);
        let mid_in = toast_alpha(&t, in_dur / 2);
        assert!(mid_in > 0.0 && mid_in < 1.0);

        // Idle holds at 1.
        assert_eq!(toast_alpha(&t, in_dur + idle_dur / 2), 1.0);

        // Fade-out: down from 1 to 0 at toast_total, and stays 0 after.
        let mid_out = toast_alpha(&t, in_dur + idle_dur + out_dur / 2);
        assert!(mid_out > 0.0 && mid_out < 1.0);
        assert_eq!(toast_alpha(&t, in_dur + idle_dur + out_dur), 0.0);
        assert_eq!(
            toast_alpha(&t, in_dur + idle_dur + out_dur + Duration::from_secs(1)),
            0.0
        );
    }

    #[test]
    fn life_fraction_three_phases() {
        let t = theme();
        let in_dur = Duration::from_millis(t.motion.toast_in.duration.into());
        let idle_dur = Duration::from_millis(BEHAVIOUR.toast_idle.into());
        let out_dur = Duration::from_millis(t.motion.toast_out.duration.into());

        // Full through the whole entrance — nothing to count down yet.
        assert_eq!(life_fraction(&t, Duration::ZERO), 1.0);
        assert_eq!(life_fraction(&t, in_dur), 1.0);

        // Draining linearly across idle: 1 at the start, 0 at the end,
        // falling in between.
        assert_eq!(life_fraction(&t, in_dur + idle_dur), 0.0);
        let mid_idle = life_fraction(&t, in_dur + idle_dur / 2);
        assert!(mid_idle > 0.0 && mid_idle < 1.0);

        // Empty through the fade-out and beyond — already expired.
        assert_eq!(life_fraction(&t, in_dur + idle_dur + out_dur / 2), 0.0);
        assert_eq!(
            life_fraction(&t, in_dur + idle_dur + out_dur + Duration::from_secs(1)),
            0.0
        );
    }

    #[test]
    fn ease_out_boundaries_and_shape() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        // Ease-out starts fast: at the midpoint it's already past halfway.
        assert!(ease_out(0.5) > 0.5);
        // Out-of-range input clamps rather than extrapolating.
        assert_eq!(ease_out(-1.0), 0.0);
        assert_eq!(ease_out(2.0), 1.0);
    }

    #[test]
    fn ease_out_is_monotonic() {
        let mut last = ease_out(0.0);
        for i in 1..=20 {
            let f = i as f32 / 20.0;
            let now = ease_out(f);
            assert!(now >= last, "not rising at f={f}: {now} < {last}");
            last = now;
        }
    }

    #[test]
    fn every_easing_runs_from_0_to_1_without_falling() {
        for easing in EASINGS {
            assert_eq!(ease(easing, 0.0), 0.0, "{easing:?}");
            assert_eq!(ease(easing, 1.0), 1.0, "{easing:?}");
            // Out-of-range input clamps rather than extrapolating.
            assert_eq!(ease(easing, -1.0), 0.0, "{easing:?}");
            assert_eq!(ease(easing, 2.0), 1.0, "{easing:?}");
            let mut last = 0.0;
            for i in 0..=1000 {
                let now = ease(easing, i as f32 / 1000.0);
                assert!(now >= last, "{easing:?} falls at step {i}: {now} < {last}");
                last = now;
            }
        }
    }

    /// The coarse sweep above steps over rounding noise, so walk neighbouring
    /// `f32` inputs too: near the start (where a smoothstep computed in `f32`
    /// falls), across the join at 0.5 and up to the end.
    #[test]
    fn no_easing_falls_between_neighbouring_inputs() {
        const STEPS: u32 = 20_000;
        for easing in EASINGS {
            for start in [0.000_86_f32, 0.499_5, 0.999] {
                let mut last = ease(easing, start);
                for bits in start.to_bits()..start.to_bits() + STEPS {
                    let f = f32::from_bits(bits);
                    let now = ease(easing, f);
                    assert!(now >= last, "{easing:?} falls at {f}: {now} < {last}");
                    last = now;
                }
            }
        }
    }

    #[test]
    fn each_easing_has_its_own_curve() {
        assert_eq!(ease(Easing::Linear, 0.25), 0.25);
        assert_eq!(ease(Easing::Ease, 0.25), 0.15625);
        assert_eq!(ease(Easing::EaseIn, 0.25), 0.015625);
        assert_eq!(ease(Easing::EaseOut, 0.25), 0.578125);
        assert_eq!(ease(Easing::EaseInOut, 0.25), 0.0625);
        assert_eq!(ease(Easing::EaseInOut, 0.75), 0.9375);
    }

    #[test]
    fn toast_alpha_over_matches_toast_alpha_for_a_default_rest_span() {
        let t = theme();
        let total = Duration::from_millis(
            u64::from(t.motion.toast_in.duration)
                + u64::from(BEHAVIOUR.toast_idle)
                + u64::from(t.motion.toast_out.duration),
        );
        for ms in [0, 100, 349, 350, 1000, 5350, 6000, 6350, 7000] {
            let elapsed = Duration::from_millis(ms).min(total + Duration::from_secs(1));
            assert_eq!(
                toast_alpha_over(&t, BEHAVIOUR.toast_idle, elapsed),
                toast_alpha(&t, elapsed)
            );
        }
    }

    #[test]
    fn toast_alpha_over_entrance_eases_out() {
        let t = theme();
        let in_dur = Duration::from_millis(t.motion.toast_in.duration.into());
        let mid = toast_alpha_over(&t, BEHAVIOUR.toast_idle, in_dur / 2);
        assert_eq!(
            mid,
            ease_out(fraction(in_dur / 2, t.motion.toast_in.duration))
        );
    }

    const EASINGS: [Easing; 5] = [
        Easing::Linear,
        Easing::Ease,
        Easing::EaseIn,
        Easing::EaseOut,
        Easing::EaseInOut,
    ];

    #[test]
    fn toast_alpha_over_uses_the_easings_of_the_theme() {
        let mut t = theme();
        t.motion.toast_in.easing = Easing::EaseIn;
        t.motion.toast_out.easing = Easing::EaseIn;
        let in_dur = Duration::from_millis(t.motion.toast_in.duration.into());
        let rest = Duration::from_millis(BEHAVIOUR.toast_idle.into());
        let out_dur = Duration::from_millis(t.motion.toast_out.duration.into());

        // Halfway through an ease-in, an eighth of the change has happened.
        let arriving = toast_alpha(&t, in_dur / 2);
        assert!((arriving - 0.125).abs() < 1e-6, "{arriving}");
        let leaving = toast_alpha(&t, in_dur + rest + out_dur / 2);
        assert!((leaving - 0.875).abs() < 1e-6, "{leaving}");
    }

    /// The built-in themes ask for ease-out in and linear out: the output
    /// they had before the easings were read, bit for bit.
    #[test]
    fn built_in_toasts_ease_out_on_arrival_and_fade_linearly() {
        use midgard_theme::{Mode, ResolveOptions, ThemeFile};
        let options = ResolveOptions {
            mode: Mode::Dark,
            reduce_motion: false,
        };
        let index = ThemeFile::from_toml_str(midgard_theme::INDEX_TOML).unwrap();
        for t in [theme(), Theme::resolve(&index, options).unwrap()] {
            let arrive = t.motion.toast_in.duration;
            let leave = t.motion.toast_out.duration;
            let rest_end = u64::from(arrive) + u64::from(BEHAVIOUR.toast_idle);
            for ms in 0..arrive {
                let elapsed = Duration::from_millis(ms.into());
                assert_eq!(
                    toast_alpha(&t, elapsed),
                    ease_out(fraction(elapsed, arrive))
                );
            }
            for ms in 0..=leave {
                let fading = Duration::from_millis(ms.into());
                assert_eq!(
                    toast_alpha(&t, Duration::from_millis(rest_end) + fading),
                    1.0 - fraction(fading, leave)
                );
            }
        }
    }

    #[test]
    fn every_easing_keeps_the_toast_envelope() {
        for easing in EASINGS {
            let mut t = theme();
            t.motion.toast_in.easing = easing;
            t.motion.toast_out.easing = easing;
            let in_dur = Duration::from_millis(t.motion.toast_in.duration.into());
            let rest = Duration::from_millis(BEHAVIOUR.toast_idle.into());
            let total = Duration::from_millis(toast_total(&t).into());

            assert_eq!(toast_alpha(&t, Duration::ZERO), 0.0, "{easing:?}");
            assert_eq!(toast_alpha(&t, in_dur), 1.0, "{easing:?}");
            assert_eq!(toast_alpha(&t, in_dur + rest / 2), 1.0, "{easing:?}");
            assert_eq!(toast_alpha(&t, total), 0.0, "{easing:?}");
        }
    }

    #[test]
    fn toast_alpha_with_zero_durations_or_reduced_motion() {
        use midgard_theme::{Mode, ResolveOptions, ThemeFile};
        let file = ThemeFile::from_toml_str(midgard_theme::INDEX_TOML).unwrap();
        let reduced = Theme::resolve(
            &file,
            ResolveOptions {
                mode: Mode::Dark,
                reduce_motion: true,
            },
        )
        .unwrap();
        let mut themes = vec![reduced];
        for easing in EASINGS {
            let mut t = theme();
            for transition in [&mut t.motion.toast_in, &mut t.motion.toast_out] {
                transition.duration = 0;
                transition.easing = easing;
            }
            themes.push(t);
        }
        let rest = Duration::from_millis(BEHAVIOUR.toast_idle.into());
        for t in themes {
            assert_eq!(toast_alpha(&t, Duration::ZERO), 1.0);
            assert_eq!(toast_alpha(&t, rest / 2), 1.0);
            assert_eq!(toast_alpha(&t, rest), 0.0);
        }
    }

    #[test]
    fn toast_alpha_over_shorter_rest_ends_the_fade_earlier() {
        let t = theme();
        let in_dur = Duration::from_millis(t.motion.toast_in.duration.into());
        let out_dur = Duration::from_millis(t.motion.toast_out.duration.into());

        // A 1000ms rest span, instead of the default 5000ms, finishes the
        // whole envelope 4s sooner: fully transparent at 2.35s rather than
        // 6.35s.
        let rest_ms = 1000;
        let short_total = in_dur + Duration::from_millis(rest_ms.into()) + out_dur;
        assert_eq!(toast_alpha_over(&t, rest_ms, short_total), 0.0);

        // At that same elapsed time, the default (5000ms) rest span is
        // still mid-idle, fully opaque.
        assert_eq!(toast_alpha(&t, short_total), 1.0);
    }

    #[test]
    fn life_fraction_over_matches_life_fraction_for_a_default_rest_span() {
        let t = theme();
        let total = Duration::from_millis(
            u64::from(t.motion.toast_in.duration)
                + u64::from(BEHAVIOUR.toast_idle)
                + u64::from(t.motion.toast_out.duration),
        );
        for ms in [0, 100, 349, 350, 1000, 5350, 6000, 6350, 7000] {
            let elapsed = Duration::from_millis(ms).min(total + Duration::from_secs(1));
            assert_eq!(
                life_fraction_over(&t, BEHAVIOUR.toast_idle, elapsed),
                life_fraction(&t, elapsed)
            );
        }
    }

    #[test]
    fn life_fraction_over_shorter_rest_drains_earlier() {
        let t = theme();
        let in_dur = Duration::from_millis(t.motion.toast_in.duration.into());

        let rest_ms = 1000;
        let short_idle_end = in_dur + Duration::from_millis(rest_ms.into());
        assert_eq!(life_fraction_over(&t, rest_ms, short_idle_end), 0.0);

        // The default (5000ms) rest span still has most of its life left at
        // that same elapsed time.
        let default_remaining = life_fraction(&t, short_idle_end);
        assert!(default_remaining > 0.0);
    }

    #[test]
    fn breath_phase_zero_is_the_dim_end() {
        let t = theme();
        // At phase 0 the cosine eases to 0, so the dot sits at
        // `breathe_min_opacity` — the panel's `breath_at(0.0, min) == min`.
        let start = breath(&t, Duration::ZERO);
        assert!((start - t.motion.breathe.floor).abs() < 1e-6);
    }

    #[test]
    fn breath_peaks_at_half_cycle() {
        let t = theme();
        let half = Duration::from_millis(u64::from(t.motion.breathe.period) / 2);
        assert!((breath(&t, half) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn breath_segments_are_monotonic() {
        let t = theme();
        let cycle = u64::from(t.motion.breathe.period);
        // Rising through the first half-cycle…
        let mut last = breath(&t, Duration::ZERO);
        for ms in (0..=cycle / 2).step_by(100) {
            let now = breath(&t, Duration::from_millis(ms));
            assert!(now >= last, "not rising at {ms}ms: {now} < {last}");
            last = now;
        }
        // …falling through the second.
        for ms in (cycle / 2..=cycle).step_by(100) {
            let now = breath(&t, Duration::from_millis(ms));
            assert!(now <= last, "not falling at {ms}ms: {now} > {last}");
            last = now;
        }
    }

    #[test]
    fn breath_period_wraps() {
        let t = theme();
        let cycle = u64::from(t.motion.breathe.period);
        for ms in [0u64, 300, 1200, 1800] {
            let one = breath(&t, Duration::from_millis(ms));
            let next = breath(&t, Duration::from_millis(ms + cycle));
            let hour_later = breath(&t, Duration::from_millis(ms + cycle * 1500));
            assert!((one - next).abs() < 1e-6);
            assert!((one - hour_later).abs() < 1e-6);
        }
    }

    #[test]
    fn breath_zero_cycle_degrades_to_steady_dim() {
        let mut t = theme();
        t.motion.breathe.period = 0;
        let value = breath(&t, Duration::from_millis(1234));
        assert!((value - t.motion.breathe.floor).abs() < 1e-6);
    }

    /// A theme file may ask for any duration up to `u32::MAX` ms.
    #[test]
    fn toast_total_stops_at_the_longest_duration() {
        let mut t = theme();
        t.motion.toast_in.duration = u32::MAX;
        t.motion.toast_out.duration = u32::MAX;
        assert_eq!(toast_total(&t), u32::MAX);
    }

    #[test]
    fn toast_total_is_in_plus_idle_plus_out() {
        // Spec section 3.5: 6350 ms in Classic, as in v1.
        assert_eq!(toast_total(&theme()), 6350);
    }

    /// Spec section 3.5: reduced motion keeps the semaphore breathing, on
    /// the gentler curve (4800 ms, floor 0.70) — never a static dot.
    #[test]
    fn reduced_motion_breath_is_the_gentler_curve_not_static() {
        use midgard_theme::{Mode, ResolveOptions, ThemeFile};
        let file = ThemeFile::from_toml_str(midgard_theme::INDEX_TOML).unwrap();
        let t = Theme::resolve(
            &file,
            ResolveOptions {
                mode: Mode::Dark,
                reduce_motion: true,
            },
        )
        .unwrap();
        assert_eq!(t.motion.breathe, BEHAVIOUR.breathe_reduced);
        assert_eq!(t.motion.breathe.period, 4800);
        let dim = breath(&t, Duration::ZERO);
        let bright = breath(&t, Duration::from_millis(2400));
        assert!((dim - 0.70).abs() < 1e-6);
        assert!((bright - 1.0).abs() < 1e-6);
        // Gentler than the normal curve: shallower and slower.
        let normal = theme();
        assert!(dim > breath(&normal, Duration::ZERO));
        assert!(t.motion.breathe.period > normal.motion.breathe.period);
    }
}
