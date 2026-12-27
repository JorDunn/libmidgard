//! Midgard-fixed behaviour timings, and the resolved themeable motion with
//! reduced motion applied (spec section 3.5).

use crate::schema::Easing;

/// A duration with an easing curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// Milliseconds.
    pub duration: u32,
    pub easing: Easing,
}

/// One breathing curve of the session semaphore: a smooth cosine fade
/// from 1 down to `floor` and back up, once per `period`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Breathe {
    /// One full cycle (bright → dim → bright), in milliseconds.
    pub period: u32,
    /// The dimmest opacity of the cycle; the brightest is always 1.
    pub floor: f32,
}

/// Behaviour Midgard fixes for every theme: what a theme file cannot change.
/// The one instance is [`BEHAVIOUR`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Behaviour {
    /// Redraw cadence for every animated shell surface, in milliseconds.
    pub frame: u32,
    /// How long a notification stays at rest, in milliseconds. Not motion,
    /// so reduced motion leaves it alone.
    pub toast_idle: u32,
    pub toast_max_stack: u8,
    pub toast_pause_on_hover: bool,
    pub urgent_auto_dismiss: bool,
    /// The semaphore's running states breathe on this curve.
    pub breathe: Breathe,
    /// ... and on this gentler one under reduced motion. They never stop:
    /// the breathing is what tells "running" from "settled".
    pub breathe_reduced: Breathe,
    /// Marquee scroll speed, logical px per second.
    pub marquee_speed: f32,
    /// Marquee dwell at each end, in milliseconds.
    pub marquee_dwell: u32,
    /// A countdown's tick.
    pub progress: Timing,
    /// The indeterminate boot rule's sweep.
    pub boot_rule: Timing,
}

/// The fixed behaviour constants (spec section 3.5).
///
/// `breathe_reduced` (4800 ms, floor 0.70) has no v1 design source. The v2
/// spec proposed it, and the maintainer approved it.
pub const BEHAVIOUR: Behaviour = Behaviour {
    frame: 32,
    toast_idle: 5000,
    toast_max_stack: 3,
    toast_pause_on_hover: true,
    urgent_auto_dismiss: false,
    breathe: Breathe {
        period: 2400,
        floor: 0.45,
    },
    breathe_reduced: Breathe {
        period: 4800,
        floor: 0.70,
    },
    marquee_speed: 24.0,
    marquee_dwell: 2000,
    progress: Timing {
        duration: 1000,
        easing: Easing::Linear,
    },
    boot_rule: Timing {
        duration: 1800,
        easing: Easing::EaseInOut,
    },
};

/// One resolved themeable transition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transition {
    /// Milliseconds; 0 under reduced motion.
    pub duration: u32,
    pub easing: Easing,
    /// Logical pixels of travel (`popover` only, else 0); 0 under reduced
    /// motion.
    pub travel: f32,
    /// Start scale (`popover` and `wake` only, else 1); 1 under reduced
    /// motion.
    pub scale: f32,
}

/// How overflowing text (the panel's media title) behaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Marquee {
    /// Scroll at `speed` px/s, dwelling `dwell` ms at each end.
    Scroll { speed: f32, dwell: u32 },
    /// Truncate with no movement, whatever the app config says (reduced
    /// motion).
    Truncate,
}

/// How an indeterminate rule (the boot rule) is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Indeterminate {
    /// A segment sweeps along the track on this timing.
    Sweep(Timing),
    /// Drawn still: a full-width `fill.track` rule with a centred
    /// `interaction.active` segment (reduced motion).
    Static,
}

/// The resolved motion of a theme in a mode: the theme's transitions plus
/// the behaviour curves, with reduced motion already applied, so apps
/// cannot forget it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    pub hover: Transition,
    pub popover: Transition,
    pub wake: Transition,
    pub toast_in: Transition,
    pub toast_out: Transition,
    pub flash: Transition,
    /// The semaphore's running-state curve: [`Behaviour::breathe`], or
    /// [`Behaviour::breathe_reduced`] under reduced motion. Never static.
    pub breathe: Breathe,
    pub marquee: Marquee,
    pub indeterminate: Indeterminate,
}

impl Motion {
    /// A notification's whole life: `toast_in + toast_idle + toast_out`
    /// (no longer a token; spec section 3.5). It stops at `u32::MAX`, so a
    /// theme with huge durations does not crash an app.
    pub fn toast_total(&self) -> u32 {
        self.toast_in
            .duration
            .saturating_add(BEHAVIOUR.toast_idle)
            .saturating_add(self.toast_out.duration)
    }
}
